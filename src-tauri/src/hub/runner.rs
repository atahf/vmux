use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::ThreadId;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

use crate::hub::Hub;

type Job = Box<dyn FnOnce(&mut Hub) + Send>;

pub struct HubCell {
    hub: Mutex<Option<Hub>>,
    jobs: Mutex<VecDeque<Job>>,
    main_thread: ThreadId,
}

impl HubCell {
    pub fn on_this_thread() -> Self {
        Self {
            hub: Mutex::new(None),
            jobs: Mutex::new(VecDeque::new()),
            main_thread: std::thread::current().id(),
        }
    }

    fn jobs(&self) -> MutexGuard<'_, VecDeque<Job>> {
        self.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn start(app: &AppHandle, hub: Hub) {
    let cell = app.state::<HubCell>();
    *cell.hub.lock().unwrap_or_else(PoisonError::into_inner) = Some(hub);
    run_waiting_jobs(app);
}

pub fn on_the_hub(app: &AppHandle, job: impl FnOnce(&mut Hub) + Send + 'static) {
    let Some(cell) = app.try_state::<HubCell>() else {
        return;
    };
    cell.jobs().push_back(Box::new(job));
    let runner = app.clone();
    let run = move || run_waiting_jobs(&runner);
    let is_on_the_main_thread = std::thread::current().id() == cell.main_thread;
    if is_on_the_main_thread {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = app.run_on_main_thread(run);
        });
    } else {
        let _ = app.run_on_main_thread(run);
    }
}

pub async fn ask_the_hub<T: Send + 'static>(
    app: &AppHandle,
    question: impl FnOnce(&mut Hub) -> T + Send + 'static,
) -> Result<T, String> {
    let (answer, answered) = oneshot::channel();
    on_the_hub(app, move |hub| {
        let _ = answer.send(question(hub));
    });
    answered.await.map_err(|_| "vmux is closing".to_string())
}

pub fn after(app: &AppHandle, wait: Duration, job: impl FnOnce(&mut Hub) + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        on_the_hub(&app, job);
    });
}

fn run_waiting_jobs(app: &AppHandle) {
    let cell = app.state::<HubCell>();
    let mut hub = match cell.hub.try_lock() {
        Ok(hub) => hub,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    let Some(hub) = hub.as_mut() else {
        return;
    };
    loop {
        let job = cell.jobs().pop_front();
        let Some(job) = job else {
            break;
        };
        job(hub);
    }
}

#[cfg(windows)]
mod windows_taskbar {
    use std::collections::HashSet;
    use std::time::Duration;

    use tauri::{Runtime, Webview};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::UI::Shell::PropertiesSystem::{
        IPropertyStore, SHGetPropertyStoreForWindow,
    };
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::{BOOL, HSTRING};

    const LOOKS_FOR_NEW_WINDOWS_TIMES: u32 = 20;
    const LOOKS_FOR_NEW_WINDOWS_EVERY: Duration = Duration::from_millis(100);

    pub fn group_vmux_windows_as(app_id: &str) {
        let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(app_id)) };
    }

    struct Search {
        process: u32,
        found: Vec<HWND>,
    }

    unsafe extern "system" fn note_if_shown_by(window: HWND, search: LPARAM) -> BOOL {
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if process == search.process && unsafe { IsWindowVisible(window) }.as_bool() {
            search.found.push(window);
        }
        true.into()
    }

    fn windows_shown_by(process: u32) -> Vec<HWND> {
        let mut search = Search {
            process,
            found: Vec::new(),
        };
        let _ = unsafe {
            EnumWindows(
                Some(note_if_shown_by),
                LPARAM(&mut search as *mut Search as isize),
            )
        };
        search.found
    }

    fn give_app_id(window: HWND, app_id: &str) {
        let Ok(store) = (unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(window) }) else {
            return;
        };
        let _ = unsafe { store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(app_id)) };
    }

    fn group_windows_of(engine: u32, app_id: String) {
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let mut grouped = HashSet::new();
            for _ in 0..LOOKS_FOR_NEW_WINDOWS_TIMES {
                for window in windows_shown_by(engine) {
                    if grouped.insert(window.0 as isize) {
                        give_app_id(window, &app_id);
                    }
                }
                std::thread::sleep(LOOKS_FOR_NEW_WINDOWS_EVERY);
            }
        });
    }

    pub fn group_the_engines_windows_with_vmux<R: Runtime>(page: &Webview<R>, app_id: String) {
        let _ = page.with_webview(move |native| {
            let mut engine = 0;
            let found = unsafe {
                native
                    .controller()
                    .CoreWebView2()
                    .and_then(|page| page.BrowserProcessId(&mut engine))
            };
            if found.is_ok() && engine != 0 {
                group_windows_of(engine, app_id);
            }
        });
    }
}

#[cfg(windows)]
pub use windows_taskbar::{group_the_engines_windows_with_vmux, group_vmux_windows_as};

#[cfg(not(windows))]
pub fn group_vmux_windows_as(_app_id: &str) {}

#[cfg(not(windows))]
pub fn group_the_engines_windows_with_vmux<R: tauri::Runtime>(
    _page: &tauri::Webview<R>,
    _app_id: String,
) {
}

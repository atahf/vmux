use tauri::{AppHandle, Manager, Runtime, Webview};

use crate::pages::hub_pages::HubPage;

const BOTTOM_TO_TOP: [HubPage; 2] = [HubPage::Prompt, HubPage::Overlay];

pub fn keep_hub_pages_in_front<R: Runtime>(app: &AppHandle<R>) {
    for page in BOTTOM_TO_TOP {
        if let Some(page) = app.get_webview(page.label()) {
            bring_above_the_other_pages(&page);
        }
    }
}

#[cfg(windows)]
fn bring_above_the_other_pages<R: Runtime>(page: &Webview<R>) {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    let _ = page.with_webview(|platform_webview| unsafe {
        let mut page_window = windows::Win32::Foundation::HWND::default();
        if platform_webview
            .controller()
            .ParentWindow(&mut page_window)
            .is_ok()
        {
            let _ = SetWindowPos(
                page_window,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    });
}

#[cfg(not(windows))]
fn bring_above_the_other_pages<R: Runtime>(page: &Webview<R>) {
    let readding_a_view_puts_it_on_top = page.window();
    let _ = page.reparent(&readding_a_view_puts_it_on_top);
}

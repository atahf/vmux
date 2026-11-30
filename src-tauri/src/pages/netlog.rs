const NETLOG_FILE: &str = "VMUX_NETLOG";

pub fn log_the_network_if_asked() {
    let Some(file) = std::env::var_os(NETLOG_FILE).filter(|file| !file.is_empty()) else {
        return;
    };
    #[cfg(windows)]
    {
        const WEBVIEW2_ARGUMENTS: &str = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS";
        use crate::pages::hub_pages::ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON;
        const WITHOUT_COOKIES_OR_CREDENTIALS: &str = "--net-log-capture-mode=Default";
        let asked_for = std::env::var(WEBVIEW2_ARGUMENTS).unwrap_or_default();
        let arguments = format!(
            "{ENGINE_ARGUMENTS_WITH_SMARTSCREEN_ON} --log-net-log=\"{}\" {WITHOUT_COOKIES_OR_CREDENTIALS} {asked_for}",
            std::path::Path::new(&file).display()
        );
        unsafe { std::env::set_var(WEBVIEW2_ARGUMENTS, arguments.trim()) };
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        eprintln!(
            "[netlog] {NETLOG_FILE} works on Windows only; use the Web Inspector's Network tab on macOS"
        );
    }
}

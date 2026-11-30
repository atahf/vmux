#[cfg(target_os = "macos")]
pub fn for_platform_pages() -> Option<String> {
    use std::sync::OnceLock;
    static SAFARI: OnceLock<String> = OnceLock::new();
    Some(
        SAFARI
            .get_or_init(|| as_safari(&safari_version().unwrap_or_else(|| "26.0".into())))
            .clone(),
    )
}

#[cfg(not(target_os = "macos"))]
pub fn for_platform_pages() -> Option<String> {
    None
}

#[cfg(any(target_os = "macos", test))]
fn as_safari(version: &str) -> String {
    let major_and_minor = version.split('.').take(2).collect::<Vec<_>>().join(".");
    format!(
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{major_and_minor} Safari/605.1.15"
    )
}

#[cfg(target_os = "macos")]
fn safari_version() -> Option<String> {
    const SAFARI_INFO: [&str; 2] = [
        "/Applications/Safari.app/Contents/Info",
        "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app/Contents/Info",
    ];
    SAFARI_INFO.iter().find_map(|info| {
        let output = std::process::Command::new("/usr/bin/defaults")
            .args(["read", info, "CFBundleShortVersionString"])
            .output()
            .ok()?;
        let version = String::from_utf8(output.stdout).ok()?.trim().to_string();
        (output.status.success() && !version.is_empty()).then_some(version)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_is_this_macs_safari() {
        let agent = as_safari("26.1.2");
        assert!(agent.ends_with("Version/26.1 Safari/605.1.15"));
        assert!(!agent.contains("Chrome"));
    }
}

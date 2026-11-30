pub mod shortcut_keys;

const LAST_POSITION_WITH_A_SHORTCUT: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    AddPlatform,
    Launchpad,
    PlatformBelow,
    PlatformAbove,
    Settings,
    Back,
    Forward,
    Reload,
    Home,
    Fullscreen,
    PictureInPicture,
    DevTools,
    Quit,
}

impl Action {
    pub const ALL: [Self; 13] = [
        Self::AddPlatform,
        Self::Launchpad,
        Self::PlatformBelow,
        Self::PlatformAbove,
        Self::Settings,
        Self::Back,
        Self::Forward,
        Self::Reload,
        Self::Home,
        Self::Fullscreen,
        Self::PictureInPicture,
        Self::DevTools,
        Self::Quit,
    ];

    pub fn accelerator(self) -> &'static str {
        let is_mac = cfg!(target_os = "macos");
        match self {
            Self::AddPlatform => "CmdOrCtrl+T",
            Self::Launchpad => "CmdOrCtrl+L",
            Self::PlatformBelow => "Ctrl+Tab",
            Self::PlatformAbove => "Ctrl+Shift+Tab",
            Self::Settings => "CmdOrCtrl+,",
            Self::Reload => "CmdOrCtrl+R",
            Self::Home => "CmdOrCtrl+Shift+H",
            Self::PictureInPicture => "CmdOrCtrl+Shift+P",
            Self::Quit => "CmdOrCtrl+Q",
            Self::Back if is_mac => "Cmd+[",
            Self::Back => "Alt+Left",
            Self::Forward if is_mac => "Cmd+]",
            Self::Forward => "Alt+Right",
            Self::Fullscreen if is_mac => "Ctrl+Cmd+F",
            Self::Fullscreen => "F11",
            Self::DevTools if is_mac => "Cmd+Alt+I",
            Self::DevTools => "F12",
        }
    }

    pub fn menu_id(self) -> &'static str {
        match self {
            Self::AddPlatform => "add-platform",
            Self::Launchpad => "launchpad",
            Self::PlatformBelow => "platform-below",
            Self::PlatformAbove => "platform-above",
            Self::Settings => "settings",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Reload => "reload",
            Self::Home => "home",
            Self::Fullscreen => "fullscreen",
            Self::PictureInPicture => "picture-in-picture",
            Self::DevTools => "dev-tools",
            Self::Quit => "quit",
        }
    }

    pub fn with_menu_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.menu_id() == id)
    }

    pub fn with_accelerator(accelerator: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|action| action.accelerator() == accelerator)
    }
}

pub fn platform_shortcut(position: usize) -> Option<String> {
    (1..=LAST_POSITION_WITH_A_SHORTCUT)
        .contains(&position)
        .then(|| format!("CmdOrCtrl+{position}"))
}

pub fn position_of_platform_shortcut(accelerator: &str) -> Option<usize> {
    let position: usize = accelerator.strip_prefix("CmdOrCtrl+")?.parse().ok()?;
    platform_shortcut(position).map(|_| position)
}

pub fn every_accelerator() -> Vec<String> {
    let actions = Action::ALL
        .iter()
        .map(|action| action.accelerator().to_string());
    let positions = (1..=LAST_POSITION_WITH_A_SHORTCUT).filter_map(platform_shortcut);
    actions.chain(positions).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_platform_shortcuts_from_one_to_nine() {
        assert_eq!(platform_shortcut(1).as_deref(), Some("CmdOrCtrl+1"));
        assert_eq!(platform_shortcut(9).as_deref(), Some("CmdOrCtrl+9"));
        assert_eq!(platform_shortcut(0), None);
        assert_eq!(platform_shortcut(10), None);
        assert_eq!(position_of_platform_shortcut("CmdOrCtrl+3"), Some(3));
        assert_eq!(position_of_platform_shortcut("CmdOrCtrl+T"), None);
    }

    #[test]
    fn gives_every_action_its_own_accelerator_and_menu_entry() {
        for action in Action::ALL {
            assert_eq!(Action::with_accelerator(action.accelerator()), Some(action));
            assert_eq!(Action::with_menu_id(action.menu_id()), Some(action));
        }
        assert_eq!(every_accelerator().len(), Action::ALL.len() + 9);
    }

    #[test]
    fn quits_with_command_or_control_q() {
        assert_eq!(Action::with_accelerator("CmdOrCtrl+Q"), Some(Action::Quit));
    }
}

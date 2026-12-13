pub mod shortcut_keys;

use serde::Serialize;

use crate::hub::{OS, Os};

pub const LAST_POSITION_WITH_A_SHORTCUT: usize = 9;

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
        self.accelerator_for(OS)
    }

    pub fn accelerator_for(self, os: Os) -> &'static str {
        match (self, os) {
            (Self::AddPlatform, _) => "CmdOrCtrl+T",
            (Self::Launchpad, _) => "CmdOrCtrl+L",
            (Self::PlatformBelow, _) => "Ctrl+Tab",
            (Self::PlatformAbove, _) => "Ctrl+Shift+Tab",
            (Self::Settings, _) => "CmdOrCtrl+,",
            (Self::Reload, _) => "CmdOrCtrl+R",
            (Self::Home, _) => "CmdOrCtrl+Shift+H",
            (Self::PictureInPicture, _) => "CmdOrCtrl+Shift+P",
            (Self::Quit, _) => "CmdOrCtrl+Q",
            (Self::Back, Os::Mac) => "Cmd+[",
            (Self::Back, Os::Windows) => "Alt+Left",
            (Self::Forward, Os::Mac) => "Cmd+]",
            (Self::Forward, Os::Windows) => "Alt+Right",
            (Self::Fullscreen, Os::Mac) => "Ctrl+Cmd+F",
            (Self::Fullscreen, Os::Windows) => "F11",
            (Self::DevTools, Os::Mac) => "Cmd+Alt+I",
            (Self::DevTools, Os::Windows) => "F12",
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionShortcuts {
    pub add_platform: &'static str,
    pub launchpad: &'static str,
    pub platform_below: &'static str,
    pub platform_above: &'static str,
    pub settings: &'static str,
    pub back: &'static str,
    pub forward: &'static str,
    pub reload: &'static str,
    pub home: &'static str,
    pub fullscreen: &'static str,
    pub picture_in_picture: &'static str,
    pub dev_tools: &'static str,
    pub quit: &'static str,
}

impl ActionShortcuts {
    pub fn for_os(os: Os) -> Self {
        Self {
            add_platform: Action::AddPlatform.accelerator_for(os),
            launchpad: Action::Launchpad.accelerator_for(os),
            platform_below: Action::PlatformBelow.accelerator_for(os),
            platform_above: Action::PlatformAbove.accelerator_for(os),
            settings: Action::Settings.accelerator_for(os),
            back: Action::Back.accelerator_for(os),
            forward: Action::Forward.accelerator_for(os),
            reload: Action::Reload.accelerator_for(os),
            home: Action::Home.accelerator_for(os),
            fullscreen: Action::Fullscreen.accelerator_for(os),
            picture_in_picture: Action::PictureInPicture.accelerator_for(os),
            dev_tools: Action::DevTools.accelerator_for(os),
            quit: Action::Quit.accelerator_for(os),
        }
    }

    #[cfg(test)]
    fn of(&self, action: Action) -> &'static str {
        match action {
            Action::AddPlatform => self.add_platform,
            Action::Launchpad => self.launchpad,
            Action::PlatformBelow => self.platform_below,
            Action::PlatformAbove => self.platform_above,
            Action::Settings => self.settings,
            Action::Back => self.back,
            Action::Forward => self.forward,
            Action::Reload => self.reload,
            Action::Home => self.home,
            Action::Fullscreen => self.fullscreen,
            Action::PictureInPicture => self.picture_in_picture,
            Action::DevTools => self.dev_tools,
            Action::Quit => self.quit,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutsByOs {
    pub mac: ActionShortcuts,
    pub windows: ActionShortcuts,
}

pub fn shortcuts_by_os() -> ShortcutsByOs {
    ShortcutsByOs {
        mac: ActionShortcuts::for_os(Os::Mac),
        windows: ActionShortcuts::for_os(Os::Windows),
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

    #[test]
    fn exports_every_actions_shortcut_for_each_os() {
        let exported = shortcuts_by_os();
        for action in Action::ALL {
            assert_eq!(exported.mac.of(action), action.accelerator_for(Os::Mac));
            assert_eq!(
                exported.windows.of(action),
                action.accelerator_for(Os::Windows)
            );
        }
    }
}

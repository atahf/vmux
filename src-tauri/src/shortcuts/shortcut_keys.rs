use std::sync::RwLock;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct KeyPress {
    pub virtual_key: u32,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub windows: bool,
}

static SHORTCUTS: RwLock<Vec<(KeyPress, String)>> = RwLock::new(Vec::new());

const VK_TAB: u32 = 0x09;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_F1: u32 = 0x70;
const VK_OEM_COMMA: u32 = 0xBC;
const VK_OEM_OPEN_BRACKET: u32 = 0xDB;
const VK_OEM_CLOSE_BRACKET: u32 = 0xDD;
const LAST_FUNCTION_KEY: u32 = 24;

fn virtual_key_named(name: &str) -> Option<u32> {
    let mut letters = name.chars();
    if let (Some(only), None) = (letters.next(), letters.next())
        && only.is_ascii_alphanumeric()
    {
        return Some(u32::from(only.to_ascii_uppercase()));
    }
    let function_key = name
        .strip_prefix('F')
        .and_then(|number| number.parse::<u32>().ok())
        .filter(|number| (1..=LAST_FUNCTION_KEY).contains(number));
    if let Some(number) = function_key {
        return Some(VK_F1 + number - 1);
    }
    match name {
        "Tab" => Some(VK_TAB),
        "Left" => Some(VK_LEFT),
        "Right" => Some(VK_RIGHT),
        "," => Some(VK_OEM_COMMA),
        "[" => Some(VK_OEM_OPEN_BRACKET),
        "]" => Some(VK_OEM_CLOSE_BRACKET),
        _ => None,
    }
}

pub fn key_press_of(accelerator: &str) -> Option<KeyPress> {
    let mut parts: Vec<&str> = accelerator.split('+').collect();
    let key = parts.pop()?;
    let mut press = KeyPress {
        virtual_key: virtual_key_named(key)?,
        control: false,
        alt: false,
        shift: false,
        windows: false,
    };
    for modifier in parts {
        match modifier {
            "CmdOrCtrl" | "Ctrl" | "Control" => press.control = true,
            "Alt" | "Option" => press.alt = true,
            "Shift" => press.shift = true,
            "Cmd" | "Super" | "Meta" => press.windows = true,
            _ => return None,
        }
    }
    Some(press)
}

pub fn listen_for(accelerators: &[String]) {
    let known = accelerators
        .iter()
        .filter_map(|accelerator| Some((key_press_of(accelerator)?, accelerator.clone())))
        .collect();
    if let Ok(mut shortcuts) = SHORTCUTS.write() {
        *shortcuts = known;
    }
}

#[cfg(any(windows, test))]
pub fn accelerator_pressed(press: KeyPress) -> Option<String> {
    SHORTCUTS.read().ok().and_then(|shortcuts| {
        shortcuts
            .iter()
            .find(|(known, _)| *known == press)
            .map(|(_, accelerator)| accelerator.clone())
    })
}

#[cfg(windows)]
pub fn take_vmux_shortcuts_before<R: tauri::Runtime>(
    page: &tauri::Webview<R>,
    pressed: impl Fn(String) + Send + 'static,
) {
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };

    let is_held = |key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| unsafe {
        GetKeyState(i32::from(key.0)) < 0
    };

    let _ = page.with_webview(move |native| {
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            unsafe { args.KeyEventKind(&mut kind)? };
            let is_key_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
            if !is_key_down {
                return Ok(());
            }
            let mut virtual_key = 0;
            unsafe { args.VirtualKey(&mut virtual_key)? };
            let press = KeyPress {
                virtual_key,
                control: is_held(VK_CONTROL),
                alt: is_held(VK_MENU),
                shift: is_held(VK_SHIFT),
                windows: is_held(VK_LWIN) || is_held(VK_RWIN),
            };
            let Some(accelerator) = accelerator_pressed(press) else {
                return Ok(());
            };
            unsafe { args.SetHandled(true)? };
            let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
            unsafe { args.PhysicalKeyStatus(&mut status)? };
            let is_held_down_and_repeating = status.WasKeyDown.as_bool();
            if !is_held_down_and_repeating {
                pressed(accelerator);
            }
            Ok(())
        }));
        let mut token = 0;
        let _ = unsafe {
            native
                .controller()
                .add_AcceleratorKeyPressed(&handler, &mut token)
        };
    });
}

#[cfg(not(windows))]
pub fn take_vmux_shortcuts_before<R: tauri::Runtime>(
    _page: &tauri::Webview<R>,
    _pressed: impl Fn(String) + Send + 'static,
) {
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(virtual_key: u32, control: bool, alt: bool, shift: bool) -> KeyPress {
        KeyPress {
            virtual_key,
            control,
            alt,
            shift,
            windows: false,
        }
    }

    #[test]
    fn reads_the_accelerators_vmux_uses_on_windows() {
        assert_eq!(
            key_press_of("CmdOrCtrl+T"),
            Some(press(0x54, true, false, false))
        );
        assert_eq!(
            key_press_of("Ctrl+Shift+Tab"),
            Some(press(VK_TAB, true, false, true))
        );
        assert_eq!(
            key_press_of("Alt+Left"),
            Some(press(VK_LEFT, false, true, false))
        );
        assert_eq!(
            key_press_of("CmdOrCtrl+,"),
            Some(press(VK_OEM_COMMA, true, false, false))
        );
        assert_eq!(key_press_of("F11"), Some(press(0x7A, false, false, false)));
        assert_eq!(
            key_press_of("CmdOrCtrl+9"),
            Some(press(0x39, true, false, false))
        );
        assert_eq!(
            key_press_of("CmdOrCtrl+Shift+P"),
            Some(press(0x50, true, false, true))
        );
    }

    #[test]
    fn ignores_what_it_cannot_read() {
        assert_eq!(key_press_of("Hyper+T"), None);
        assert_eq!(key_press_of("CmdOrCtrl+Escape"), None);
        assert_eq!(key_press_of(""), None);
    }

    #[test]
    fn finds_the_accelerator_of_a_press_only_with_the_same_modifiers() {
        listen_for(&["CmdOrCtrl+R".to_string(), "Ctrl+Tab".to_string()]);
        assert_eq!(
            accelerator_pressed(press(0x52, true, false, false)).as_deref(),
            Some("CmdOrCtrl+R")
        );
        assert_eq!(accelerator_pressed(press(0x52, true, false, true)), None);
        assert_eq!(accelerator_pressed(press(0x52, false, false, false)), None);
    }
}

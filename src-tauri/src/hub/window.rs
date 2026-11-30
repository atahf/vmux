use tauri::{PhysicalPosition, PhysicalSize, Window};

use crate::hub::layout::Rectangle;
use crate::storage::state::WindowState;

const HEIGHT_FOR_INSET_MAC_TRAFFIC_LIGHTS: f64 = 38.0;
const HEIGHT_FOR_WINDOWS_BUTTONS: f64 = 40.0;
pub const TITLEBAR_HEIGHT: f64 = if cfg!(target_os = "macos") {
    HEIGHT_FOR_INSET_MAC_TRAFFIC_LIGHTS
} else {
    HEIGHT_FOR_WINDOWS_BUTTONS
};
const MIN_REACHABLE_WIDTH: f64 = 120.0;
const GRAB_HEIGHT: f64 = 38.0;

pub fn is_reachable(bounds: Rectangle, screens: &[Rectangle]) -> bool {
    let grab_y = bounds.y + GRAB_HEIGHT / 2.0;
    screens.iter().any(|area| {
        let shown_width = (bounds.x + bounds.width).min(area.x + area.width) - bounds.x.max(area.x);
        shown_width >= MIN_REACHABLE_WIDTH && grab_y >= area.y && grab_y <= area.y + area.height
    })
}

pub struct HubWindow {
    window: Window,
    focused: bool,
    normal_bounds: Option<Rectangle>,
}

impl HubWindow {
    pub fn new(window: Window) -> Self {
        Self {
            window,
            focused: true,
            normal_bounds: None,
        }
    }

    pub fn restore(&mut self, saved: WindowState) {
        if let (Some(width), Some(height)) = (saved.width, saved.height) {
            let _ = self.window.set_size(PhysicalSize::new(width, height));
            let screens: Vec<Rectangle> = self
                .window
                .available_monitors()
                .unwrap_or_default()
                .iter()
                .map(|monitor| {
                    let area = monitor.work_area();
                    Rectangle {
                        x: f64::from(area.position.x),
                        y: f64::from(area.position.y),
                        width: f64::from(area.size.width),
                        height: f64::from(area.size.height),
                    }
                })
                .collect();
            if let (Some(x), Some(y)) = (saved.x, saved.y)
                && is_reachable(
                    Rectangle {
                        x,
                        y,
                        width,
                        height,
                    },
                    &screens,
                )
            {
                let _ = self.window.set_position(PhysicalPosition::new(x, y));
            }
        }
        if saved.maximized {
            let _ = self.window.maximize();
        }
        self.measure();
        let _ = self.window.show();
        let _ = self.window.set_focus();
    }

    pub fn measure(&mut self) {
        let is_normal = !self.is_fullscreen()
            && !self.window.is_maximized().unwrap_or(false)
            && !self.window.is_minimized().unwrap_or(false);
        if !is_normal {
            return;
        }
        if let (Ok(position), Ok(size)) = (self.window.outer_position(), self.window.inner_size()) {
            self.normal_bounds = Some(Rectangle {
                x: f64::from(position.x),
                y: f64::from(position.y),
                width: f64::from(size.width),
                height: f64::from(size.height),
            });
        }
    }

    pub fn content_size(&self) -> (f64, f64) {
        let scale = self.window.scale_factor().unwrap_or(1.0);
        self.window
            .inner_size()
            .map(|size| {
                let size = size.to_logical::<f64>(scale);
                (size.width, size.height)
            })
            .unwrap_or_default()
    }

    pub fn is_fullscreen(&self) -> bool {
        self.window.is_fullscreen().unwrap_or(false)
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn focus_changed(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn set_fullscreen(&self, on: bool) {
        let _ = self.window.set_fullscreen(on);
    }

    pub fn focus(&self) {
        let _ = self.window.unminimize();
        let _ = self.window.show();
        let _ = self.window.set_focus();
    }

    pub fn set_title(&self, title: &str) {
        let _ = self.window.set_title(title);
    }

    pub fn is_maximized(&self) -> bool {
        self.window.is_maximized().unwrap_or(false)
    }

    pub fn state(&self) -> WindowState {
        let bounds = self.normal_bounds;
        WindowState {
            x: bounds.map(|bounds| bounds.x),
            y: bounds.map(|bounds| bounds.y),
            width: bounds.map(|bounds| bounds.width),
            height: bounds.map(|bounds| bounds.height),
            maximized: self.is_maximized(),
        }
    }

    pub fn native(&self) -> &Window {
        &self.window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Rectangle {
        Rectangle {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn brings_back_a_window_whose_titlebar_can_still_be_grabbed() {
        let screen = [rectangle(0.0, 0.0, 1920.0, 1040.0)];
        assert!(is_reachable(
            rectangle(100.0, 100.0, 1280.0, 800.0),
            &screen
        ));
        assert!(is_reachable(rectangle(1700.0, 0.0, 1280.0, 800.0), &screen));
    }

    #[test]
    fn leaves_a_window_that_would_open_off_every_screen_where_the_system_puts_it() {
        let screens = [
            rectangle(0.0, 0.0, 1920.0, 1040.0),
            rectangle(1920.0, 0.0, 1280.0, 1024.0),
        ];
        assert!(!is_reachable(
            rectangle(3300.0, 0.0, 1280.0, 800.0),
            &screens
        ));
        assert!(!is_reachable(
            rectangle(100.0, 1100.0, 1280.0, 800.0),
            &screens
        ));
        assert!(is_reachable(
            rectangle(2000.0, 0.0, 1280.0, 800.0),
            &screens
        ));
    }
}

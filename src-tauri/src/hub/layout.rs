use serde::{Deserialize, Serialize};

pub const SIDEBAR_WIDTH: f64 = 64.0;
pub const SIDEBAR_TILE_SIZE: f64 = 44.0;
pub const SIDEBAR_TILE_CORNER_RADIUS: f64 = 14.0;
pub const EDGE_GAP: f64 = (SIDEBAR_WIDTH - SIDEBAR_TILE_SIZE) / 2.0;
const PROMPT_WIDTH: f64 = 480.0;
const PROMPT_MIN_WIDTH: f64 = 280.0;
const PROMPT_HEIGHT: f64 = 60.0;
const PROMPT_MARGIN: f64 = 24.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Rectangle {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct LayoutInput {
    pub width: f64,
    pub height: f64,
    pub titlebar_height: f64,
    pub window_fullscreen: bool,
    pub video_fullscreen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub window: Rectangle,
    pub content: Rectangle,
    pub content_corner_radius: f64,
    pub prompt: Option<Rectangle>,
}

pub fn compute_layout(input: LayoutInput) -> Layout {
    let LayoutInput {
        width,
        height,
        video_fullscreen,
        ..
    } = input;
    let titlebar = if video_fullscreen || input.window_fullscreen {
        0.0
    } else {
        input.titlebar_height
    };
    let left = if video_fullscreen { 0.0 } else { SIDEBAR_WIDTH };
    let gap = if video_fullscreen { 0.0 } else { EDGE_GAP };
    let top = titlebar + gap;
    let content = Rectangle {
        x: left,
        y: top,
        width: (width - left - gap).max(0.0),
        height: (height - top - gap).max(0.0),
    };
    let prompt_width = PROMPT_WIDTH.min(content.width - 2.0 * PROMPT_MARGIN);
    let prompt = (!video_fullscreen && prompt_width >= PROMPT_MIN_WIDTH).then(|| Rectangle {
        x: content.x + ((content.width - prompt_width) / 2.0).round(),
        y: content.y + content.height - PROMPT_HEIGHT - PROMPT_MARGIN,
        width: prompt_width,
        height: PROMPT_HEIGHT,
    });
    Layout {
        window: Rectangle {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        content,
        content_corner_radius: if video_fullscreen {
            0.0
        } else {
            SIDEBAR_TILE_CORNER_RADIUS
        },
        prompt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: LayoutInput = LayoutInput {
        width: 1280.0,
        height: 800.0,
        titlebar_height: 52.0,
        window_fullscreen: false,
        video_fullscreen: false,
    };

    fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Rectangle {
        Rectangle {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn leaves_room_for_the_titlebar_and_sidebar_and_a_gap_on_the_top_right_and_bottom() {
        assert_eq!(
            compute_layout(WINDOW).content,
            rectangle(64.0, 62.0, 1206.0, 728.0)
        );
        assert_eq!(compute_layout(WINDOW).content_corner_radius, 14.0);
    }

    #[test]
    fn drops_the_titlebar_in_window_fullscreen_but_keeps_the_sidebar() {
        let layout = compute_layout(LayoutInput {
            window_fullscreen: true,
            ..WINDOW
        });
        assert_eq!(layout.content, rectangle(64.0, 10.0, 1206.0, 780.0));
    }

    #[test]
    fn gives_a_fullscreen_video_the_whole_window() {
        let layout = compute_layout(LayoutInput {
            video_fullscreen: true,
            ..WINDOW
        });
        assert_eq!(layout.content, rectangle(0.0, 0.0, 1280.0, 800.0));
        assert_eq!(layout.content_corner_radius, 0.0);
        assert_eq!(layout.prompt, None);
    }

    #[test]
    fn centres_the_prompt_near_the_bottom_of_the_page_area() {
        let Layout {
            content, prompt, ..
        } = compute_layout(WINDOW);
        let prompt = prompt.expect("room for the prompt");
        assert_eq!(prompt.width, 480.0);
        assert_eq!(
            prompt.x + prompt.width / 2.0,
            content.x + content.width / 2.0
        );
        assert_eq!(prompt.y + prompt.height, content.y + content.height - 24.0);
    }

    #[test]
    fn hides_the_prompt_when_the_page_area_is_too_narrow_for_it() {
        let narrow = LayoutInput {
            width: 360.0,
            ..WINDOW
        };
        assert_eq!(compute_layout(narrow).prompt, None);
    }
}

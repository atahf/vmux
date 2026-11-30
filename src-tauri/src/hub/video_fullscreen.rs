#[derive(Default)]
pub struct VideoFullscreen {
    platform_id: Option<String>,
    went_fullscreen_for_the_video: bool,
}

pub type MakeTheWindowFullscreen = Option<bool>;

impl VideoFullscreen {
    pub fn is_showing(&self, platform_id: &str) -> bool {
        self.platform_id.as_deref() == Some(platform_id)
    }

    pub fn entered(
        &mut self,
        platform_id: &str,
        window_is_fullscreen: bool,
    ) -> MakeTheWindowFullscreen {
        self.platform_id = Some(platform_id.to_string());
        if window_is_fullscreen {
            return None;
        }
        self.went_fullscreen_for_the_video = true;
        Some(true)
    }

    pub fn left(&mut self, platform_id: &str) -> MakeTheWindowFullscreen {
        if !self.is_showing(platform_id) {
            return None;
        }
        self.platform_id = None;
        std::mem::take(&mut self.went_fullscreen_for_the_video).then_some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Window {
        fullscreen: bool,
    }

    impl Window {
        fn apply(&mut self, change: MakeTheWindowFullscreen) {
            if let Some(fullscreen) = change {
                self.fullscreen = fullscreen;
            }
        }
    }

    #[test]
    fn takes_the_window_fullscreen_for_a_video_and_back_out_after_it() {
        let mut window = Window { fullscreen: false };
        let mut video = VideoFullscreen::default();

        window.apply(video.entered("netflix", window.fullscreen));
        assert!(window.fullscreen);
        assert!(video.is_showing("netflix"));

        window.apply(video.left("netflix"));
        assert!(!window.fullscreen);
        assert!(!video.is_showing("netflix"));
    }

    #[test]
    fn leaves_a_window_the_user_made_fullscreen_as_it_was() {
        let mut window = Window { fullscreen: true };
        let mut video = VideoFullscreen::default();

        window.apply(video.entered("youtube", window.fullscreen));
        window.apply(video.left("youtube"));

        assert!(window.fullscreen);
    }

    #[test]
    fn ignores_another_platform_leaving_fullscreen() {
        let mut window = Window { fullscreen: false };
        let mut video = VideoFullscreen::default();

        window.apply(video.entered("twitch", window.fullscreen));
        window.apply(video.left("kick"));

        assert!(window.fullscreen);
        assert!(video.is_showing("twitch"));
    }
}

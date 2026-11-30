#[derive(Debug, PartialEq, Eq)]
pub enum Afterwards {
    Show(String),
    PutBehindTheScreen(String),
}

#[derive(Default)]
pub struct PictureInPicture {
    showing_platform_id: Option<String>,
}

impl PictureInPicture {
    pub fn platform_id(&self) -> Option<&str> {
        self.showing_platform_id.as_deref()
    }

    pub fn is_showing(&self, platform_id: &str) -> bool {
        self.platform_id() == Some(platform_id)
    }

    pub fn entered(
        &mut self,
        platform_id: &str,
        is_on_screen: impl Fn(&str) -> bool,
    ) -> Option<Afterwards> {
        let replaced = self.showing_platform_id.replace(platform_id.to_string())?;
        let took_over_from_another_platform = replaced != platform_id;
        (took_over_from_another_platform && !is_on_screen(&replaced))
            .then_some(Afterwards::PutBehindTheScreen(replaced))
    }

    pub fn left(
        &mut self,
        platform_id: &str,
        video_is_still_playing: bool,
        is_on_screen: impl Fn(&str) -> bool,
    ) -> Option<Afterwards> {
        if !self.is_showing(platform_id) {
            return None;
        }
        self.showing_platform_id = None;
        if is_on_screen(platform_id) {
            return None;
        }
        let platform_id = platform_id.to_string();
        Some(if video_is_still_playing {
            Afterwards::Show(platform_id)
        } else {
            Afterwards::PutBehindTheScreen(platform_id)
        })
    }

    pub fn forget(&mut self, platform_id: &str) {
        if self.is_showing(platform_id) {
            self.showing_platform_id = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL_PLAYING: bool = true;
    const PAUSED: bool = false;

    fn on_screen(platform: &'static str) -> impl Fn(&str) -> bool {
        move |platform_id| platform_id == platform
    }

    #[test]
    fn knows_which_platforms_video_it_shows() {
        let mut pip = PictureInPicture::default();
        assert_eq!(pip.entered("netflix", on_screen("netflix")), None);

        assert_eq!(pip.platform_id(), Some("netflix"));
        assert!(pip.is_showing("netflix"));
        assert!(!pip.is_showing("youtube"));
    }

    #[test]
    fn leaves_the_platform_on_screen_alone_when_its_video_comes_back() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("netflix"));

        assert_eq!(
            pip.left("netflix", STILL_PLAYING, on_screen("netflix")),
            None
        );
        assert_eq!(pip.platform_id(), None);
    }

    #[test]
    fn shows_the_platform_again_when_its_video_is_sent_back_still_playing() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("youtube"));

        assert_eq!(
            pip.left("netflix", STILL_PLAYING, on_screen("youtube")),
            Some(Afterwards::Show("netflix".into()))
        );
    }

    #[test]
    fn puts_a_hidden_platform_behind_the_screen_when_its_video_is_closed() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("youtube"));

        assert_eq!(
            pip.left("netflix", PAUSED, on_screen("youtube")),
            Some(Afterwards::PutBehindTheScreen("netflix".into()))
        );
    }

    #[test]
    fn puts_a_hidden_platform_behind_the_screen_when_another_platforms_video_takes_over() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("youtube"));

        assert_eq!(
            pip.entered("youtube", on_screen("youtube")),
            Some(Afterwards::PutBehindTheScreen("netflix".into()))
        );
        assert_eq!(pip.platform_id(), Some("youtube"));
    }

    #[test]
    fn ignores_a_video_leaving_after_another_platforms_video_took_over() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("youtube"));
        pip.entered("youtube", on_screen("youtube"));

        assert_eq!(
            pip.left("netflix", STILL_PLAYING, on_screen("youtube")),
            None
        );
        assert_eq!(pip.platform_id(), Some("youtube"));
    }

    #[test]
    fn forgets_a_platform_whose_page_is_closed() {
        let mut pip = PictureInPicture::default();
        pip.entered("netflix", on_screen("youtube"));
        pip.forget("netflix");

        assert_eq!(pip.platform_id(), None);
    }
}

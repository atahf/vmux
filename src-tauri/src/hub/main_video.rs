const FIND_THE_MAIN_VIDEO: &str = r#"
  const sizeOnScreen = (video) => {
    const { width, height } = video.getBoundingClientRect();
    const hasNothingToShow = video.readyState === 0;
    return hasNothingToShow ? 0 : width * height * (video.paused ? 0.5 : 1);
  };
  const mainVideo = () => {
    let largest = null;
    let largestSize = 0;
    for (const video of document.querySelectorAll("video")) {
      const size = sizeOnScreen(video);
      if (size > largestSize) { largest = video; largestSize = size; }
    }
    return largest;
  };
"#;

pub fn size_of_the_main_video() -> String {
    format!(
        "(() => {{ {FIND_THE_MAIN_VIDEO} const video = mainVideo(); return video ? sizeOnScreen(video) : 0; }})()"
    )
}

pub fn show_the_main_video_in_picture_in_picture() -> String {
    format!(
        r#"(() => {{
  {FIND_THE_MAIN_VIDEO}
  const video = mainVideo();
  if (!video) return "no video";
  video.disablePictureInPicture = false;
  if (video.webkitSupportsPresentationMode && !document.pictureInPictureEnabled) {{
    video.webkitSetPresentationMode("picture-in-picture");
    return "asked webkit";
  }}
  video.requestPictureInPicture().catch((error) => console.error("[vmux] picture in picture:", error));
  return "asked";
}})()"#
    )
}

pub const LEAVE_PICTURE_IN_PICTURE: &str = r#"(() => {
  if (document.pictureInPictureElement) document.exitPictureInPicture().catch(() => {});
  for (const video of document.querySelectorAll("video")) {
    if (video.webkitPresentationMode === "picture-in-picture") video.webkitSetPresentationMode("inline");
  }
})()"#;

pub const PAUSE_MEDIA_AND_EXIT_FULLSCREEN: &str = r#"(() => {
  document.querySelectorAll("video,audio").forEach((media) => { try { media.pause(); } catch {} });
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
})()"#;

(() => {
  const tauri = window.__TAURI_INTERNALS__;
  if (!tauri || window.top !== window) return;

  const say = (message) => {
    tauri.invoke("platform_page_said", { message }).catch(() => {});
  };

  const BEFORE_THE_PAGE_HEARS_IT = true;
  const MS_FOR_THE_CLOSE_BUTTON_TO_PAUSE_THE_VIDEO = 150;
  const MS_TO_GATHER_A_BURST_OF_MEDIA_EVENTS = 200;
  const MEDIA_EVENTS_AFTER_WHICH_A_VIDEO_MAY_SHOW_OR_BE_GONE = [
    "loadedmetadata",
    "emptied",
    "playing",
    "pause",
  ];

  const isPlaying = (target) =>
    target instanceof HTMLVideoElement && !target.paused && !target.ended;

  window.addEventListener(
    "enterpictureinpicture",
    () => say({ type: "pictureInPicture", on: true, playing: true }),
    BEFORE_THE_PAGE_HEARS_IT,
  );
  window.addEventListener(
    "leavepictureinpicture",
    ({ target }) => {
      setTimeout(
        () => say({ type: "pictureInPicture", on: false, playing: isPlaying(target) }),
        MS_FOR_THE_CLOSE_BUTTON_TO_PAUSE_THE_VIDEO,
      );
    },
    BEFORE_THE_PAGE_HEARS_IT,
  );

  let burst;
  const tellOnceForTheWholeBurst = () => {
    burst ??= setTimeout(() => {
      burst = undefined;
      say({ type: "videosChanged" });
    }, MS_TO_GATHER_A_BURST_OF_MEDIA_EVENTS);
  };
  for (const mediaEvent of MEDIA_EVENTS_AFTER_WHICH_A_VIDEO_MAY_SHOW_OR_BE_GONE) {
    window.addEventListener(mediaEvent, tellOnceForTheWholeBurst, BEFORE_THE_PAGE_HEARS_IT);
  }

  const isFullscreen = () =>
    Boolean(document.fullscreenElement ?? document.webkitFullscreenElement);
  let wasFullscreen = false;
  const tellWhetherFullscreen = () => {
    const now = isFullscreen();
    if (now === wasFullscreen) return;
    wasFullscreen = now;
    say({ type: "fullscreen", on: now });
  };
  document.addEventListener("fullscreenchange", tellWhetherFullscreen, BEFORE_THE_PAGE_HEARS_IT);
  document.addEventListener(
    "webkitfullscreenchange",
    tellWhetherFullscreen,
    BEFORE_THE_PAGE_HEARS_IT,
  );

  let lastAddress = location.href;
  const tellWhereItIsNow = () => {
    if (location.href === lastAddress) return;
    lastAddress = location.href;
    say({ type: "moved" });
  };
  for (const method of ["pushState", "replaceState"]) {
    const original = history[method];
    history[method] = function (...args) {
      const result = original.apply(this, args);
      tellWhereItIsNow();
      return result;
    };
  }
  window.addEventListener("popstate", tellWhereItIsNow, BEFORE_THE_PAGE_HEARS_IT);
  window.addEventListener("hashchange", tellWhereItIsNow, BEFORE_THE_PAGE_HEARS_IT);

  const iconAddresses = () =>
    [...document.querySelectorAll("link[rel~='icon' i], link[rel^='apple-touch-icon' i]")]
      .map((link) => link.href)
      .filter((href) => /^https?:/i.test(href));
  window.addEventListener(
    "DOMContentLoaded",
    () => {
      const urls = iconAddresses();
      if (urls.length > 0) say({ type: "icons", urls });
    },
    { once: true },
  );
})();

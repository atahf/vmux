# vmux

## 0.0.3

### Patch Changes

- Configure login popups with vmux's `webview` data folder and browser arguments on Windows so opening a popup stays on the same WebContext and never falls back to the default app data directory. ([#12](https://github.com/atahf/vmux/pull/12))
- Update Tauri, Rust, and frontend dependencies. ([#14](https://github.com/atahf/vmux/pull/14))
- Generated vmux's TypeScript IPC types, commands, and events directly from the Rust core using `tauri-specta`, replacing the hand-maintained IPC bridge. ([#9](https://github.com/atahf/vmux/pull/9))
- Wait for platforms queued to sign out at startup before refreshing their icons, and give temporary data webviews unique labels so concurrent platform data operations do not collide. ([#11](https://github.com/atahf/vmux/pull/11))
- Export shared layout dimensions and keyboard shortcut definitions from Rust into `src/lib/bindings.gen.ts` via `tauri-specta` so the frontend reads them from a single source of truth. ([#13](https://github.com/atahf/vmux/pull/13))

## 0.0.2

### Patch Changes

- Dragging platforms in the sidebar to reorder them no longer uses the system's drag and drop, so it works the same on macOS and Windows. Escape cancels a drag, and the sidebar scrolls when you drag near its top or bottom. ([#6](https://github.com/atahf/vmux/pull/6))
- On Windows, Restart to update now clears caches and signs platforms out as set, like quitting does, before installing. Quitting with an update ready no longer opens vmux again after it installs. ([#4](https://github.com/atahf/vmux/pull/4))

## 0.0.1

### Patch Changes

- First public release of vmux: all your streaming platforms in one window.

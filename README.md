# vmux

All your streaming platforms in one window.

vmux gives every streaming platform its own tab in the sidebar and its own saved sign-in, so you
switch between them without signing in and out. It has no account and no servers of its own.

## Features

- **Every account on its own.** Each platform keeps its own cookies and site storage.
- **The system's own engine.** WebView2 on Windows, WebKit on macOS.
- **Encrypted at rest.** vmux's files are encrypted with a key the Keychain or Credential Manager
  keeps.
- **Lock vmux.** Windows Hello, Touch ID or your Mac password every time vmux starts.
- **Picture in picture.** Keep a video playing on top while you switch platforms or apps.
- **Sign-ins you can move.** Export a platform's sign-in to a passphrase-locked file.
- **Signed updates.** vmux installs only updates signed with its own key.

## Install

Installers for Windows 10 or 11 (x64) and macOS 14 or later (Apple silicon) are on
[GitHub releases](https://github.com/atahf/vmux/releases).

## Building from source

You need [Bun](https://bun.sh) 1.4.5, [Rust](https://rustup.rs) stable and
[Tauri's prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
bun install
bun run dev
```

## Contributing

vmux is a personal project and doesn't take pull requests. If you run into a bug or have an idea,
[open an issue](https://github.com/atahf/vmux/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).

vmux is released under the [MIT License](LICENSE).

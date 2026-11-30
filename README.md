<div align="center">
  <img src="docs/src/assets/icon.png" width="96" height="96" alt="" />
  <h1>vmux</h1>
  <p><strong>All your streaming platforms in one window.</strong></p>
  <p>
    <a href="https://vmux.atahf.dev/releases/">Download</a> ·
    <a href="https://vmux.atahf.dev/docs/">User guide</a> ·
    <a href="SECURITY.md">Security</a>
  </p>
  <img src="docs/src/assets/mockups/hero.webp" alt="The vmux window, with a sidebar of platform icons on the left and a streaming site on the right" />
</div>

vmux gives every streaming platform its own tab in the sidebar and its own saved sign-in, so you
switch between them without signing in and out. It has no account and no servers of its own.

## Features

- **Every account on its own.** Each platform keeps its own cookies and site storage. Add the same
  site twice and both accounts stay signed in side by side.
- **The system's own engine.** Pages run in WebView2 on Windows and WebKit on macOS, so protected
  video plays the way it does in Edge or Safari.
- **Encrypted at rest.** vmux's files are encrypted with a key the Keychain or Credential Manager
  keeps, and your platforms' browser data stays encrypted while vmux is closed.
- **Lock vmux.** Ask for Windows Hello, Touch ID or your Mac password every time vmux starts.
- **Picture in picture.** Keep a video playing in a small window on top while you switch platforms
  or apps.
- **Launchpad and shortcuts.** Jump to any platform by name, or straight to the first nine with
  <kbd>Ctrl</kbd>+<kbd>1</kbd>–<kbd>9</kbd> (<kbd>⌘</kbd>+<kbd>1</kbd>–<kbd>9</kbd> on macOS).
- **Sign-ins you can move.** Export a platform's sign-in to a file locked with a passphrase, and
  import it on another computer.
- **Signed updates.** Check for updates from Settings → About, or turn on automatic updates. vmux
  installs only updates signed with its own key.

<table>
  <tr>
    <td><img src="docs/src/assets/mockups/launchpad.webp" alt="The Launchpad, a grid of platform tiles with a search field above it" /></td>
    <td><img src="docs/src/assets/mockups/picture-in-picture.webp" alt="vmux showing one platform while another platform's video plays in a small window on top" /></td>
  </tr>
  <tr>
    <td align="center">The Launchpad</td>
    <td align="center">Picture in picture</td>
  </tr>
</table>

## Install

| System  | Requirements                     | Installer                              |
| ------- | -------------------------------- | -------------------------------------- |
| Windows | Windows 10 or 11, x64            | `vmux-<version>-windows-x64-setup.exe` |
| macOS   | Apple silicon, macOS 14 or later | `vmux-<version>-macos-arm64.dmg`       |

Get the installer from the [download page](https://vmux.atahf.dev/releases/) or
[GitHub releases](https://github.com/atahf/vmux/releases).

- **Windows:** the installer sets vmux up for your account and opens it. It isn't code-signed yet,
  so SmartScreen may warn first: choose **More info**, then **Run anyway**.
- **macOS:** open the disk image and drag vmux into Applications. The app is signed and notarized.

Then add your first platform with the **+** in the sidebar: give the site's address, such as
`example.com`, and sign in. The [user guide](https://vmux.atahf.dev/docs/) covers the rest.

## Privacy and security

When vmux quits, it keeps only each platform's sign-in and clears caches, history and form data.
You can sign a platform out every time vmux quits, or export and remove it. vmux talks to the sites
you add, and to GitHub when it checks for updates.

[SECURITY.md](SECURITY.md) explains what vmux protects against and how to report a vulnerability
privately.

## Building from source

vmux is built with [Tauri](https://tauri.app): React pages in `src` and a Rust core in
`src-tauri`. You need [Bun](https://bun.sh) 1.4.5, [Rust](https://rustup.rs) stable and
[Tauri's prerequisites](https://tauri.app/start/prerequisites/) for your system.

```sh
bun install
bun run dev
```

To build an installer, run `bun run build:win` or `bun run build:mac`. Without the updater signing
key, add `-- --config '{"bundle":{"createUpdaterArtifacts":false}}'`.

## Contributing

vmux is a personal project and doesn't take pull requests. If you run into a bug or have an idea,
[open an issue](https://github.com/atahf/vmux/issues). See [CONTRIBUTING.md](CONTRIBUTING.md).

vmux is released under the [MIT License](LICENSE).

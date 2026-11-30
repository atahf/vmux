# Security

vmux is a small personal project. If you find a security problem, please report it privately
through [GitHub's vulnerability reporting](https://github.com/atahf/vmux/security/advisories/new)
rather than in a public issue. Say which version and system you're on and how to reproduce it. I'll
look at it when I can and fix it in a later release.

Problems in what vmux is built on are better reported to their own projects:

- Tauri: [Tauri's security policy](https://github.com/tauri-apps/tauri/security/policy)
- WebView2: [Microsoft Security Response Center](https://msrc.microsoft.com/report)
- WebKit: [WebKit's security policy](https://webkit.org/security-policy/)

## What vmux tries to protect

vmux aims to keep your data safe from someone who gets a copy of your files, such as from a stolen
disk or a backup, and partly from other programs while vmux is closed:

- vmux's own files are encrypted with a key kept in the Keychain (macOS) or Credential Manager
  (Windows).
- Your platforms' cookies and site storage are encrypted while vmux is closed: in an encrypted disk
  image on macOS, and with Windows file encryption where Windows has it.
- Exported sign-ins are locked with a passphrase vmux doesn't keep.
- Caches, history and form data are cleared when vmux quits. **Sign out when vmux quits** clears a
  platform's sign-in too.
- **Lock vmux** asks for Windows Hello, Touch ID or your Mac password when vmux starts.
- Platform pages are treated as websites and can't reach vmux's own pages or commands, download
  files, or use the camera, microphone or location.
- Updates are installed only when signed with vmux's own key.

It can't protect against malware that runs while vmux is open or with admin rights. On Windows,
other programs running as you can read the sign-ins of platforms even while vmux is closed, unless
they sign out when vmux quits. Full-disk encryption is still the best protection for a lost or
stolen computer.

The [security page](https://vmux.atahf.dev/docs/security/) on the website has more detail.

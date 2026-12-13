---
"vmux": patch
---

Export shared layout dimensions and keyboard shortcut definitions from Rust into `src/lib/bindings.gen.ts` via `tauri-specta` so the frontend reads them from a single source of truth.

# Roadmap

## v0.2 (Current)
- Zero-background portable Rust + Win32 / Direct2D / DirectWrite / DWM launcher
- Multi-group support via `.lnk` + distinct `AppUserModelID`
- Tabs, drag-and-drop (apps, shortcuts, files, folders), manual/MRU/grouped/A–Z sorting
- Instant search in every language, with accents and similar marks optional, + keyboard navigation
- Auto shell icon extraction + `.bgra` cache + custom image/icon + color emoji icons
- Own tabs, Desktop and Start Menu can be used alone or in any mix; single tabs can be hidden, also with a middle click
- Rename, hide and delete for own tabs in the menu and in Settings; small window with common emoji
- Lazy-loaded Desktop tab with `mtime` caching
- Toggleable corner system shortcuts (This PC, Documents, Network, Recycle Bin, Downloads, Control Panel)
- 19 languages with OS auto-detection
- Small default window, taller on the Desktop and Start Menu tabs; the Start Menu tab is an A to Z list
- Update check and installation from GitHub Releases, per-user installer
- Native Win32 settings, item editor, and input dialogs

## Potential Future Additions
- **Drag-to-tab** moving of items
- **Custom color/opacity accent** settings per group
- **Import from AppGroup / Taskbar Groups** JSON configs
- **Optional Hover Helper (separate process):** Opening on taskbar icon hover is intentionally **not** part of the core `angru.exe` because Windows 11 exposes no native taskbar-hover launch event—implementing hover requires a persistent background watcher (mouse hook or UI Automation polling), which conflicts with the `0 MB RAM / 0% CPU` zero-background invariant. If desired later, it can be built as a tiny standalone opt-in companion (`angru-hover.exe`).

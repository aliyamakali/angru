# angru

Ultra-fast, ultra-lightweight, portable **Windows 11** taskbar shortcut group launcher built with **Rust + pure Win32 / Direct2D / DirectWrite / DWM**.

> **Türkçe:** Görev çubuğuna (`explorer.exe`) hiç müdahale etmeden çalışan, arka planda **sıfır** süreç tutan (kapalıyken `0 MB RAM`), tıkladığınızda anında açılıp kısayolu başlatınca kapanan, taşınabilir Windows 11 kısayol grup başlatıcısı.

## Features / Özellikler
- **Zero Background Process:** Runs only while open; closes on launch, `Esc`, click-outside, or clicking the same pinned icon again.
- **Instant Cold Start:** Pure Win32 + Direct2D + pre-decoded raw BGRA icon cache (`.bgra`) with zero decompression overhead.
- **Multi-Group Taskbar Pinning:** Use a single `angru` icon or create multiple independent group shortcuts (`.lnk` with distinct `AppUserModelID`) and pin each to the Windows 11 taskbar.
- **Tabs & Sub-Groups:** Organize shortcuts across multiple tabs and optional sub-groups inside each tab.
- **Lazy Desktop Tab:** Optional tab that automatically displays your Desktop shortcuts without slowing down startup on other tabs.
- **Drag & Drop:** Drop `.exe`, `.lnk`, `.url`, files, or folders directly onto the window to add them immediately.
- **Icons & Emojis:** Auto-extracts app/shortcut/folder icons on add, supports manual custom icons (`.ico`, `.png`, `.exe`, `.dll`, `.jpg`, `.bmp`, `.webp`), or zero-I/O native color **emoji** icons.
- **Instant Search & Sorting:** Turkish-aware search. The search bar is on by default in the Desktop and Start Menu tabs; in your own tabs turn it on with the 🔍 button or `Ctrl+F`, then just type. Plus **Manual**, **Most Recent (MRU)**, **Grouped**, and **A–Z** sorting.
- **Corner System Shortcuts:** Toggle **This PC**, **Documents**, **Network**, **Recycle Bin**, **Downloads**, and **Control Panel** in the footer corner.
- **19 Languages:** TR, EN, DE, FR, ES, PT, IT, NL, PL, RU, UK, JA, KO, ZH, HI, ID, AR, MS, UR.
- **Portable:** All config, groups, icon cache, and shortcuts stay in `data/` next to `angru.exe`.

## Build & Run
```powershell
cargo test
cargo build --release
.\target\release\angru.exe
```

### CLI Flags
- `--group <id>` — Open a specific group (default: `main`).
- `--data-dir <path>` — Override portable `data/` directory path.
- `--bench` — Measure cold-start to first Direct2D frame time and exit.

## Pinning to Windows 11 Taskbar
1. Copy `target\release\angru.exe` to your preferred folder (e.g., `C:\Tools\angru\angru.exe`).
2. Run `angru.exe`, open **Settings (`⚙`)**, and click **Create Taskbar Shortcut** for the default group or any new group you create.
3. In the opened `data\shortcuts\` folder, right-click the `.lnk` file → **Show more options** → **Pin to taskbar**.

## Keyboard Shortcuts
- **Ctrl+F:** Show or hide the search bar of the current tab
- **Type anywhere:** Instant search (while the search bar is shown)
- **Arrow keys:** Move selection
- **Enter:** Launch selected shortcut
- **Tab / Ctrl+Tab:** Switch tabs
- **Esc:** Clear search, or close window
- **Ctrl+V:** Paste into search box

## License / Lisans
[MIT](LICENSE) © 2026 aliyamakali

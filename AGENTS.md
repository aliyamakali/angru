# AGENTS.md — Developer & AI Agent Guide for `angru`

Welcome! This file gives any AI coding agent or human developer immediate context on **angru**, its hard performance constraints, architecture, data schemas, and workflows.

## 1. Project Identity
- **Name:** `angru`
- **Purpose:** Ultra-fast, ultra-lightweight, portable Windows 11 taskbar shortcut group launcher.
- **Tech Stack:** Rust (edition 2021) + pure Win32 / Direct2D / DirectWrite / DWM / WIC (`windows = "0.58"`).
- **External Dependencies (Keep Minimal):** `windows`, `serde`, `serde_json` ONLY.

## 2. Hard Invariants (DO NOT VIOLATE)
1. **Zero Background Process:** `angru.exe` starts when clicked, opens the flyout, launches the selected target (or closes on `Esc` / click outside / second click of the same pinned icon), and terminates completely (`0 MB RAM`, `0% CPU` when closed). Do **not** add tray daemons, background watchers, or persistent services. Closing the window also ends a running update check or download; only a file swap the user agreed to is finished first (`update::cancel_before_exit`).
2. **Ultra-Fast Cold Start (<40 ms target):**
   - Keep `#![windows_subsystem = "windows"]` so there is never a console flash.
   - Never add Qt, WebView2, Electron, Tauri, tokio, `image`, or `png` crates.
   - Never decode `.exe`/`.ico`/`.png` live on startup. All icons must go through the zero-decode raw premultiplied BGRA disk cache (`data/cache/icons/<hash>.bgra`).
   - Emoji icons render directly via DirectWrite `Segoe UI Emoji` (`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`) with zero disk I/O.
   - The Desktop tab MUST remain lazy-loaded (only scanned when selected, cached by folder `mtime`).
3. **Portable Data Layout:** All user state lives next to `angru.exe` inside `data/` (`--data-dir <path>` overrides for testing).
4. **Network:** The only network use is the update check in `src/update/` (WinHTTP, HTTPS, GitHub hosts only). It runs after the first frame, at most once a day, can be turned off, and installs only after the user agrees and the SHA-256 value matches.
5. **Never Hook `explorer.exe`:** Taskbar integration uses standard `.lnk` shortcuts with distinct `AppUserModelID` (`angru.group.<id>`).

## 3. Repository Layout
```text
angru/
├── AGENTS.md                 # This file
├── README.md / README.tr.md  # User guide in English and Turkish: keep both in step
├── Cargo.toml                # Minimal deps & aggressive release profile
├── build.rs                  # Generates default ICO & embeds manifest/icon via rc.exe
├── assets/
│   └── angru.manifest        # PerMonitorV2 DPI + Common Controls v6
├── installer/                # Per-user installer (Inno Setup 6), pictures of its last page
├── .github/workflows/        # Builds and tests both downloads for a version tag
├── docs/                     # Also the website (GitHub Pages): index.html, tr/, llms.txt, img/
│   ├── ARCHITECTURE.md       # Deep technical design
│   └── ROADMAP.md            # Feature roadmap & hover trade-off note
└── src/
    ├── main.rs               # Entry point, CLI flags (--group, --data-dir, --bench)
    ├── model/                # Config, Group, Tab, ShortcutItem, search/sort, storage
    ├── i18n/                 # Compile-time checked 19-language localization table
    ├── icons/                # Shell/WIC extraction & raw .bgra disk cache
    ├── platform/             # Win32 shell launch, .lnk creator, DWM Acrylic, DPI, dialogs
    ├── update/               # Update check, download, verification and file swap
    ├── desktop/              # Lazy Desktop tab scanner & mtime cache
    └── ui/                   # Direct2D renderer, pure layout/hit-test, WndProc, native dialogs
```

## 4. Portable `data/` Layout
```text
data/
├── config.json               # AppConfig (language, theme, sort, tile_size, system shortcuts)
├── groups/
│   └── <group_id>.json       # GroupData (tabs, items, MRU stats)
├── cache/
│   ├── update.json           # Time of the last update check and latest known version
│   ├── icons/<fnv1a64>.bgra  # [u32 width][u32 height][width*height*4 PBGRA bytes]
│   ├── group_icons/<id>.ico  # Auto-generated 2×2 composite group taskbar icon
│   └── desktop_index.json    # Cached Desktop tab entries + folder mtime signature
└── shortcuts/
    └── <group_id>.lnk        # Generated taskbar-pinnable shortcuts
```

## 5. Common Commands
Run from the repository root:
```powershell
cargo test                      # Run all unit tests
cargo build --release           # Build stripped LTO release binary
.\target\release\angru.exe --bench   # Measure cold-start to first-frame time
.\target\release\angru.exe --group main
.\target\release\angru.exe --data-dir .\test_data
```

## 6. Conventions for Extending `angru`
- **Window size:** The user's own tabs open at 3 x 2 tiles, the Desktop tab taller, and the Start Menu tab taller still, as an A to Z list. The defaults come from the constants in `src/ui/layout.rs`; sizes the user sets are saved separately.
- **Hidden tabs:** Hiding is not deleting. Use `ordered_tab_ids` / `visible_own_tabs` for anything the user sees or adds to, and keep at least one tab visible.
- **Tab actions:** Rename, Hide and Delete come from `append_tab_actions`, in this order everywhere. The last own tab can be hidden but not deleted. Settings edits a copy; `apply_tab_edits` takes it over on Save.
- **Emoji:** An emoji may have several code points: never cut the text. The emoji window (`src/ui/emoji.rs`) is created only when opened.
- **Search:** Match names with `fold_for_search`; `normalize_for_search` is for sorting and duplicate checks.
- **Release:** Raise the version in `Cargo.toml`, push a tag such as `v0.2.0`, check the draft release, then publish it. Keep the names `angru.exe` and `angru-setup.exe`: the updater looks for `angru.exe`.
- **Windows 10:** Supported as a trial. `apply_window_style` returns whether there is a backdrop; without one the window is drawn opaque. A push to the `windows-10` branch, or starting the workflow by hand, tests this on Windows Server 2022: look at `windows-10-pictures`.
- **Installer's last page:** It shows how to pin angru, with `installer/pin-<language>-<100|200>.png`. The release workflow saves a picture of the page as `installer-pictures`: look at it before publishing.
- **Adding a language:** Add a `pub const XX: Strings = Strings { ... };` in `src/i18n/`, register it in `LANGUAGES`, and map its Win32 `LANG_*` constant in `detect_system_lang()`. The compiler enforces 100% key coverage.
- **Adding a UI element:** Put all rectangle math and hit-testing inside `src/ui/layout.rs` so it remains unit-testable without creating a window.
- **Opening modal UI (menus/dialogs/pickers):** Always set `state.modal_open = true` before opening and restore it to `false` (followed by `SetForegroundWindow(hwnd)`) afterward so `WM_ACTIVATE(WA_INACTIVE)` does not prematurely close the flyout.
- **GDI / COM hygiene:** Always destroy `HICON`, `HBITMAP`, `HDC`, and free `CoTaskMemFree` pointers returned by Shell APIs.

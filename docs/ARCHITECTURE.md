# Architecture

## Startup Lifecycle (Zero-Background Model)
1. Entry point (`main.rs`) captures `Instant::now()` and parses CLI flags (`--group`, `--data-dir`, `--bench`).
2. Initializes COM (apartment-threaded) and sets `PerMonitorV2` DPI awareness.
3. Sets process `AppUserModelID` to `angru.group.<id>` so Windows 11 maps each group to its own taskbar button.
4. **Single-Instance Toggle:** Searches for an existing window titled `angru::<id>`. If found, posts `WM_CLOSE` to it and exits immediately (clicking the pinned icon toggles open/close cleanly).
5. Loads `data/config.json` and `data/groups/<id>.json` (creates defaults if missing).
6. Computes flyout position via cursor position + monitor `rcWork` vs `rcMonitor` edge detection.
7. Creates borderless `WS_POPUP` window (`WS_EX_TOPMOST | WS_EX_TOOLWINDOW`), applies DWM rounded corners, immersive dark/light mode, and Acrylic transient backdrop. Where Windows has no such backdrop (Windows 10), the window is drawn opaque with the same colors.
8. Initializes Direct2D (`ID2D1HwndRenderTarget` with `D2D1_RENDER_TARGET_TYPE_SOFTWARE` to skip ~70–90 ms of D3D11/DXGI hardware init) + DirectWrite + reusable text formats and renders Frame 1 once via `UpdateWindow`.

## Dynamic 2×2 Composite Group Icon (`src/icons/composite.rs`)
Each group's taskbar shortcut (`.lnk`) uses an auto-generated multi-size 32-bit `.ico` (`32×32`, `48×48`, `64×64`) saved at `data/cache/group_icons/<group_id>.ico`:
- Displays up to the group's first 4 shortcuts in a **2×2 grid** inside a rounded dark-slate box with a subtle 1px border (or 4 Fluent accent squares when empty).
- Supports app/folder/custom `.bgra` icons (bilinear downsampling) **and** color emojis (rasterized on demand via Direct2D WIC bitmap target + `Segoe UI Emoji`).
- Regenerated **only** when items/icons change or when creating a `.lnk` shortcut, calling `SHChangeNotify(SHCNE_ASSOCCHANGED)` so Windows Explorer refreshes the icon—**zero startup overhead**.

## Zero-Decode Icon Cache (`.bgra`)
Standard PNG/ICO decoding adds unnecessary CPU and crate bloat. Instead, `angru` extracts icons **once when added**:
- **Shell icons (`.exe`, `.lnk`, folders, files):** `SHGetFileInfoW` / `SHGetImageList(SHIL_EXTRALARGE)` → `HICON` → 32-bit DIB section (mask-derived alpha fallback for legacy icons) → premultiplied BGRA.
- **Custom images (`.ico`, `.png`, `.jpg`, `.bmp`, `.webp`):** Decoded via built-in Windows Imaging Component (`IWICImagingFactory`) → scaled to `64×64` → converted to `GUID_WICPixelFormat32bppPBGRA`.
- **Disk format (`data/cache/icons/<fnv1a64>.bgra`):**
  - Bytes `0..4`: `u32` little-endian width
  - Bytes `4..8`: `u32` little-endian height
  - Bytes `8..`: raw premultiplied BGRA pixels passed directly to `ID2D1RenderTarget::CreateBitmap`.
- **Emoji icons:** Bypass the icon cache completely and render directly via `Segoe UI Emoji` with `D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`.

## Hybrid UI Strategy
- **Main Flyout:** Custom Direct2D + DirectWrite surface for ultra-fast startup, crisp typography, smooth color emoji rendering, and Fluent Acrylic styling.
- **Layout Engine (`src/ui/layout.rs`):** Pure deterministic geometry & hit-testing separated from Win32 window state so it is directly unit-testable.
- **Dialogs & Context Menus:** Lightweight native Win32 dialogs (`Segoe UI`) and `TrackPopupMenuEx` popup menus—zero startup cost because they are only created when invoked.

## Sections and Hidden Tabs
- `GroupData.sections` holds three switches for each group: own tabs, Desktop, Start Menu. It is written only after the user changes one. Until then `show_desktop_tab` and `show_start_menu_tab` from `config.json` apply, as before version 0.2.2.
- `TabData.hidden` hides a single own tab. Hiding never touches items, order, view or sizes.
- `ordered_tab_ids` returns the visible tabs. Only a visible tab is ever opened, so hidden sections are not scanned. At least one tab stays visible.
- With one visible tab there is no tab row, and pin and settings move to the toolbar. Window sizes are saved as if the row was there (`height_with_tab_row`).
- Adding something while no own tab is visible asks first. The taskbar icon uses visible own tabs only.
- Settings edits copies of the groups. On Save, `apply_tab_edits` takes over names, emoji, hidden and deleted tabs, so shortcuts and usage counts of the open group are kept. Cancel drops the copies.
- The question after a middle click is a Windows task dialog with Hide, Delete and Cancel in the language of angru.

## Emoji Window
- `src/ui/emoji.rs` draws 96 emoji with `Segoe UI Emoji` on a Direct2D DC target. Nothing is loaded before it opens, and moving the selection redraws two cells only.
- For all other emoji it points to the Windows panel (Win + .), which types into the emoji field.

## Lazy Desktop Tab
- Never scanned during startup when another tab is active.
- Scans `FOLDERID_Desktop` and `FOLDERID_PublicDesktop` only when the user switches to the Desktop tab.
- Uses combined directory modification time (`mtime`) stored in `data/cache/desktop_index.json` to skip re-scanning when unchanged.

## Window Size
- `DEFAULT_WINDOW_SIZE` (3 x 2 tiles), `TALL_WINDOW_HEIGHT` (6 rows, for the Desktop tab) and `START_MENU_WINDOW_HEIGHT` (14 list rows) are computed from the tile and bar sizes in `src/ui/layout.rs`.
- `src/platform/dwm.rs` limits the size to the monitor's work area. When a tab change resizes the window, the edge next to the taskbar stays in place.
- Only sizes set by the user are saved, separately for the user's own tabs, the Desktop tab and the Start Menu tab. `tall_window_size` is the shared field of version 0.2.0 and is still read.
- The Start Menu tab opens as an A to Z list until the user picks another view or order there.

## Search
- `fold_for_search` applies NFKC with the Windows `NormalizeString` function, then drops the marks of Latin, Greek and Cyrillic letters, Arabic vowel signs and the Hindi nukta, and turns katakana into hiragana.
- Marks that make another word stay: Japanese dakuten and Hindi vowel signs. It runs only while searching.

## Updates (`src/update/`)
1. After the first frame, a thread asks the GitHub API for the latest release if the last check is more than 24 hours old.
2. If the user agrees, `angru.exe` is downloaded next to the running file and checked: size, file type and the SHA-256 value GitHub reports.
3. The running file is renamed, the new one takes its place, and a failure puts the old one back. Leftover files are removed at the next start.
4. When the window closes, the process ends and removes a file that was downloaded but not installed.

The files are not code-signed: the check protects against damaged downloads, not against a taken-over GitHub account.

## Internationalization (i18n)
- 19 languages compiled directly into `.rodata` as `const Strings` structs.
- Zero `HashMap` lookups, zero runtime file parsing, compile-time guarantee that every language defines every key.
- Auto-detection via `GetUserDefaultUILanguage()` with English fallback.

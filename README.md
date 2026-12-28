# angru

**Taskbar shortcut groups for Windows 11** · [Türkçe](README.tr.md) · [aliyamakali.github.io/angru](https://aliyamakali.github.io/angru/)

angru adds a small window with your shortcuts in groups to the Windows 11 taskbar. Click its icon, pick a program, folder or website, and the window closes.

It opens on demand, like a flyout of the taskbar itself. **Nothing runs in the background**, and because the window closes on its own there is no X button.

**[Download the installer](https://github.com/aliyamakali/angru/releases/latest/download/angru-setup.exe)** · **[Download the portable exe](https://github.com/aliyamakali/angru/releases/latest/download/angru.exe)**

For 64-bit Windows 11. No administrator rights needed. The program is a single file of about 1 MB. The files are not code-signed yet, so Windows SmartScreen may warn you on the first start. SHA-256 values are in the [release notes](https://github.com/aliyamakali/angru/releases/latest) if you want to check your download.

<img src="docs/img/en-demo.gif" width="360" alt="Clicking the taskbar icon opens a small angru window with Word, Excel, PowerPoint, Outlook, Chrome and Calculator. The Desktop tab opens taller, typing exc finds Excel, and the window closes.">

## What it is good for

- **Programs in groups, one click away.** Make tabs such as Work or Media and put your programs, folders, files and websites in them. You can also pin several groups to the taskbar, each with its own icon.
- **A quick way to find a program.** The Windows Start menu does many things. angru has a Start Menu tab that only lists your programs, with a search box ready to type in. It does not replace or change the Start menu.
- **Fast access to the desktop.** The Desktop tab shows your desktop shortcuts without minimizing the windows in front of them.

## A very small window

The window is **very small**: 212 × 205 at 100% scaling, which is about **2% of a 1920 × 1080 screen**. That fits six shortcuts at the normal icon size.

The Desktop and Start Menu tabs hold more, so there the window grows to 481 high and shrinks again when you go back. You can resize both, and angru remembers each size.

<img src="docs/img/en-sizes.png" width="640" alt="The small window with six shortcuts next to the taller Desktop tab with eighteen">

<img src="docs/img/en-scale.png" width="640" alt="The angru window drawn at true size on an empty 1920 × 1080 area">

*Size illustration at 100% scaling, not a desktop screenshot.*

## How it works

- **Open:** click the angru icon on the taskbar.
- **Pick:** click an item, or use the arrow keys and Enter. angru starts it and closes.
- **Or leave:** click anywhere else, press Esc, or click the taskbar icon again.
- **Keep it open:** the 📌 button keeps the window open while you click elsewhere or start several items. It stays open until you close it with Esc or the taskbar icon.

## Features

- Taskbar icon made from the first four shortcuts of the group; angru refreshes it when they change
- Add items by dragging programs, shortcuts, files, folders or links onto the window, or pick from installed programs
- Tabs you can drag into order, each with its own view (grid or list), icon size and sorting: most recent, grouped, A–Z or your own order
- Search in every language, with marks optional: `cafe` finds *Café*, `cop` finds *Çöp Kutusu*, `елка` finds *Ёлка*, and hiragana finds katakana
- Search is on in the Desktop and Start Menu tabs; in your own tabs turn it on with 🔍 or Ctrl+F
- Deleting the original desktop shortcut does not break the one in angru, as long as the program is still installed
- Corner buttons for This PC, Documents, Network, Recycle Bin, Downloads and Control Panel
- Light and dark theme, sharp on high-resolution screens
- 19 languages, chosen from your Windows language

## Install

- **Installer:** run `angru-setup.exe`. It installs for your user only and adds angru to the Start menu. Right-click it there and choose **Pin to taskbar**.
- **Portable:** put `angru.exe` in a folder of its own and run it. To pin it, open Settings (⚙), choose **Create .lnk**, then right-click the new shortcut in the folder that opens and choose **Pin to taskbar**.
- Your shortcuts and settings are in the `data` folder next to `angru.exe`. To move a portable copy, move the whole folder.

## Update and uninstall

While its window is open, angru checks GitHub for a new version at most once a day. A button appears in the window when there is one; angru installs it only after you agree. Shortcuts and settings are kept.

To uninstall, use **Settings > Apps** in Windows. It asks whether to delete your shortcuts and settings too. For the portable version, delete the folder. Unpin angru from the taskbar as well.

## Privacy

angru has no account, no ads and no tracking. The only thing it does online is the update check: it asks GitHub for the latest version number, and downloads the new version if you agree. As with any web request, GitHub sees your IP address, plus the angru version.

To turn the check off, clear **Check for updates once a day (GitHub)** in Settings.

## Questions

**How do I group shortcuts on the Windows 11 taskbar?**

Install angru, drag your programs onto its window and pin its icon to the taskbar. One click then shows the whole group. For more taskbar icons, create more groups in Settings.

**Why is there no close button?**

You do not need one. angru closes when you pick an item, click outside the window, press Esc or click its taskbar icon again. Only a window you pinned with 📌 stays open after you pick something or click elsewhere.

**Does angru run in the background?**

No. The program ends when its window closes, so it then uses no memory and no processor time. It has no tray icon, service or startup entry. The update check also stops when the window closes; only replacing the file, during an update you agreed to, is finished first.

**Is it a Start menu replacement?**

No. angru leaves the Start menu as it is. It gives you a second, smaller way to reach programs, from the taskbar.

**Does it change the Windows taskbar?**

No. It uses ordinary shortcuts that you pin yourself and does not modify Windows Explorer.

**Can I open desktop shortcuts without minimizing windows?**

Yes, with the Desktop tab. It shows shortcuts only; Settings has an option to show all desktop files.

**Can I use it without installing?**

Yes. The portable `angru.exe` runs from any folder you can write to.

**Is it free?**

Yes. It is open source under the MIT license.

## Keyboard

- **Type:** Search, when the search box is shown
- **Ctrl+F:** Show or hide the search box
- **Arrow keys, Enter:** Move and start
- **Tab:** Next tab
- **Esc:** Clear the search, or close the window

## Build from source

You need Rust with the MSVC toolchain and the Windows SDK. The program uses Rust with Win32, Direct2D and DirectWrite.

```powershell
cargo test
cargo build --release
.\target\release\angru.exe
```

Options: `--group <id>` opens a group, `--data-dir <path>` uses another data folder, `--bench` measures the time to the first frame. See [ARCHITECTURE.md](docs/ARCHITECTURE.md) for the design.

## License

[MIT](LICENSE) © 2026 aliyamakali

The pictures show sample shortcuts. Program names and logos belong to their owners, who have no connection with angru.

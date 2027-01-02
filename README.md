# angru

**Taskbar shortcut groups for Windows 11** · [Türkçe](README.tr.md) · [aliyamakali.github.io/angru](https://aliyamakali.github.io/angru/)

angru adds a small window with your shortcuts in groups to the Windows 11 taskbar. Click its icon, pick a program, folder or website, and the window closes.

It opens on demand, like a flyout of the taskbar itself. **Nothing runs in the background**, and because the window closes on its own there is no X button.

**[Download the installer](https://github.com/aliyamakali/angru/releases/latest/download/angru-setup.exe)** · **[Download the portable exe](https://github.com/aliyamakali/angru/releases/latest/download/angru.exe)**

For 64-bit Windows 11; Windows 10 as a trial. No administrator rights needed. The program is a single file of about 1 MB. The files are not code-signed yet, so Windows SmartScreen may warn you on the first start. SHA-256 values are in the [release notes](https://github.com/aliyamakali/angru/releases/latest) if you want to check your download.

<img src="docs/img/en-taskbar-light.webp" width="820" alt="Windows 11 taskbar in the light theme with pinned programs. The small angru window is open above its icon and shows Word, Excel, PowerPoint, Outlook, Chrome and Calculator.">

*The angru window is drawn by the program itself. The taskbar and background around it are an illustration.*

<img src="docs/img/en-demo.gif" width="420" alt="Clicking the taskbar icon opens a small angru window with Word, Excel, PowerPoint, Outlook, Chrome and Calculator. The Desktop tab opens taller, the Start Menu tab lists programs from A to Z, typing exc finds Excel, and the window closes.">

## What it is good for

- **Programs in groups, one click away.** Make tabs such as Work or Media and put your programs, folders, files and websites in them. You can also pin several groups to the taskbar, each with its own icon.
- **A quick way to find a program.** The Windows Start menu does many things. angru has a Start Menu tab that only lists your programs, from A to Z, with a search box ready to type in. It does not replace or change the Start menu.
- **Fast access to the desktop.** The Desktop tab shows your desktop shortcuts without minimizing the windows in front of them.

## Install

- **Installer:** run `angru-setup.exe`. It installs for your user only and adds angru to the Start menu. Then pin it as shown below.
- **Portable:** put `angru.exe` in a folder of its own and run it. To pin it, open Settings (⚙), choose **Create .lnk**, then right-click the new shortcut in the folder that opens and choose **Pin to taskbar**.
- Your shortcuts and settings are in the `data` folder next to `angru.exe`. To move a portable copy, move the whole folder.

### Pin angru to the taskbar

1. Open Start and type **angru**.
2. Right-click **angru** and choose **Pin to taskbar**. If you do not see it, look in the submenu of that menu.
3. The angru icon is now on the taskbar. Click it to open your shortcuts.

<img src="docs/img/en-pin.webp" width="820" alt="Three steps: type angru in Start, right-click angru and choose Pin to taskbar, and the icon is on the taskbar">

Windows leaves this step to you: a program cannot pin itself.

## A very small window

The window is **very small**: 212 × 205 at 100% scaling, which is about **2% of a 1920 × 1080 screen**. That fits six shortcuts at the normal icon size.

The Desktop and Start Menu tabs hold more, so the window grows there, to 481 and 564 high, and shrinks again when you go back. You can resize each of the three, and angru remembers the sizes.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en-views-dark.webp"><img src="docs/img/en-views-light.webp" width="720" alt="Three angru windows side by side: the small one with six shortcuts, the taller Desktop tab with icons, and the Start Menu tab as a tall list from A to Z"></picture>

<img src="docs/img/en-scale.webp" width="720" alt="The small angru window above the taskbar of a 1920 × 1080 screen">

*Size illustration at 100% scaling.*

## Use only what you want

A window can have three sections: your own groups, the Desktop tab and the Start Menu tab. Use one, two or all three: **only your groups**, **only the desktop**, **only the Start Menu tab**, or any mix. You choose in Settings (⚙), separately for each group on the taskbar.

You can also hide your own tabs one by one. **Click a tab with the mouse wheel**, as in a browser, or right-click it and choose **Hide This Tab**. angru asks first. To bring a tab back, turn it on again in Settings.

**Rename, hide and delete** are together in the right-click menu of each of your tabs. In Settings you can also rename or delete the selected tab; nothing changes until you press Save. A double click on the open tab or F2 renames it. A small window with common emoji helps you mark tabs and shortcuts. It opens by itself wherever an emoji is asked for. The last of your own tabs can be hidden but not deleted.

**Hiding deletes nothing.** Tabs, shortcuts, order and settings come back as they were. At least one tab always stays visible. With a single tab, the tab row disappears and the window gets a little smaller.

<img src="docs/img/en-settings.webp" width="820" alt="angru Settings. On the right, under “Sections shown in this group”, there are switches for my groups with the tabs Work and Media, the Desktop tab and the Start Menu tab.">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/en-sections-dark.webp"><img src="docs/img/en-sections-light.webp" width="720" alt="Three angru windows without a tab row: one with six shortcuts, one with desktop shortcuts, and one with the program list from A to Z"></picture>

*Each window shows a single section.*

## How it works

- **Open:** click the angru icon on the taskbar.
- **Pick:** click an item, or use the arrow keys and Enter. angru starts it and closes.
- **Or leave:** click anywhere else, press Esc, or click the taskbar icon again.
- **Keep it open:** the 📌 button keeps the window open while you click elsewhere or start several items. It stays open until you close it with Esc or the taskbar icon.

## Features

- Taskbar icon made from the first four shortcuts of the group; angru refreshes it when they change
- Add items by dragging programs, shortcuts, files, folders or links onto the window, or pick from installed programs
- Tabs you can drag into order, each with its own view (grid or list), icon size and sorting: most recent, grouped, A–Z or your own order
- Save any item as an ordinary Windows shortcut: right-click it and choose **Create Desktop Shortcut** or **Save Shortcut to Folder**. The new shortcut works without angru, and an existing file is never replaced
- Search in every language, with marks optional: `cafe` finds *Café*, `cop` finds *Çöp Kutusu*, `елка` finds *Ёлка*, and hiragana finds katakana
- Search is on in the Desktop and Start Menu tabs; in your own tabs turn it on with 🔍 or Ctrl+F
- Deleting the original desktop shortcut does not break the one in angru, as long as the program is still installed
- Corner buttons for This PC, Documents, Network, Recycle Bin, Downloads and Control Panel
- Light and dark theme, sharp on high-resolution screens
- 19 languages, chosen from your Windows language

<img src="docs/img/en-taskbar-dark.webp" width="820" alt="The same taskbar and angru window in the dark theme">

*The dark theme. angru follows your Windows setting, or you choose the theme in Settings.*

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

**Can I use only one part, such as the desktop or the Start Menu tab?**

Yes. In Settings you turn your groups, the Desktop tab and the Start Menu tab on and off separately. Your shortcuts are kept while a section is hidden.

**Does it work on Windows 10?**

Yes, as a trial, on 64-bit Windows 10 version 21H2 or 22H2. angru was tested on Windows Server 2022, which is close to it, but not yet on Windows 10 itself. The window there has a plain background and square corners. Please report problems on GitHub.

**Can I use it without installing?**

Yes. The portable `angru.exe` runs from any folder you can write to.

**Is it free?**

Yes. It is open source under the MIT license.

## Keyboard and mouse

- **Middle click on a tab:** Hide or delete the tab, after a short question
- **Double click on the open tab, F2:** Rename the tab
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

# Changes

## Not released yet

- Instagram: a post that asks for a sign-in can use your browser's. This is off until you turn on
  **Use my browser's sign-in for Instagram videos** in Settings, General; without it, the app now
  says that the post needs a sign-in. (Thanks to Jaskaran Singh.)
- Browser add-on: on Instagram and Facebook, the menu on a video lists that video once, not every
  piece of every video on the page. (Thanks to Jaskaran Singh.)
- macOS: a download from the browser opens its window in front and ready to use, also when Pelican
  Down was closed to the menu bar, minimized, or not running. Before, the window could disappear
  or stay inactive until you started the same download a second time.
- macOS: the video helper no longer brings up "Python.framework is damaged" again and again in a
  copy downloaded with a browser. (Thanks to Jaskaran Singh.)
- Video helper: on every system, yt-dlp's list of checksums must carry yt-dlp's own signature
  (checked against its signing key, built in), and the list, signature and program all come from
  the same release, for the first install and the daily update alike. A yt-dlp older than the one
  installed (or than 2026.12.06) is refused, so an old signed release cannot pass for the latest.
  On macOS, Deno and ffmpeg must also carry their makers' Apple Developer ID signatures, and
  ffmpeg's download must stay on its builder's server; on Windows and Linux they are checked
  against their published checksums, as before. A part that fails a check is not installed or
  updated; parts already in place, such as an installed yt-dlp, keep working.
- Video helper: a program in a downloaded package must be a plain file inside it; a link to a
  file elsewhere is refused before anything is changed.
- Video helper: its files and the addresses they lead to are fetched over https only. Your own
  downloads are unchanged.
- macOS: installing ffmpeg no longer fails about half the time (its download address is now read
  in a way the builder's server always answers). Intel Macs get the builder's current release
  builds instead of an old snapshot.

## 1.4.3

- Title bar: slimmer (34 instead of 42), with slim buttons, switches and icons and an even 8-point gap between them, the logo, Browser add-on, the divider and the page title. The same controls elsewhere keep their size.
- Smaller text by default: Normal is 13 (was 14). The choices in Settings are Small 12, Normal 13,
  Large 14 and Extra large 16; your earlier choice moves to the same choice on this scale.
- Text is one family and one scale everywhere: every title, name, label, tag and figure follows
  the text size chosen in Settings (the design reference's steps from the body size), instead of
  40 fixed sizes that stayed put.
- Settings, General, **Reset**: puts every setting back to how it came, after asking. Categories
  and their folders, sign-ins and the address history stay.
- The app icon is the standard size on every system. macOS: Apple's icon grid (the tile 824 of
  1024, centred, with a soft shadow), so it no longer looks bigger than other apps in the Dock.
  Windows and Linux: a slight border on the large icons. The browser add-on: Chrome's 16 px
  border on its 128 px icon.

## 1.4.2

### Look
- New type and colours after the Craft Anything design reference: **Figtree** for text (Regular,
  Medium, Semibold) and **JetBrains Mono** for sizes, dates and addresses, carried inside the app
  so Windows, macOS and Linux look the same.
- Studio Light (warm near-white) and Studio (graphite) themes; one blue, lighter as text on dark.
- Text sizes Small 13, Normal 14 (new default), Large 15, Extra large 17; your earlier choice moves
  to the matching new size. Corners: 6 for controls, 8 for cards, dialogs and menus.

## 1.4.1

- Settings, General, Updates: **Website**, **Shortcuts** and **About** are on their own row below
  the version, apart from **Check for updates**.

## 1.4.0

### Updates
- When a new version is out, a window pops up by itself and asks: **Install and restart**,
  **Later** (asks again the next time Pelican Down starts) or **Skip this version** (a later
  version is offered again). On Windows (setup), macOS (app in a folder) and Linux (AppImage) it
  installs and restarts; copies updated by hand get **Open download page**.
- The **Update to …** button in the title bar and **Check for updates** in Settings work as before.

## 1.3.0

### Closing the window
- The close button closes the window and Pelican Down keeps running, with its downloads.
- macOS: a pelican icon in the menu bar (Open, Add download, Stop all, Exit); the Dock icon
  also brings the window back. Linux: a panel icon where the desktop has one.
- The setting is now **Keep running in the menu bar (tray) after the window closes**.

### Videos
- Download options are ready before you click: Pelican Down starts reading a video's versions
  as soon as the add-on finds the video, or after it has played 1, 3 or 5 seconds. Settings,
  General: **Prepare video download options before I click** and **Start preparing**.
- Works on sites that change videos without loading a new page (YouTube).
- The add-on's pop-up says what its pause switch does and how to make media show up.

### Keyboard shortcuts
- Cmd on a Mac, Ctrl elsewhere: Q quit (from any window), W close the window, N add a download,
  Shift+N add a batch, comma Settings, R start, period stop, Shift+period stop all, M minimize,
  Cmd+Backspace delete (Mac), Esc select none or close a window. F1 or Settings, **Shortcuts**
  lists them.

### Website
- New look after the ArtCraft apps pages: warm paper or near-black, a heavy headline with one
  italic serif word, numbered section labels, a lineup of the Pelican Suite.
- Things rise into view as you scroll, a slow strip shows what it handles, and the parts
  animation starts when you reach it. All of it stands still when your system asks for less
  motion.

### Other
- Screenshots for the README and the website can be taken in the dark theme: add `--dark` to
  `--screenshot <file> --screen <name>`.

## 1.2.0

### Window
- The top bar is now the window's title bar. Drag it to move the window; double-click it to
  maximise or restore it.
- Windows and Linux: the bar has its own minimise, maximise and close buttons, and the window
  resizes from its edges. macOS: the system's traffic lights stay at the top left of the bar.
- When the window is narrow, the bar hides the speed limit first, then Simple/Advanced.
- The window opens a little larger (1280 × 720).

### Title bar
- **Help** is gone. Its guides, **Cancel shutdown** and **Tell a friend** are no longer in a menu.
- A **Browser add-on** button takes Help's place.
- The theme switch is three icons: a half circle (follow the system), a sun (light) and a moon
  (dark). Settings > General > Look uses the same switch.
- Add download, Add batch, Get site files and Schedule stay at the top of the side list.
- **Menu** is gone from the title bar. Its entries moved:
  - **Add from clipboard** is in the side list, below Add batch.
  - **Import list** and **Export list** are in the side list, below Schedule.
  - **Find...** and **Find next** are under **More** above the list (Ctrl+F, or Cmd+F on macOS, and
    F3 still work).
  - **View** is now the View card in Settings > General: theme, text size, buttons, sorting,
    columns, wide side list, details panel and drop target.
  - **Exit** is the **Quit** button in Settings > General, under the system's card.
- Settings no longer says "Changes apply at once." at the bottom.

### Settings
- Settings > General has a new **Updates** card with the version, **Check for updates**, **About**
  and the switch that looks for new versions.
- **Cancel shutdown** is now in Settings > General, under the system's card.

### Download progress window
- The window fits what it shows: **Hide details** closes the empty space below the buttons, and
  **Show details** or another tab makes it taller again. Its width stays as you set it.

### Website
- About and Settings > General > Updates link to the website,
  https://siftullah.github.io/pelican-down/, which is also the homepage in the packages.

### All systems
- macOS and Linux: the window comes to the front when a link arrives from the browser or the
  clipboard, as it already did on Windows.
- The close-to-tray setting names the tray on Windows, the Dock on macOS and the taskbar on Linux.

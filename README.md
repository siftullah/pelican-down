<p align="center">
  <img src="browser-addon/icon256.png" width="128" height="128" alt="Pelican Down icon: an engraved pelican on a blue tile">
</p>

<h1 align="center">Pelican Down</h1>

<p align="center">
  <b>A fast, native download manager for Windows, macOS and Linux, built in pure Rust.</b><br>
  It splits each file into parallel parts, resumes broken downloads, takes downloads straight from<br>
  your browser and saves the videos you have permission to keep. Part of the Pelican Suite.
</p>

<p align="center">
  <img alt="100% Rust" src="https://img.shields.io/badge/100%25-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="Windows · macOS · Linux" src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-native-2d81ff?style=flat-square">
  <a href="https://github.com/siftullah/pelican-down/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/siftullah/pelican-down?style=flat-square&label=release&color=3a3a3a"></a>
  <a href="https://github.com/siftullah/pelican-down/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/siftullah/pelican-down/ci.yml?branch=main&style=flat-square&label=CI"></a>
</p>

<p align="center">
  <a href="https://siftullah.github.io/pelican-down/"><img alt="Visit the website" src="https://img.shields.io/badge/Visit%20the%20website-1f6feb?style=for-the-badge&logo=githubpages&logoColor=white" height="40"></a>
</p>

<p align="center">
  <a href="#downloads"><b>Download Pelican Down</b></a> ·
  <a href="https://siftullah.github.io/pelican-down/">Website</a> ·
  <a href="#the-pelican-suite">The Pelican Suite</a>
</p>

<br>

<p align="center">
  <img src="docs/images/app.png" alt="Pelican Down's main window: a list of finished downloads with their sizes and dates, categories on the left, and the Simple/Advanced switch and the theme icons in the title bar" width="100%">
  <br>
  <sub>The main window in the Advanced view: every download with its size, status and speed, categories on the left, and an address box to paste into.</sub>
</p>

<p align="center">
  <a href="#how-it-works">How it works</a> ·
  <a href="#features">Features</a> ·
  <a href="#the-browser-add-on">Browser add-on</a> ·
  <a href="#videos">Videos</a> ·
  <a href="#on-each-system">On each system</a> ·
  <a href="#downloads">Downloads</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#status">Status</a>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>⚡ Parallel parts</h3>
      Each file is split into parts that download at once, up to eight connections by default, so big files arrive sooner.
    </td>
    <td width="25%" valign="top">
      <h3>🔁 Resume anything</h3>
      A dropped connection, a closed lid or a restart: downloads carry on from where they stopped.
    </td>
    <td width="25%" valign="top">
      <h3>🌐 From your browser</h3>
      The add-on for Chrome, Edge, Brave and other Chromium browsers hands downloads over with their cookies and page.
    </td>
    <td width="25%" valign="top">
      <h3>🎬 Videos</h3>
      A small bar over a video lists every quality. The video helper installs and updates itself, checked against its makers' checksums.
    </td>
  </tr>
</table>

<br>

## How it works

1. **Add:** paste an address, drop a link on the window, add a batch, or let the browser add-on
   hand a download over. Pelican Down asks where to save it (or uses the category's folder).
2. **Split:** it asks the server how big the file is and whether it can send parts, then opens
   several connections, each fetching its own part.
3. **Join:** as parts finish, idle connections take over the rest of slower parts, and the file is
   put together where you chose.
4. **Done:** a sound, a notice, and the file is ready to open or show in its folder. Queues and
   schedules start the next ones; you can also shut the computer down when everything is done.

## Features

- **Parallel parts and resume** over HTTP, HTTPS and FTP, with a speed limit and a daily data limit.
- **Queues and schedules:** group downloads, start and stop them at set times and days.
- **Categories** (Compressed, Documents, Music, Programs, Video and your own), each with its own folder.
- **Get site files:** fetch the files a web page links to.
- **Proxies:** none, the system's, a configuration script or your own server; sign-ins per site;
  dial-up and VPN connections before downloading.
- **One title bar:** the window's title bar is Pelican Down's own bar, with **Browser add-on**,
  the speed limit, **Simple / Advanced**, the theme and **Settings**. Drag it to move the window;
  double-click it to maximise. The side list starts with Add download, Add batch, Add from
  clipboard, Get site files, Schedule, Import list and Export list. **Find** and **Find next** are
  under **More** above the list; the view choices (text size, buttons, sorting, columns, panels)
  are in Settings > General > View.
- **Simple and Advanced views**, a theme switch with three icons (half circle: follow the system,
  sun: light, moon: dark) and four text sizes (Small 12, Normal 13 by default, Large 14, Extra large 16).
- **Sounds** when a download finishes or fails, **start at login**, **shut down when done**.
- **Updates itself:** it looks for a new version at the start and twice a day (Settings > General).
  When there is one, a window pops up by itself: **Install and restart**, **Later** (asks again
  next time Pelican Down starts) or **Skip this version**. Installing (or the **Update to …**
  button in the title bar) downloads it, checks it against the SHA-256 GitHub publishes, installs
  it and restarts. Copies from a `.deb`, `.rpm`, `.tar.gz`, the portable zip or the disk image
  itself open the download page instead. **Settings > General > Updates > Check for updates** asks
  at once; **Website**, **Shortcuts** and **About** are on the row below it.
- **Saved passwords are encrypted:** with Windows' own protection, with a key in the macOS
  Keychain, or with a private key file on Linux. Without protection a password is not saved.

## Keyboard shortcuts

Cmd on a Mac, Ctrl on Windows and Linux. **F1** (or Settings > Shortcuts) lists them in the app.

| Keys | Does |
|---|---|
| Cmd/Ctrl+N, Cmd/Ctrl+Shift+N | Add a download, add a batch |
| Cmd/Ctrl+V | Add the addresses you copied |
| Cmd/Ctrl+R, Cmd/Ctrl+. , Cmd/Ctrl+Shift+. | Start the selected, stop the selected, stop all |
| Delete (Cmd+Backspace on a Mac) | Delete the selected downloads |
| Cmd/Ctrl+A, Esc | Select all, select none |
| Cmd/Ctrl+F, F3 | Find, find next |
| Cmd/Ctrl+, | Settings |
| Esc or Cmd/Ctrl+W | Close the window or dialog you're in (the app keeps running) |
| Cmd/Ctrl+M | Minimize |
| Cmd/Ctrl+Q | Quit Pelican Down, from any window |

## The browser add-on

The add-on takes the downloads you choose from Chrome, Edge, Brave, Vivaldi and other Chromium
browsers, with their cookies and the page they came from, and adds a **Download with Pelican Down**
entry to the right-click menu.

1. In Pelican Down, open **Settings > General > Browser add-on > Set up**.
2. Press **Chrome** or **Edge** to open the browser's extensions page, and turn on **Developer mode**.
3. Press **Load unpacked** and paste the folder Pelican Down copied for you.

Pelican Down registers its browser link for Chrome, Edge, Chromium, Brave and Vivaldi on every
system. Hold **Alt** while clicking a link to let the browser keep it, or **Ctrl** to send it to
Pelican Down anyway (both can be changed in Settings).

## Videos

Over a video on a web page, a small bar offers **Download this video** with every quality it
finds. Plain video files and lists are joined by Pelican Down itself; sites such as YouTube need
the **video helper** (yt-dlp, with ffmpeg and Deno). Pelican Down installs it by itself in the
background and checks once a day for a newer yt-dlp. To turn that off, open the **Browser add-on**
window and, under **Video helper**, turn off **Install and update automatically**; **Install now**
installs it then.

The list is ready before you click: Pelican Down starts reading a video's versions as soon as
the add-on finds the video (or after 1, 3 or 5 seconds of playing; Settings, General,
**Start preparing**), and remembers them for half an hour.

Each part of the helper comes from its makers, over https only, and is kept only when it matches
the checksum published beside it. Pelican Down also checks who published it:

- **yt-dlp**, on every system: its list of checksums must carry yt-dlp's signature, checked
  against yt-dlp's signing key inside Pelican Down (fingerprint
  `AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581`). The list, its signature and the program
  come from the same release; the daily update is checked the same way. The new copy must also
  tell its version, and one older than the copy installed (or than 2026.12.06) is refused, so an
  old signed release cannot pass for the latest.
- **Deno and ffmpeg on macOS**: their Apple Developer ID signatures, by Deno Land Inc.
  (`2H4KBF436B`) and Martin Riedl (`KU3N25YGLU`), who builds ffmpeg for Macs; ffmpeg's download
  must stay on his server.
- **Deno and ffmpeg on Windows and Linux**: the checksum only.

A part that fails a check is not installed or updated, and Pelican Down stops there until it
tries again; the parts already in place, such as a yt-dlp installed before, stay and keep working.

| | yt-dlp | ffmpeg | Deno |
|---|---|---|---|
| Windows | yt-dlp.exe | yt-dlp's FFmpeg builds | Deno (x64) |
| macOS | yt-dlp_macos | martin-riedl.de builds (Apple silicon, or Intel release builds) | Deno (Apple silicon or Intel) |
| Linux | yt-dlp_linux (x86_64 or arm64) | yt-dlp's FFmpeg builds | Deno (x86_64 or arm64) |

> [!NOTE]
> Save only the videos that you have permission to save.

## On each system

| Feature | Windows | macOS | Linux |
|---|---|---|---|
| Title bar | Pelican Down's bar with its own minimise, maximise and close buttons; resize from the edges | Pelican Down's bar under the system's traffic lights | Same as Windows |
| Close button | Closes the window; keeps running with a tray icon (optional) | Closes the window; keeps running with a menu bar icon, the Dock icon brings it back (optional) | Closes the window; keeps running with a panel icon where the desktop has one, else minimized (optional) |
| A link arrives from the browser or clipboard | The window comes to the front | The window comes out of the Dock to the front | The window comes out of the taskbar to the front |
| Start at login | Registry Run entry | Login item (LaunchAgent) | `~/.config/autostart` |
| System proxy | Windows settings, including scripts | Network settings (no configuration scripts) | `http_proxy`, `https_proxy`, `all_proxy`, `no_proxy` |
| Dial-up / VPN | Windows connections | Network settings VPNs (`scutil`) | NetworkManager VPNs (`nmcli`) |
| Sounds | `.wav` | `.wav`, `.aiff`, `.mp3`, `.m4a` | `.wav`, `.ogg`, `.oga` (PulseAudio/PipeWire) |
| Saved passwords | Windows data protection | Key in the Keychain | Private key file |

Settings and download lists live in `%APPDATA%\PelicanDown` (Windows),
`~/Library/Application Support/Pelican Down` (macOS) or `~/.local/share/pelican-down` (Linux).
A `portable.txt` file beside the program keeps everything in a `PelicanDownData` folder next to it
instead.

## Downloads

Get the latest release from the [Releases page](https://github.com/siftullah/pelican-down/releases/latest)
or the [website](https://siftullah.github.io/pelican-down/), which picks the right file for your computer.

### Windows

| File | For |
|---|---|
| `pelican-down-setup-<version>-x64.exe` | Most people: installs for you only, no administrator needed. |
| `pelican-down-<version>-windows-x64.msi` | Managed installs. |
| `pelican-down-<version>-windows-x64-portable.zip` | Running from any folder; settings stay beside it. |

If SmartScreen warns about an unknown publisher, press **More info**, then **Run anyway**.

### macOS

`pelican-down-<version>-macos-universal.dmg` runs on macOS 11 or later, on Apple silicon and Intel.
Open it and drag **Pelican Down** to **Applications**.

The app isn't notarized by Apple yet. The first time, right-click (or Control-click) Pelican Down
in Applications and choose **Open**, then **Open** again. If macOS still refuses, open
**System Settings > Privacy & Security** and press **Open Anyway**.

### Linux

| File | For |
|---|---|
| `pelican-down-<version>-linux-x86_64.AppImage` | Any recent distribution: `chmod +x` it, then run it. |
| `pelican-down-<version>-linux-x86_64.deb` | Debian, Ubuntu, Mint. |
| `pelican-down-<version>-linux-x86_64.rpm` | Fedora, openSUSE, RHEL. |
| `pelican-down-<version>-linux-x86_64.tar.gz` | A plain `usr/` tree. |

The `.deb` and `.rpm` add Pelican Down to your app menu. ARM builds can be made from source.

## Build from source

You need [Rust](https://rustup.rs) (stable). On Debian or Ubuntu, also:

```sh
sudo apt-get install libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

Then:

```sh
git clone https://github.com/siftullah/pelican-down && cd pelican-down
cargo run --release        # the app
cargo test                 # the tests
```

`PELICAN_DOWN_HOME=<folder>` gives a run its own settings folder, which keeps tests and
experiments away from your real downloads.

### Packages

| System | Command | Needs |
|---|---|---|
| Windows | `packaging/windows/package.ps1 -Arch x64` | WiX |
| macOS | `bash packaging/macos/package.sh --arch universal` | Xcode command line tools |
| Linux | `bash packaging/linux/package.sh` | nfpm (deb, rpm); appimagetool is fetched |

Packages are written to `dist/`. From a Mac you can also cross-build the Windows program
(`mingw-w64`) and the Linux programs (`zig` with `cargo-zigbuild`); `PELICAN_DOWN_ARCH` and
`PELICAN_DOWN_BIN` let the Linux packager wrap such a program. The app icons are made from
`packaging/icon/pelican-suite/pelican-down.png` by `python packaging/icon/make-icons.py`.

### Releases

Raise `version` in `Cargo.toml`, push, then push a matching tag
(`git tag v1.2.0 && git push origin v1.2.0`). The Release workflow builds every package on
Windows, macOS and Linux and publishes them on the Releases page.

### Website

The website lives in [`website/`](website/) (plain HTML, CSS and a little JavaScript; nothing to
build). It follows the ArtCraft apps pages' look, with scroll animations that stop when the
system asks for less motion. The Website workflow publishes it to [GitHub Pages](https://siftullah.github.io/pelican-down/)
whenever it changes on `main`.

<p align="center">
  <img src="docs/images/website.png" alt="The Pelican Down website: a large headline, Every download. Many parts., a Download for macOS button and the pelican icon" width="100%">
</p>

## Status

> [!IMPORTANT]
> - **Works today:** parallel downloads with resume, queues and schedules, categories, proxies,
>   the browser add-on, the video bar and helper, on Windows, macOS and Linux.
> - **Partly there:** proxy configuration scripts work on Windows only; the tray icon is Windows
>   only (macOS and Linux keep the app in the Dock or taskbar).
> - **Not yet:** signed and notarized macOS builds, signed Windows builds, ARM Linux packages in
>   releases, the add-on in the Chrome Web Store.

Please [open an issue](https://github.com/siftullah/pelican-down/issues) when something doesn't work.

---

## The Pelican Suite

Four apps with one look: engraved ivory-and-black pelicans on saturated tiles.

| | App | What it's for | Status |
|:-:|---|---|---|
| <img src="website/assets/pelican-launcher.png" alt="" width="40" height="40"> | **Pelican Launcher** | Installs and updates every Pelican app | Planned |
| <img src="website/assets/pelican-down.png" alt="" width="40" height="40"> | **Pelican Down** | Download manager | [Available](https://github.com/siftullah/pelican-down/releases/latest) |
| <img src="website/assets/pelican-stats.png" alt="" width="40" height="40"> | **Pelican Stats** | Statistical analysis | Planned |
| <img src="website/assets/pelican-field.png" alt="" width="40" height="40"> | **Pelican Field** | Forms and field data collection | Planned |

## Credits

The video helper's programs come from their own projects:
[yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org) (builds by
[yt-dlp](https://github.com/yt-dlp/FFmpeg-Builds) and [martin-riedl.de](https://ffmpeg.martin-riedl.de))
and [Deno](https://deno.com); Pelican Down downloads them, it doesn't bundle them. The app is
built with [egui](https://github.com/emilk/egui) and [reqwest](https://github.com/seanmonstar/reqwest). It
carries the [Figtree](https://github.com/erikdkennedy/figtree) and
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) fonts, both under the SIL Open Font
License ([`assets/fonts/`](assets/fonts/)).

The website in [`website/`](website/) carries the Archivo, Inter and Geist Mono fonts (SIL Open
Font License) in `website/assets/fonts/`.
Smooth scrolling uses [Lenis](https://github.com/darkroomengineering/lenis) 1.3.30 (MIT licence) in `website/vendor/`.

Pelican Down was originally written by Myo Minn Oo.

<p align="center">
  <img src="browser-addon/icon48.png" alt="" width="28"><br>
  <sub>Pelican Down, part of the Pelican Suite.</sub>
</p>

# Mechanics sheet

Read from the original (Deep mode). Our code is our own, written from these facts.

## Browser add-on (add-on 6.43.18, Chrome package, Manifest V3)

| What the original does | Source | Ours |
|---|---|---|
| Link to the program: WebSocket on 127.0.0.1:1001 (then 0.1.0.1:1001), then the native messaging host `com.tonec.idm`; 1.5 s per try, each failed round waits 5 s longer, gives up after 120 rounds | background.js, link function | HTTP on 127.0.0.1:41777; native messaging helper `io.github.siftullah.pelican_down.link` when the program is closed |
| Keep-alive every 15 s on older protocol versions (below 97) | background.js | asked when needed instead, nothing to keep alive |
| Helper is registered under Chrome and Edge `NativeMessagingHosts`, limited to its own add-on ids | IDMan.exe strings 0x70b48c, 0x70c22c; IDMMsgHost.json | same keys on Windows; on macOS and Linux a host file in each Chromium browser's own `NativeMessagingHosts` folder (Chrome, Edge, Chromium, Brave, Vivaldi); per person, limited to our add-on folder's id |
| Helper talks to the running program over a named pipe and can ask it to start its monitor | IDMMsgHost.exe strings | helper starts the program hidden and waits up to 12 s |
| Every download is paused at creation, then cancelled or resumed once the file name is known and the program has answered | background.js, downloads.onCreated / onDeterminingFilename | same; a pause is always lifted within 20 s |
| Whether to take it: file types list, then excluded sites, then excluded addresses; the "force" and "prevent" keys win | background.js; list check IDMan.exe 0x551d30 | same order |
| Forms (POST): the body is sent along so the program can repeat it | background.js | not repeated; the browser keeps such files |
| Cookies, referrer, user agent go along with each link | background.js | same |
| Video bar: drawn by the desktop program over the browser; the page script only reports rectangles, kept fresh with resize and intersection watchers (200 ms) | content.js | drawn in the page itself, above the picture's top right corner (32 px tall, in the main window's own colours, light or dark as set there), inside it when there is no room; no inline style, because ad blockers hide such boxes (`head ~ div[style*="z-index"]`) |
| Elements considered: video, audio, object, embed; the biggest visible one wins | content.js | video and audio with controls, also in frames and open components; at least 200 x 110 (estimated) |
| Sites without the bar: `*.gstatic.com media.tenor.co media*.giphy.com` | default setting | same |
| Page script is put into every open page on each connect | background.js | once per start of the add-on |
| Warns about other download add-ons it knows | background.js | warns about the original's own two ids, can switch it off |
| Special handling for a few named video sites (reads their players' data, deciphers and joins the split streams) | content.js, document.js, IDMan.exe 0x426db0, 0x595e80 | not rebuilt for named sites; plain video lists are joined by the program; lists with separate sound, parts of one file, or DASH go to the helper. A helper (yt-dlp, ffmpeg, Deno), installed by itself from its makers and checked against published checksums, lists and fetches the versions |
| Right-click: link, whole page's links, selected links, an entry on the browser's downloads page | background.js | one entry that does the first three (the person's wish) |

## Program defaults

| Value | Source |
|---|---|
| Types taken automatically: 3GP 7Z AAC ... Z ZIP | 0x712508, used by 0x5c9b30 |
| Categories: Compressed, Documents, Music, Programs, Video and their types | 0x4ca4d0 |
| 8 connections | setting MaxConnectionsNumber |
| 30 s between redials | setting mRedialTime |
| 30 s time-out, 20 tries | estimated; looked for in the strings, not found as a named value |
| System proxy, read when a download starts: Windows settings (servers, direct sites, script); macOS network settings (servers, exceptions); Linux `http_proxy`, `https_proxy`, `all_proxy`, `no_proxy` | system settings |
| Video helper builds per system: yt-dlp from its makers; Deno from its makers; ffmpeg from yt-dlp's builds (Windows, Linux) or martin-riedl.de (macOS); each checked against the checksum published beside it, over https only; yt-dlp's list of checksums against yt-dlp's signing key (and no older yt-dlp than the one installed), and on macOS Deno and ffmpeg against their makers' Apple signatures | ours |
| Setup for one person: Start menu, desktop, list of apps | ours; the setup file is the program under another name |

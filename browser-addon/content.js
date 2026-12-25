// Shows a "Download this video" bar at the top right of videos.
(() => {
  // after an update the new script takes over from the one left in the page
  if (globalThis.pelicanDownPanel && globalThis.pelicanDownPanel.stop) globalThis.pelicanDownPanel.stop();
  const life = new AbortController();
  const signal = life.signal;
  globalThis.pelicanDownPanel = { stop() { life.abort(); clearInterval(tick); hide(); } };
  const ask = m => { try { return chrome.runtime.sendMessage(m).catch(() => null); } catch { return Promise.resolve(null); } };
  const MIN_W = 200;
  const sound = v => v.localName === "audio";
  const minH = v => sound(v) ? 20 : 110;
  const closed = new WeakMap(); // video -> the address it was closed for
  let host, where, at, root, ui, go, video, menu, shown, timer, tick, open = false, round = 0, theme;
  // Ad blockers hide boxes that look like pop-up ads by their inline style, so
  // look and place are kept inside, where they also outrank a page's own rules.
  const HOST = ":host { all: initial !important; position: fixed !important; z-index: 2147483647 !important; ";
  // the colours, corners and icons of the program's own windows
  const CSS = `
.ui { --bg: #faf9f7; --ink: #111113; --soft: #5c5c58; --line: #cecdcb; --hover: #e9e8e4; --sel: #dde5f0; --accent: #1659c4; --on: #fff; --link: #1659c4; color: var(--ink); font: 12px/1.35 "Segoe UI", system-ui, sans-serif; text-align: left; -webkit-font-smoothing: antialiased; position: relative; width: max-content; max-width: calc(100vw - 8px); animation: in .12s ease-out }
.ui.dark { --bg: #242422; --ink: #ececea; --soft: #a6a6a1; --line: #3d3d3a; --hover: #2d2d2a; --sel: #22304a; --accent: #6c9cf5; --on: #10131a; --link: #6c9cf5 }
.bar, .menu, .toast { box-sizing: border-box; background: var(--bg); border: 1px solid var(--line); box-shadow: 0 4px 14px #00000026 }
.bar { display: flex; align-items: center; gap: 1px; height: 32px; padding: 2px; border-radius: 10px }
button { all: unset; box-sizing: border-box; display: flex; align-items: center; cursor: pointer; border-radius: 7px; color: inherit; transition: background-color .08s }
button:hover, button[aria-expanded=true] { background: var(--hover) }
button:active { background: var(--sel) }
button:focus-visible { outline: 2px solid var(--link); outline-offset: -2px }
svg { display: block; flex: none; width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round }
.go { height: 26px; gap: 8px; padding: 0 9px 0 3px; font-weight: 600; white-space: nowrap }
.tile { display: grid; place-items: center; width: 22px; height: 22px; border-radius: 6px; background: var(--accent); color: var(--on) }
.tile svg { width: 14px; height: 14px; stroke-width: 1.8 }
.logo { display: block; flex: none; width: 22px; height: 22px; border-radius: 6px }
.small { width: 26px; height: 26px; justify-content: center; color: var(--soft) }
.small:hover { color: var(--ink) }
.mini .go span:not(.tile), .mini .help { display: none }
.mini .go { padding: 0 3px }
.menu { position: absolute; top: calc(100% + 4px); width: min(340px, calc(100vw - 16px)); border-radius: 12px; overflow: hidden; display: flex; flex-direction: column; animation: in .1s ease-out }
.menu.up { top: auto; bottom: calc(100% + 4px) }
.head { padding: 10px 12px 8px; border-bottom: 1px solid var(--line) }
.head b, .name { display: block; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
.soft { color: var(--soft) }
.list { overflow: auto; overscroll-behavior: contain; padding: 4px; scrollbar-width: thin; scrollbar-color: var(--line) transparent }
.list button { width: 100%; min-height: 32px; padding: 0 8px; gap: 8px }
.list .q { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px }
.list .q b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
.tag { flex: none; padding: 0 5px; border-radius: 4px; background: var(--sel); color: var(--link); font: 600 10px/16px "Segoe UI", system-ui, sans-serif }
.kind { width: 40px; color: var(--soft) }
.size { width: 68px; text-align: right; color: var(--soft); font-variant-numeric: tabular-nums; white-space: nowrap }
.list svg { color: var(--soft) }
.list button:hover svg, .list button:focus-visible svg { color: var(--link) }
.group { padding: 8px 8px 4px; color: var(--soft); font-weight: 600 }
.foot { padding: 4px; border-top: 1px solid var(--line) }
.foot button { width: 100%; min-height: 32px; padding: 0 8px; gap: 8px; font-weight: 600; color: var(--link) }
.say { margin: 0; padding: 12px 14px; line-height: 1.45 }
.load { height: 3px; overflow: hidden; background: var(--hover) }
.load::after { content: ""; display: block; width: 35%; height: 100%; border-radius: 2px; background: var(--accent); animation: go 1.1s ease-in-out infinite }
.toast { position: fixed; right: 16px; top: 16px; max-width: min(340px, calc(100vw - 32px)); padding: 10px 14px 10px 12px; border-radius: 12px; line-height: 1.45 }
@keyframes in { from { opacity: 0; transform: translateY(-3px) } }
@keyframes go { from { transform: translateX(-100%) } to { transform: translateX(290%) } }
@media (pointer: coarse) {
  .bar { height: 44px } .go, .small { height: 38px } .small { width: 38px }
  .list button, .foot button { min-height: 44px }
}
@media (prefers-reduced-motion: reduce) {
  .ui, .menu, button { animation: none; transition: none }
  .load::after { width: 100%; opacity: .6; animation: none }
}
@media (forced-colors: active) {
  .tile, .tag { border: 1px solid } button:hover, button:focus-visible { outline: 2px solid Highlight; outline-offset: -2px }
}`;
  // one style sheet, read once and shared by every bar
  let look;
  const css = () => { if (!look) { look = new CSSStyleSheet(); look.replaceSync(CSS); } return look; };
  const dark = () => theme ?? matchMedia("(prefers-color-scheme: dark)").matches;
  const el = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...kids); return e; };
  const ICONS = {
    get: "M8 2v8M4.5 6.5 8 10l3.5-3.5M3 13.5h10",
    help: "M6 6.2a2 2 0 1 1 2.9 1.8c-.6.3-.9.7-.9 1.4M8 11.7v.1M8 1.8a6.2 6.2 0 1 0 0 12.4A6.2 6.2 0 0 0 8 1.8",
    close: "M4 4l8 8M12 4l-8 8",
    text: "M3 4.5h10M3 8h10M3 11.5h6",
  };
  // the app's own icon, from the add-on's files
  function logo() {
    const i = document.createElement("img");
    i.className = "logo";
    i.alt = "";
    i.src = chrome.runtime.getURL("icon48.png");
    return i;
  }
  function icon(name) {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"), p = document.createElementNS(s.namespaceURI, "path");
    s.setAttribute("viewBox", "0 0 16 16");
    s.setAttribute("aria-hidden", "true");
    p.setAttribute("d", ICONS[name]);
    s.append(p);
    return s;
  }
  addEventListener("click", e => {
    const name = e.altKey ? "Alt" : e.ctrlKey ? "Ctrl" : e.shiftKey ? "Shift" : "";
    if (name && e.isTrusted) ask({ cmd: "key", name });
  }, { capture: true, signal });

  chrome.runtime.onMessage.addListener((m, s, done) => {
    if (m.cmd === "links") {
      let as = [...document.links];
      if (m.sel) { const x = getSelection(); as = as.filter(a => x.containsNode(a, true)); }
      done([...new Set(as.map(a => a.href).filter(h => /^(https?|ftp):/.test(h)))].slice(0, 2000));
    } else if (m.cmd === "note") note(m.text);
    else if (m.cmd === "changed" && open) { round++; fill(); }
  });

  function note(text) {
    const b = document.createElement("pelican-down-note");
    const r = b.attachShadow({ mode: "closed" });
    const only = new CSSStyleSheet();
    only.replaceSync(HOST + "display: block !important }");
    r.adoptedStyleSheets = [only, css()];
    const t = el("div", "toast", text);
    t.setAttribute("role", "status");
    r.append(el("div", dark() ? "ui dark" : "ui", t));
    document.documentElement.append(b);
    setTimeout(() => b.remove(), 4000);
  }
  function button(cls, title, act, ...kids) {
    const b = el("button", cls, ...kids);
    if (title) { b.title = title; b.setAttribute("aria-label", title); }
    b.onclick = e => { e.preventDefault(); e.stopPropagation(); if (e.isTrusted) act(e); };
    return b;
  }
  function hide() { if (host) host.remove(); host = root = ui = go = video = menu = null; shown = at = ""; open = false; round++; }
  function put(rule) { if (rule !== at) where.replaceSync(HOST + (at = rule)); }
  function place() {
    if (!host || !video) return;
    const r = video.getBoundingClientRect();
    if (!video.isConnected || r.width < MIN_W || r.height < minH(video) || r.bottom < 40 || r.top > innerHeight || r.right < 60) return put("display: none !important }");
    ui.classList.toggle("mini", Math.min(r.width, innerWidth) < 300);
    const w = host.offsetWidth || 224, tall = (host.offsetHeight || 32) + 2;
    // above the picture when there is room, otherwise just inside its corner
    const x = Math.round(Math.max(4, Math.min(innerWidth - w - 4, r.right - w)));
    const y = Math.round(r.top >= tall ? r.top - tall : Math.max(4, r.top + 6));
    put(`display: block !important; left: ${x}px !important; top: ${y}px !important }`);
    if (menu) fit();
  }
  // Pelican Down starts reading a video's versions before the bar is clicked, so the list is
  // ready then (it remembers them for half an hour): as soon as the video is found, or after it
  // has played the seconds set in Settings, General
  const warmed = new Set(), waiting = new Set();
  async function warm(v) {
    const page = location.href;
    if (warmed.has(page) || waiting.has(page)) return;
    waiting.add(page);
    const p = await panel(false);
    waiting.delete(page);
    if (!p || !p.app || !p.prefetch || page !== location.href) return;
    const go = () => {
      if (warmed.has(location.href) || sources(v).length) return;
      warmed.add(location.href);
      ask({ cmd: "video", url: location.href });
    };
    const after = p.after || 0;
    if (after <= 0) return go();
    // one watcher per page, however often the page is looked at meanwhile
    waiting.add(page);
    const tick = () => {
      if (page !== location.href) { v.removeEventListener("timeupdate", tick); waiting.delete(page); return; }
      if (v.paused || v.currentTime < after) return;
      v.removeEventListener("timeupdate", tick);
      waiting.delete(page);
      go();
    };
    v.addEventListener("timeupdate", tick);
  }
  function build(v) {
    hide();
    warm(v);
    video = v;
    host = document.createElement("pelican-down-bar");
    where = new CSSStyleSheet();
    put("display: block !important }");
    root = host.attachShadow({ mode: "closed" });
    root.adoptedStyleSheets = [where, css()];
    go = button("go", "", e => toggle(!open, e.detail === 0), logo(), el("span", "", sound(v) ? "Download this sound" : "Download this video"));
    go.setAttribute("aria-label", sound(v) ? "Download this sound" : "Download this video");
    go.setAttribute("aria-haspopup", "menu");
    go.setAttribute("aria-expanded", "false");
    ui = el("div", dark() ? "ui dark" : "ui", el("div", "bar", go,
      button("small help", "Help", () => { toggle(true, false, false); say("Select a version to download it. To hide this bar, open Pelican Down, Settings, General."); }, icon("help")),
      button("small", "Close", () => { closed.set(video, key(video)); hide(); }, icon("close"))));
    ui.addEventListener("keydown", keys);
    root.append(ui);
    (document.fullscreenElement && document.fullscreenElement.contains(v) && document.fullscreenElement !== v ? document.fullscreenElement : document.documentElement).append(host);
    place();
  }
  let focus = false; // opened from the keyboard: the first version gets the focus
  function toggle(on, byKey, ask = true) {
    open = on;
    focus = on && byKey;
    round++;
    if (go) go.setAttribute("aria-expanded", String(on));
    if (!on) drop();
    else if (ask) { if (!menu) say(warmed.has(location.href) ? "Almost ready..." : "Reading versions...", true); fill(); }
  }
  function keys(e) {
    const mine = ["ArrowDown", "ArrowUp", "Home", "End", "Enter", " ", "Escape", "Tab"].includes(e.key);
    if (!mine) return;
    e.stopPropagation(); // the player's own keys stay out of it
    if (e.key === "Escape" && open) { e.preventDefault(); toggle(false); go.focus(); return; }
    if (!open || !menu || !/^(Arrow|Home|End)/.test(e.key)) return;
    e.preventDefault();
    const all = [...menu.querySelectorAll("button")], n = all.indexOf(root.activeElement);
    if (!all.length) { focus = true; return; } // the list is still on its way
    all[e.key === "Home" ? 0 : e.key === "End" ? all.length - 1 : e.key === "ArrowDown" ? (n + 1) % all.length : (n <= 0 ? all.length : n) - 1].focus();
  }  // what the add-on's other half knows; an older one left running answers less
  async function panel(wake) {
    const p = await ask({ cmd: "panel", wake });
    if (p && typeof p.dark === "boolean") { theme = p.dark; if (ui) ui.classList.toggle("dark", theme); }
    if (p) return p;
    const app = await ask({ cmd: "ping" });
    const media = await ask({ cmd: "media" });
    if (!app && !media) return null;
    return { on: app ? !!app.panels : true, app: !!app, title: document.title, media: (media || []).map(x => ({ h: 0, size: 0, ...x, kind: x.kind || (x.type === "stream" ? "TS" : (x.type || "").split("/")[1] || "MP4").toUpperCase() })) };
  }
  const sources = v => [...new Set([v.currentSrc, v.src, ...[...v.querySelectorAll("source")].map(s => s.src)])].filter(u => /^https?:/.test(u || "") && !/\.(m3u8|mpd)(\?|$)/.test(u));
  // the same address with its range pieces taken off (see background.js)
  const base = u => { try { const x = new URL(u); x.searchParams.delete("bytestart"); x.searchParams.delete("byteend"); return x.href; } catch { return u; } };
  const key = v => location.href + "|" + (v.currentSrc || "");
  function drop() { if (menu) menu.remove(); menu = null; shown = ""; }
  // keeps the list inside the window, above the bar when there is more room there
  function fit() {
    const b = host.getBoundingClientRect(), w = menu.offsetWidth;
    const under = innerHeight - b.bottom - 12, over = b.top - 12;
    const up = under < 220 && over > under;
    menu.classList.toggle("up", up);
    menu.style.maxHeight = Math.max(120, Math.min(420, up ? over : under)) + "px";
    menu.style.left = Math.round(Math.max(8, Math.min(innerWidth - w - 8, b.right - w)) - b.left) + "px";
  }
  // drawn again only when something in it changed, so it doesn't flicker
  function show(what, ...nodes) {
    if (!root || what === shown) return;
    shown = what;
    const from = menu && menu.querySelector(".list"), top = from ? from.scrollTop : 0;
    const had = menu ? [...menu.querySelectorAll("button")].indexOf(root.activeElement) : -1;
    if (!menu) ui.append(menu = el("div", "menu"));
    menu.setAttribute("role", "menu");
    menu.replaceChildren(...nodes);
    fit();
    const list = menu.querySelector(".list"), all = menu.querySelectorAll("button");
    if (list) list.scrollTop = top;
    if (all.length && (had >= 0 || focus)) { all[Math.max(0, Math.min(had, all.length - 1))].focus(); focus = false; }
  }
  function say(text, busy) {
    const key = "say" + (busy ? 1 : 0);
    const old = menu && shown.startsWith(key) && menu.querySelector(".say");
    if (old) { if (old.textContent !== text) old.textContent = text; shown = key + text; return; }
    const p = el("p", "say", text);
    p.setAttribute("role", "status");
    show(key + text, p, ...(busy ? [el("div", "load")] : []));
  }  const clean = t => (t || "video").replace(/^\(\d+\)\s*/, "").replace(/ - YouTube$/, "").replace(/[\\/:*?"<>|]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 100) || "video";
  const mb = n => !n ? "" : n >= 1073741824 ? (n / 1073741824).toFixed(2) + " GB" : n >= 10485760 ? Math.round(n / 1048576) + " MB" : (n / 1048576).toFixed(1) + " MB";
  const sharp = h => h >= 4320 ? "8K" : h >= 2160 ? "4K" : h >= 1440 ? "2K" : h >= 720 ? "HD" : "";
  const LOST = "Pelican Down did not answer.";
  async function fill() {
    const v = video, mine = round;
    const gone = () => !root || v !== video || !open || mine !== round;
    const info = await panel(true);
    if (gone()) return;
    if (!info) return say("The add-on is new. Reload this page. If you see this again, press the round arrow on its card at chrome://extensions.");
    if (!info.app) return say("Pelican Down did not start. Start Pelican Down. Then try again.");
    let list = info.media.slice();
    const src = v.currentSrc;
    for (const u of sources(v).reverse()) if (!list.some(x => x.url === u)) list.unshift({ url: u, kind: (/\.(\w{2,4})(\?|$)/.exec(u) || [])[1]?.toUpperCase() || (sound(v) ? "MP3" : "MP4"), h: 0, size: 0 });
    for (const x of list) if (x.url === src && !x.h) x.h = v.videoHeight || 0;
    // the list holds everything the page was seen playing; when this video's own
    // address is among it, the menu is about this video alone, one row per file
    const srcs = sources(v).map(base);
    if (srcs.length) {
      const own = list.filter(x => srcs.includes(base(x.url)));
      if (own.length) list = own.filter((x, k) => own.findIndex(y => base(y.url) === base(x.url)) === k);
    }
    // nothing whole was seen: the program may know the page's versions
    if (!list.length || list.every(x => x.only)) {
      const page = location.href;
      let r, t = 0, miss = 0;
      do {
        if (t) {
          say(r.getting !== undefined ? "Installing the video helper. " + r.getting : "Reading versions...", true);
          if (r.getting !== undefined) t = 1;
          await new Promise(f => setTimeout(f, 700));
          if (gone()) return;
        }
        r = await ask({ cmd: "video", url: page });
        // a busy program can miss one question
        if (r) miss = 0; else if (++miss < 6) r = { wait: true };
        if (gone() || page !== location.href) return;
      } while (r && r.wait && ++t < 140);
      if (r && r.rows && r.rows.length) list.splice(0, list.length, ...r.rows);
      else if (!list.length) return say(r && r.helper === false ? "This site needs the video helper. Open Pelican Down, Help, Browser add-on. Press Install now."
        : r && r.error ? "No version found. " + r.error : "No file found. The video is protected or split.");
    }
    const title = clean(info.title || document.title);
    const send = async x => {
      toggle(false);
      const name = x.url.includes("#pelican-down=") ? "" : title + (x.h ? " " + x.h + "p" : "") + "." + x.kind.toLowerCase();
      if (!await ask({ cmd: "send", url: x.url, name })) note(LOST);
    };
    const row = x => {
      const words = x.kind === "TTML", main = x.note || (x.h ? x.h + "p" : sound(v) ? "Sound" : "Video");
      const tags = [x.h && sharp(x.h), x.only && "No sound"].filter(Boolean).map(t => el("span", "tag", t));
      const b = button("", "", () => send(x), icon(words ? "text" : "get"), el("span", "q", el("b", "", main), ...tags), el("span", "kind", x.kind), el("span", "size", mb(x.size)));
      b.title = title;
      b.setAttribute("role", "menuitem");
      return b;
    };
    const films = list.filter(x => x.kind !== "TTML"), subs = list.filter(x => x.kind === "TTML");
    const box = el("div", "list", ...films.map(row));
    if (subs.length) box.append(el("div", "group", "Subtitles"), ...subs.map(row));
    const nodes = [el("div", "head", el("b", "", title), el("span", "soft", list.length === 1 ? "1 version" : list.length + " versions")), box];
    nodes[0].firstChild.title = title;
    if (list.length > 1) {
      const all = button("", "", async () => {
        toggle(false);
        if (!await ask({ cmd: "sendall", links: list.map(x => x.url) })) note(LOST);
      }, icon("get"), "Download all");
      all.setAttribute("role", "menuitem");
      nodes.push(el("div", "foot", all));
    }
    show(JSON.stringify([title, list]), ...nodes);
  }  // players also sit inside open components, which a plain search doesn't enter
  let rooms = [], looked = 0, count = -1;
  const pictures = document.getElementsByTagName("video"), sounds = document.getElementsByTagName("audio");
  function players() {
    const now = Date.now();
    // the whole page is only walked again after it grew or shrank, or a while passed
    if (now - looked > 4000) {
      const n = document.getElementsByTagName("*").length;
      if (n !== count || now - looked > 20000) {
        count = n;
        looked = now;
        rooms = [];
        const walk = (r, deep) => {
          for (const e of r.querySelectorAll("*")) if (e.shadowRoot && rooms.length < 300 && deep < 6) { rooms.push(e.shadowRoot); walk(e.shadowRoot, deep + 1); }
        };
        walk(document, 0);
      }
    }
    const all = [...pictures];
    for (const a of sounds) if (a.controls) all.push(a);
    for (const r of rooms) all.push(...r.querySelectorAll("video, audio[controls]"));
    return all;
  }  // a small silent loop without controls is decoration; anything playable counts
  const player = (v, r) => {
    if (sound(v)) return r.width >= MIN_W && r.height >= minH(v);
    if (r.width < MIN_W || r.height < minH(v)) return false;
    const st = getComputedStyle(v);
    if (st.visibility === "hidden") return false;
    return v.controls || v.currentSrc || v.srcObject || v.readyState > 0 || v.poster || sources(v).length > 0;
  };
  async function scan() {
    timer = 0;
    if (signal.aborted) return;
    if (host && !host.isConnected) hide();
    let best, area = 0;
    for (const v of players()) {
      const r = v.getBoundingClientRect();
      const a = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
      if (a > area && player(v, r) && closed.get(v) !== key(v)) { best = v; area = a * (v.paused ? 1 : 2); }
    }
    if (!best) { if (host && !open) hide(); return; }
    // sites that change pages inside one player (YouTube): the new page's video gets ready too
    if (best === video) warm(video);
    if (best !== video) {
      const info = await panel();
      if ((!info || info.on) && best.isConnected && best !== video && closed.get(best) !== key(best)) build(best);
      return;
    }
    place();
  }
  function soon(ms = 250) { if (!timer) timer = setTimeout(scan, ms); }
  for (const e of ["play", "playing", "loadedmetadata", "emptied", "resize"]) document.addEventListener(e, () => soon(), { capture: true, signal });
  let frame = 0;
  const move = () => { if (host && !frame) frame = requestAnimationFrame(() => { frame = 0; place(); }); soon(400); };
  addEventListener("scroll", move, { passive: true, capture: true, signal });
  addEventListener("resize", move, { passive: true, signal });
  document.addEventListener("fullscreenchange", () => { hide(); soon(100); }, { signal });
  addEventListener("pointerdown", e => { if (open && host && !e.composedPath().includes(host)) toggle(false); }, { capture: true, signal });
  addEventListener("keydown", e => { if (open && e.key === "Escape") toggle(false); }, { capture: true, signal });
  // only pages with a video pay for the slow check that follows layout changes
  tick = setInterval(() => { if (!document.hidden && innerWidth >= MIN_W && (host || players().length)) soon(0); }, 1200);
  soon(600);
})();

const APP = "http://127.0.0.1:41777";
const HOST = "io.github.siftullah.pelican_down.link";
let keys = { name: "", at: 0 };

const VERSION = chrome.runtime.getManifest().version;
// Another download manager's add-on would take the same files.
const RIVALS = ["ngpampappnmepgilojfohadhhmbhlaek", "llbjbkhnmlidjebalopleeepgdfgcpec"];
async function rival() {
  for (const id of RIVALS) {
    const x = await chrome.management.get(id).catch(() => null);
    if (x && x.enabled) return { id, name: x.name };
  }
  return null;
}
async function ping() {
  const other = await rival();
  let j = null;
  try {
    const r = await fetch(APP + "/ping", { headers: { "X-Pelican-Down-Addon": VERSION, "X-Pelican-Down-Rival": other ? encodeURIComponent(other.name) : "" }, signal: AbortSignal.timeout(3000) });
    j = await r.json();
  } catch {}
  if (!j || j.app !== "pelican-down-ok") j = null;
  if (j) chrome.storage.local.set({ app: j });
  chrome.action.setBadgeBackgroundColor({ color: "#b42318" });
  chrome.action.setBadgeText({ text: !j ? "off" : j.addon_ready && j.addon_ready !== VERSION ? "new" : other ? "2x" : "" });
  chrome.action.setTitle({ title: !j ? "Pelican Down is closed" : other ? other.name + " is on. It can take the same downloads" : "Pelican Down" });
  return j;
}
// Starts the program through the helper it registered, when it isn't running.
let starting = null;
async function wake() {
  const j = await ping();
  if (j) return j;
  starting = starting || chrome.runtime.sendNativeMessage(HOST, { cmd: "start" }).catch(() => null).finally(() => { starting = null; });
  const r = await starting;
  return r && r.ok ? ping() : null;
}
async function post(body) {
  if (!await wake()) return false;
  try {
    const r = await fetch(APP + "/add", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), signal: AbortSignal.timeout(4000) });
    return r.ok;
  } catch { return false; }
}
async function send(url, referer, filename) {
  let cookies = "";
  try { cookies = (await chrome.cookies.getAll({ url })).map(c => c.name + "=" + c.value).join("; "); } catch {}
  return post({ url, referer: referer || "", filename: filename || "", cookies, ua: navigator.userAgent });
}
// The versions of a split video, asked of the program; it may say "wait".
async function versions(url) {
  try {
    const r = await fetch(APP + "/video", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ url }), signal: AbortSignal.timeout(15000) });
    return r.ok ? await r.json() : null;
  } catch { return null; }
}
const fileName = p => (p || "").split(/[\\/]/).pop();
const extOf = s => { try { const p = new URL(s).pathname; const i = p.lastIndexOf("."); return i < 0 ? "" : p.slice(i + 1).toLowerCase(); } catch { return ""; } };
const onSite = (host, list) => (list || "").split(/\s+/).filter(Boolean).some(x => {
  x = x.replace(/^\*\./, "");
  if (x.includes("*")) return new RegExp("^" + x.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*") + "$", "i").test(host);
  return host === x || host.endsWith("." + x);
});
const onAddr = (url, list) => (list || "").split(/\r?\n/).map(x => x.trim()).filter(Boolean)
  .some(x => new RegExp("^" + x.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*") + "$", "i").test(url));
// "r0*" in the list stands for r00, r01 ...
const listed = (ext, list) => (list || "").toLowerCase().split(/\s+/).some(x => x && (x === ext || x.endsWith("*") && ext.startsWith(x.slice(0, -1))));

// Files that answer a submitted form can't be asked for again, so the browser keeps them.
const forms = new Map();
chrome.webRequest.onBeforeRequest.addListener(d => {
  if (d.method !== "POST") return;
  forms.set(d.requestId, { url: d.url, at: Date.now() });
  for (const [k, v] of forms) if (v.at < Date.now() - 120000) forms.delete(k);
}, { urls: ["http://*/*", "https://*/*"], types: ["main_frame", "sub_frame", "other"] });
chrome.webRequest.onBeforeRedirect.addListener(d => { forms.delete(d.requestId); }, { urls: ["http://*/*", "https://*/*"], types: ["main_frame", "sub_frame", "other"] });
const fromForm = url => [...forms.values()].some(v => v.url === url && v.at > Date.now() - 120000);

// ---- downloads: decided before the browser asks where to save ----
async function take(d) {
  const url = d.finalUrl || d.url;
  if (!/^https?:/.test(url) || d.incognito || d.byExtensionId) return false;
  if ((await chrome.storage.local.get("paused")).paused) return false;
  if (fromForm(url)) return false;
  // with the program closed, its last known settings decide whether to start it
  const app = await ping() || (await chrome.storage.local.get("app")).app;
  if (!app || !app.capture) return false;
  const key = Date.now() - keys.at < 4000 ? keys.name : "";
  if (key && key === app.prevent) return false;
  if (!(key && key === app.force)) {
    if (onSite(new URL(url).hostname, app.skip) || onAddr(url, app.addrs)) return false;
    const name = fileName(d.filename);
    const ext = name.includes(".") ? name.split(".").pop().toLowerCase() : extOf(url);
    if (!listed(ext, app.exts)) return false;
  }
  return send(url, d.referrer, fileName(d.filename));
}
const wanted = d => /^https?:/.test(d.finalUrl || d.url) && !d.incognito && !d.byExtensionId;
const held = new Map(); // downloads stopped until it's decided who takes them
async function release(id) {
  const h = held.get(id);
  held.delete(id);
  if (!h || !await h) return; // the pause first has to have happened
  try { await chrome.downloads.resume(id); } catch {}
}
chrome.downloads.onCreated.addListener(d => {
  if (d.state !== "in_progress" || d.startTime && Date.parse(d.startTime) < Date.now() - 10000 || !wanted(d)) return;
  held.set(d.id, chrome.downloads.pause(d.id).then(() => true, () => false));
  // nothing stays stopped, whatever happens
  setTimeout(() => release(d.id), 20000);
});
chrome.downloads.onDeterminingFilename.addListener((d, suggest) => {
  // the browser's copy is only dropped once the program has accepted the link
  take(d).then(async ok => {
    if (ok) {
      held.delete(d.id);
      try { await chrome.downloads.cancel(d.id); } catch {}
      try { suggest(); } catch {}
      try { await chrome.downloads.erase({ id: d.id }); } catch {}
    } else { suggest(); release(d.id); }
  }).catch(() => { suggest(); release(d.id); });
  return true;
});

// ---- one right-click entry ----
chrome.runtime.onInstalled.addListener(async () => {
  await chrome.contextMenus.removeAll();
  chrome.contextMenus.create({ id: "pelican-down", title: "Download with Pelican Down", contexts: ["page", "frame", "link", "image", "video", "audio", "selection"], documentUrlPatterns: ["http://*/*", "https://*/*"] });
});
// pages already open get the panel too, also after being switched off and on
(async () => {
  if ((await chrome.storage.session.get("in")).in) return;
  await chrome.storage.session.set({ in: true });
  for (const t of await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] }))
    if (!t.discarded) chrome.scripting.executeScript({ target: { tabId: t.id, allFrames: true }, files: ["content.js"] }).catch(() => {});
})();
async function tell(tab, text) {
  try { await chrome.tabs.sendMessage(tab.id, { cmd: "note", text }, { frameId: 0 }); } catch {}
}
const OFF = "Pelican Down did not start. Start Pelican Down. Then try again.";
chrome.contextMenus.onClicked.addListener(async (i, tab) => {
  const page = i.frameUrl || i.pageUrl || (tab && tab.url);
  const one = [i.srcUrl, i.linkUrl].find(u => u && /^(https?|ftp):/.test(u));
  if (one) { if (!await send(one, page)) tell(tab, OFF); return; }
  let links = [];
  try { links = await chrome.tabs.sendMessage(tab.id, { cmd: "links", sel: !!i.selectionText }, { frameId: i.frameId || 0 }); } catch {}
  if (!links || !links.length) tell(tab, "No links found.");
  else if (!await post({ url: "", links })) tell(tab, OFF);
});
async function menus() {
  const a = await ping();
  chrome.contextMenus.update("pelican-down", { visible: !a || !!a.menu }).catch(() => {});
}
chrome.tabs.onActivated.addListener(menus);
menus();

// ---- media seen in each tab; kept while the browser is open ----
let line = Promise.resolve();
const box = id => "m" + id;
const media = async id => (await chrome.storage.session.get(box(id)))[box(id)] || [];
function change(id, f) { // one after another, so nothing is lost
  line = line.then(async () => {
    const a = await media(id);
    const b = f(a);
    if (b) {
      await chrome.storage.session.set({ [box(id)]: b });
      chrome.tabs.sendMessage(id, { cmd: "changed" }).catch(() => {});
    }
  }).catch(() => {});
  return line;
}
const kind = (type, url) => {
  const t = (type.split("/")[1] || "").split(";")[0].replace(/^x-/, "");
  const e = extOf(url);
  return ({ mpeg: type.startsWith("audio") ? "MP3" : "MPEG", quicktime: "MOV", matroska: "MKV", "mp4": type.startsWith("audio") ? "M4A" : "MP4" }[t] || (/^(mp4|webm|mkv|mov|mp3|m4a|ogg|flv)$/.test(e) ? e : t)).toUpperCase() || "VIDEO";
};
async function variants(url) {
  try {
    const t = await (await fetch(url, { credentials: "include", signal: AbortSignal.timeout(6000) })).text();
    if (!t.startsWith("#EXTM3U") || !t.includes("#EXT-X-STREAM-INF")) return null;
    const sound = /#EXT-X-MEDIA:[^\n]*TYPE=AUDIO[^\n]*URI=/.test(t);
    const ls = t.split(/\r?\n/), out = [];
    ls.forEach((l, k) => {
      if (!l.startsWith("#EXT-X-STREAM-INF")) return;
      const next = ls.slice(k + 1).find(x => x && !x.startsWith("#"));
      if (!next) return;
      const h = +(/RESOLUTION=\d+x(\d+)/.exec(l) || [])[1] || 0;
      out.push({ url: new URL(next, url).href, kind: "TS", h, size: 0, only: sound && /AUDIO=/.test(l) });
    });
    out.sort((a, b) => b.h - a.h);
    return out.filter((x, k) => out.findIndex(y => y.h === x.h) === k);
  } catch { return null; }
}
// Instagram and Facebook hand one file out in pieces, each piece a different
// address (bytestart/byteend): without this, one video fills the list twenty times over.
const base = u => { try { const x = new URL(u); x.searchParams.delete("bytestart"); x.searchParams.delete("byteend"); return x.href; } catch { return u; } };
chrome.webRequest.onHeadersReceived.addListener(d => {
  if (d.tabId < 0 || d.statusCode >= 300) return;
  const h = n => ((d.responseHeaders || []).find(x => x.name.toLowerCase() === n) || {}).value || "";
  const type = h("content-type").toLowerCase();
  const list = /mpegurl/.test(type) || /\.m3u8(\?|$)/.test(d.url);
  const size = Number(h("content-range").split("/")[1] || h("content-length")) || 0;
  const direct = /^(video|audio)\//.test(type) && !/mp2t|iso\.segment/.test(type) && !/\.(ts|m4s)(\?|$)/.test(d.url) && size > 200000
    && !/\/videoplayback\?/.test(d.url); // pieces of a split stream are no use alone
  if (!list && !direct) return;
  if (!list) { change(d.tabId, a => {
    const i = a.findIndex(x => base(x.url) === base(d.url));
    if (i < 0) return [...a, { url: d.url, frame: d.frameId, kind: kind(type, d.url), h: 0, size, at: Date.now() }].slice(-20);
    // pieces of one file: keep the listing on the whole file when it passes by —
    // a lone piece, even the first, is not a playable file
    const rank = u => { try { const x = new URL(u); return [x.searchParams.has("byteend") ? 1 : 0, Number(x.searchParams.get("bytestart")) || 0]; } catch { return [0, 0]; } };
    const [w0, s0] = rank(a[i].url), [w1, s1] = rank(d.url);
    if (w1 < w0 || (w1 === w0 && s1 < s0)) a[i] = { ...a[i], url: d.url, size, at: Date.now() };
    return a;
  }); return; }
  (async () => {
    if ((await media(d.tabId)).some(x => x.url === d.url || x.from === d.url)) return;
    const v = await variants(d.url);
    change(d.tabId, a => {
      if (a.some(x => x.url === d.url || x.from === d.url)) return null;
      const add = v && v.length ? v.map(x => ({ ...x, from: d.url, frame: d.frameId, at: Date.now() })) : [{ url: d.url, frame: d.frameId, kind: "TS", h: 0, size: 0, at: Date.now() }];
      return [...a.filter(x => !add.some(y => y.url === x.url)), ...add].slice(-20);
    });
  })();
}, { urls: ["http://*/*", "https://*/*"], types: ["media", "xmlhttprequest", "other"] }, ["responseHeaders"]);
// a new page starts a new list; a link that turns out to be a file doesn't
chrome.webRequest.onHeadersReceived.addListener(d => {
  const h = n => ((d.responseHeaders || []).find(x => x.name.toLowerCase() === n) || {}).value || "";
  if (/html/i.test(h("content-type")) && !/^attachment/i.test(h("content-disposition"))) change(d.tabId, a => a.length ? [] : null);
}, { urls: ["http://*/*", "https://*/*"], types: ["main_frame"] }, ["responseHeaders"]);
// sites that swap pages without loading: forget what came before the swap
const last = new Map();
chrome.tabs.onUpdated.addListener((id, c) => {
  if (!c.url) return;
  const now = c.url.split("#")[0], was = last.get(id);
  last.set(id, now);
  if (was && was !== now) change(id, a => { const b = a.filter(x => x.at > Date.now() - 3000); return b.length === a.length ? null : b; });
});
chrome.tabs.onRemoved.addListener(id => { last.delete(id); chrome.storage.session.remove(box(id)); });

chrome.runtime.onMessage.addListener((m, s, done) => {
  (async () => {
    const tab = s.tab ? s.tab.id : m.tab;
    if (m.cmd === "key") { keys = { name: m.name, at: Date.now() }; done(true); }
    else if (m.cmd === "media") done(await media(tab));
    else if (m.cmd === "ping") done(await ping());
    else if (m.cmd === "wake") done(await wake());
    else if (m.cmd === "rival") done(await rival());
    else if (m.cmd === "panel") {
      const app = m.wake ? await wake() : await ping();
      const host = (() => { try { return new URL(s.tab.url).hostname; } catch { return ""; } })();
      done({ on: app ? !!app.panels && !onSite(host, app.skip) && !onSite(host, app.panel_skip) : true, app: !!app, prefetch: !!app && app.prefetch !== false, after: app && Number.isFinite(app.prefetch_after) ? app.prefetch_after : 0, dark: app ? app.dark : undefined, media: await media(tab), title: s.tab && s.tab.title });
    }
    else if (m.cmd === "send") done(await send(m.url, m.page || (s.tab && s.tab.url), m.name || ""));
    else if (m.cmd === "video") done(await versions(m.url));
    else if (m.cmd === "sendall") done(await post({ url: "", links: m.links }));
    else done(null);
  })();
  return true;
});

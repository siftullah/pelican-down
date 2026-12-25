//! Videos a site sends in split pieces, through a separate program the person
//! installs (yt-dlp, with ffmpeg to join picture and sound). Nothing here takes
//! a site's protection apart, and without that program it only says so.
use crate::{model::*, platform};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A page and which version of its video to fetch. It travels as the page's
/// address with `#pelican-down=1080&size=...&name=...` after it.
pub struct Pick {
    pub page: String,
    pub what: String,
    pub name: String,
    pub size: Option<u64>,
    pub referer: String,
    /// Borrow the browser's sign-in for this one (see `cookie_browser`).
    pub cookies: bool,
}
/// A video list as a whole, best version.
pub fn whole(url: &str, referer: &str) -> Pick {
    Pick { page: url.into(), what: "0".into(), name: String::new(), size: None, referer: referer.into(), cookies: false }
}
pub fn parse(u: &str) -> Option<Pick> {
    let (page, f) = u.split_once('#')?;
    if !f.starts_with("pelican-down=") || !page.starts_with("http") {
        return None;
    }
    let q: HashMap<String, String> = url::form_urlencoded::parse(f.as_bytes()).into_owned().collect();
    let what = q.get("pelican-down")?.clone();
    let sub = what.strip_prefix("sub-");
    let ok = match sub {
        Some(l) => !l.is_empty() && l.len() < 24 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        None => what.len() < 6 && what.parse::<u32>().is_ok() && what.chars().all(|c| c.is_ascii_digit()),
    };
    ok.then(|| Pick { page: page.into(), what, name: clean_name(q.get("name").map(String::as_str).unwrap_or("video.mp4")), size: q.get("size").and_then(|s| s.parse().ok()).filter(|n| *n > 0), referer: String::new(), cookies: q.get("ck").is_some_and(|v| v == "1") })
}
fn link(page: &str, what: &str, name: &str, size: u64) -> String {
    let f: String = url::form_urlencoded::Serializer::new(String::new()).append_pair("pelican-down", what).append_pair("size", &size.to_string()).append_pair("name", name).finish();
    format!("{page}#{f}")
}

fn places() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect()).unwrap_or_default();
    // a fresh install isn't on the path of a program already running
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Microsoft\\WinGet\\Links"));
    }
    v.push(platform::data_dir().join("tools"));
    v
}
pub fn find(n: &str) -> Option<PathBuf> {
    let n = if cfg!(windows) { format!("{n}.exe") } else { n.to_string() };
    places().into_iter().map(|d| d.join(&n)).find(|f| f.is_file())
}
pub fn helper() -> bool {
    find("yt-dlp").is_some()
}
pub fn joiner() -> bool {
    find("ffmpeg").is_some()
}

fn command(o: &Options, page: &str, ck: Option<&str>) -> Option<Command> {
    let mut c = Command::new(find("yt-dlp")?);
    platform::quiet(&mut c);
    if let Ok(p) = std::env::join_paths(places()) {
        c.env("PATH", p);
    }
    // the person's own yt-dlp settings (config file, commands to run...) stay out of it;
    // a sign-in borrowed for this one page is passed only when the page asked for it
    c.args(["--ignore-config", "--no-playlist", "--no-warnings", "--encoding", "utf-8"]);
    if let Some(b) = ck {
        c.args(["--cookies-from-browser", b]);
    }
    c.env("PYTHONIOENCODING", "utf-8");
    let mut proxy = |p: String| {
        // not on the command line, where other programs could read a password
        c.env("HTTP_PROXY", &p).env("HTTPS_PROXY", &p).env("NO_PROXY", o.proxy_skip.replace(' ', ""));
    };
    let off = match o.proxy {
        ProxyMode::System => {
            // the helper reads Windows' servers by itself, but not its script
            if let Some(p) = Some(platform::windows_proxy()).filter(|w| !w.script.is_empty()).and_then(|w| w.pick(page)) {
                proxy(p);
            }
            false
        }
        ProxyMode::None => true,
        ProxyMode::Manual if o.proxy_https => match url::Url::parse(&format!("{}://{}:{}", o.proxy_type, o.proxy_host, o.proxy_port)) {
            Ok(mut u) => {
                if !o.proxy_user.is_empty() {
                    let _ = u.set_username(&o.proxy_user);
                    let _ = u.set_password(Some(&o.proxy_pass.0));
                }
                proxy(u.to_string());
                false
            }
            Err(_) => return None,
        },
        ProxyMode::Manual => true,
        ProxyMode::Script => match platform::script_proxy(o.proxy_script.trim(), page) {
            Some(p) => {
                proxy(p);
                false
            }
            None => true,
        },
    };
    if off {
        c.args(["--proxy", ""]);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    Some(c)
}
/// A page on Instagram, where a post or story often asks for a sign-in.
fn is_instagram(page: &str) -> bool {
    url::Url::parse(page).is_ok_and(|u| u.domain().is_some_and(|d| d == "instagram.com" || d.ends_with(".instagram.com")))
}
/// The first enabled capture browser whose sign-in the helper may borrow, with the name
/// to show the person. Only for Instagram, only when the helper asked for a sign-in, and
/// only when the person turned this on in Settings (it is off at first).
fn cookie_browser(o: &Options, page: &str) -> Option<(&'static str, &'static str)> {
    if !o.insta_sign_in || !is_instagram(page) {
        return None;
    }
    o.browsers.iter().filter(|(_, on)| *on).find_map(|(name, _)| match name.as_str() {
        "Google Chrome" => Some(("chrome", "Google Chrome")),
        "Microsoft Edge" => Some(("edge", "Microsoft Edge")),
        "Opera" => Some(("opera", "Opera")),
        "Other Chromium browsers" => Some(("chromium", "Chromium")),
        _ => None,
    })
}
/// The helper said this page needs a sign-in. Instagram's common form is an empty
/// media response that points at `--cookies-from-browser`.
fn login_error(t: &str) -> bool {
    let t = t.to_lowercase();
    t.contains("empty media response") || t.contains("--cookies") || t.contains("login required") || t.contains("authentication")
}
/// What to tell the person when a page asks for a sign-in that may not be borrowed.
fn sign_in_hint(o: &Options, page: &str, e: String) -> String {
    if !o.insta_sign_in && is_instagram(page) && login_error(&e) {
        "Instagram asks for a sign-in. To use your browser's, turn on \"Use my browser's sign-in for Instagram videos\" in Settings, General.".into()
    } else {
        e
    }
}
/// The helper starts programs of its own, so all of them have to go.
fn end(c: &mut Child) {
    if cfg!(windows) {
        let mut k = Command::new("taskkill");
        let _ = platform::quiet(&mut k).args(["/T", "/F", "/PID", &c.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    } else {
        // its ffmpeg and the like
        let _ = Command::new("pkill").args(["-KILL", "-P", &c.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = c.kill();
    let _ = c.wait();
}
/// The last line the helper complained with, short enough to show.
fn reason(t: &str) -> String {
    let l = t.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("The video helper cannot read this page.");
    l.trim_start_matches("ERROR:").trim().chars().take(200).collect()
}
fn listen(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut v = vec![];
        let _ = (&mut r).take(64 << 20).read_to_end(&mut v);
        v
    })
}

/// What a page's video comes in, as the add-on's menu shows it. Answers at once
/// with `wait` while the helper is still looking.
pub fn list(e: &std::sync::Arc<crate::engine::Engine>, page: &str) -> Value {
    let o = &e.opts();
    type Seen = HashMap<String, (Instant, Option<Value>)>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let page = page.split('#').next().unwrap_or("").to_string();
    if !crate::helper::complete() {
        if crate::helper::retry(e) {
            return json!({ "helper": true, "wait": true, "getting": crate::helper::note().0 });
        }
        if !helper() {
            return json!({ "helper": false });
        }
    }
    let mut g = SEEN.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    m.retain(|_, (t, v)| t.elapsed() < Duration::from_secs(match v { Some(v) if v["error"].is_string() => 20, _ => 1800 }));
    match m.get(&page) {
        Some((_, Some(v))) => return v.clone(),
        Some((_, None)) => return json!({ "helper": true, "wait": true }),
        None => {}
    }
    if m.len() > 50 {
        m.retain(|_, (_, v)| v.is_none());
    }
    if m.values().filter(|(_, v)| v.is_none()).count() < 2 {
        m.insert(page.clone(), (Instant::now(), None));
        let o = o.clone();
        std::thread::spawn(move || {
            let v = look(&o, &page).unwrap_or_else(|e| json!({ "helper": true, "error": e }));
            SEEN.lock().unwrap().get_or_insert_with(HashMap::new).insert(page, (Instant::now(), Some(v)));
        });
    }
    json!({ "helper": true, "wait": true })
}
fn look(o: &Options, page: &str) -> Result<Value, String> {
    match probe(o, page, None) {
        Ok(v) => Ok(v),
        Err(e) => {
            let Some((b, label)) = cookie_browser(o, page).filter(|_| login_error(&e)) else { return Err(sign_in_hint(o, page, e)) };
            probe(o, page, Some(b)).map_err(|_| format!("Instagram would not share this without a sign-in. Log in to Instagram in {label}, then try again."))
        }
    }
}
fn probe(o: &Options, page: &str, ck: Option<&str>) -> Result<Value, String> {
    let mut c = command(o, page, ck).ok_or("The video helper is not available.")?.args(["-J", "--", page]).spawn().map_err(|e| e.to_string())?;
    let (out, err) = (listen(c.stdout.take().unwrap()), listen(c.stderr.take().unwrap()));
    let t = Instant::now();
    loop {
        match c.try_wait() {
            Ok(Some(_)) => break,
            _ if t.elapsed() > Duration::from_secs(90) => {
                end(&mut c);
                return Err("The video helper took too much time.".into());
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    let j: Value = serde_json::from_slice(&out).map_err(|_| reason(&String::from_utf8_lossy(&err)))?;
    let join = joiner();
    let mut v = rows(&j, page, join);
    // a site under strain may leave the versions out for a while; when the helper
    // said why (a sign-in, say), say that instead, so the caller can act on it
    if v.is_empty() {
        let r = reason(&String::from_utf8_lossy(&err));
        return Err(if r == "The video helper cannot read this page." { "The site gave no video. Try again.".into() } else { r });
    }
    if ck.is_some() {
        // the download that follows has to sign in the same way
        for r in &mut v {
            if let Some(u) = r["url"].as_str() {
                r["url"] = json!(format!("{u}&ck=1"));
            }
        }
    }
    Ok(json!({ "helper": true, "rows": v, "join": join }))
}
/// One row for each height, then subtitles.
fn rows(j: &Value, page: &str, join: bool) -> Vec<Value> {
    let title = j["title"].as_str().unwrap_or("video").replace(['/', '\\'], " ").chars().take(100).collect::<String>();
    let none = vec![];
    let fs = j["formats"].as_array().unwrap_or(&none);
    let has = |f: &Value, k: &str| f[k].as_str().is_some_and(|c| c != "none");
    let bytes = |f: &Value| f["filesize"].as_u64().or(f["filesize_approx"].as_f64().map(|n| n as u64)).unwrap_or(0);
    let sound = fs.iter().filter(|f| has(f, "acodec") && f["vcodec"] == "none" && f["ext"] == "m4a").map(bytes).max().unwrap_or(0);
    let mut hs: Vec<(u64, u64)> = vec![];
    for f in fs.iter().filter(|f| has(f, "vcodec") && (join || has(f, "acodec"))) {
        let Some(h) = f["height"].as_u64().filter(|h| (100..10000).contains(h)) else { continue };
        let n = bytes(f);
        let n = if n == 0 || has(f, "acodec") { n } else { n + sound };
        match hs.iter_mut().find(|x| x.0 == h) {
            // the size of the MP4 one, which is the one fetched
            Some(x) => if n > 0 && (x.1 == 0 || f["ext"] == "mp4" && n > x.1) { x.1 = n },
            None => hs.push((h, n)),
        }
    }
    hs.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut v: Vec<Value> = hs
        .iter()
        .map(|(h, n)| json!({ "url": link(page, &h.to_string(), &format!("{title} {h}p.mp4"), *n), "kind": "MP4", "h": h, "size": n }))
        .collect();
    // subtitles people wrote, else the automatic ones in the spoken language
    let lang = j["language"].as_str().unwrap_or("en").split('-').next().unwrap_or("en").to_string();
    let first = |k: &str| {
        let o = j[k].as_object()?;
        o.keys().find(|x| **x == lang || **x == format!("{lang}-orig")).or_else(|| (k == "subtitles").then(|| o.keys().find(|x| *x != "live_chat" && *x != "danmaku")).flatten()).cloned()
    };
    if let Some((l, auto)) = first("subtitles").map(|l| (l, false)).or_else(|| first("automatic_captions").map(|l| (l, true))) {
        let e = if auto { " (ASR)" } else { "" };
        v.push(json!({ "url": link(page, &format!("sub-{l}"), &format!("{title} {l}.ttml"), 0), "kind": "TTML", "h": 0, "size": 0, "note": format!("{} subtitles{e}", l.trim_end_matches("-orig").to_uppercase()) }));
    }
    v.retain(|r| r["url"].as_str().is_some_and(|u| is_link(u) && parse(u).is_some()));
    v
}

pub fn folder(o: &Options, id: u64) -> PathBuf {
    o.temp.join(format!("{id}.vid"))
}
pub enum Got {
    File(PathBuf),
    Stopped,
    Failed(String),
}
/// Fetches into `dir`. `step` gets the bytes that newly arrived, all bytes so
/// far and the size of the whole, once known. Run again, it continues. A page
/// that asks for a sign-in (Instagram) is tried once more with the browser's, if allowed.
pub fn fetch(o: &Options, p: &Pick, dir: &Path, rate: u64, cancel: &AtomicBool, mut step: impl FnMut(u64, u64, Option<u64>)) -> Got {
    let borrowed = p.cookies.then(|| cookie_browser(o, &p.page)).flatten().map(|(b, _)| b);
    match fetch_with(o, p, dir, rate, cancel, &mut step, borrowed) {
        Got::Failed(e) if borrowed.is_none() && login_error(&e) => match cookie_browser(o, &p.page) {
            Some((b, label)) => match fetch_with(o, p, dir, rate, cancel, &mut step, Some(b)) {
                Got::Failed(_) => Got::Failed(format!("Instagram would not share this without a sign-in. Log in to Instagram in {label}, then try again.")),
                other => other,
            },
            None => Got::Failed(sign_in_hint(o, &p.page, e)),
        },
        other => other,
    }
}
fn fetch_with(o: &Options, p: &Pick, dir: &Path, rate: u64, cancel: &AtomicBool, step: &mut dyn FnMut(u64, u64, Option<u64>), ck: Option<&str>) -> Got {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return Got::Failed(format!("Pelican Down cannot use the temporary folder. {e}"));
    }
    let Some(mut c) = command(o, &p.page, ck) else { return Got::Failed("The video helper is not installed. Select Help, Browser add-on.".into()) };
    c.args(["--newline", "--no-mtime", "--no-part", "--continue"]).arg("-P").arg(dir).args(["-o", "v.%(ext)s"]);
    c.args(["-R", &o.retries.to_string(), "-N", &o.conns_for(&p.page).clamp(1, 16).to_string()]);
    c.args(["--progress-template", "download:Pelican Down %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s"]);
    if !p.referer.is_empty() {
        c.args(["--referer", &p.referer]);
    }
    if rate > 0 {
        c.args(["-r", &rate.to_string()]);
    }
    if let Some(l) = p.what.strip_prefix("sub-") {
        c.args(["--skip-download", "--write-subs", "--write-auto-subs", "--sub-langs", l, "--sub-format", "ttml/vtt/best"]);
    } else {
        let h = &p.what;
        if h == "0" {
            c.args(["-f", if joiner() { "bv*+ba/b" } else { "b" }, "--merge-output-format", "mp4"]);
        }
        let one = format!("b[height={h}][ext=mp4]/b[height={h}]");
        if h == "0" {
        } else if joiner() {
            c.args(["-f", &format!("bv*[height={h}][ext=mp4]+ba[ext=m4a]/bv*[height={h}]+ba/{one}/bv*[height={h}]"), "--merge-output-format", "mp4", "-S", "vcodec:h264"]);
        } else {
            c.args(["-f", &one]);
        }
    }
    let mut c = match c.args(["--", &p.page]).spawn() {
        Ok(c) => c,
        Err(e) => return Got::Failed(format!("The video helper cannot start. {e}")),
    };
    let err = listen(c.stderr.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    let out = c.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if tx.send(String::from_utf8_lossy(&l).to_string()).is_err() {
                break;
            }
        }
    });
    // picture and sound come one after the other, each counted from nothing
    let (mut before, mut last, mut whole, mut new) = (0u64, 0u64, 0u64, true);
    loop {
        if cancel.load(Ordering::Relaxed) {
            end(&mut c);
            return Got::Stopped;
        }
        let l = match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(l) => l,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        if l.starts_with("[download] Destination") {
            before += last;
            (last, new) = (0, true);
            continue;
        }
        let Some(x) = l.trim().strip_prefix("Pelican Down ") else { continue };
        let n: Vec<u64> = x.split(' ').map(|n| n.parse::<f64>().map(|f| f as u64).unwrap_or(0)).collect();
        let got = n.first().copied().unwrap_or(0);
        let total = n.iter().skip(1).copied().find(|n| *n > 0).unwrap_or(0);
        whole = whole.max(before + total).max(p.size.unwrap_or(0)).max(before + got);
        // what an earlier try left behind didn't arrive now
        step(if new && got > 4 << 20 { 0 } else { got.saturating_sub(last) }, before + got, (total > 0 || p.size.is_some()).then_some(whole));
        (last, new) = (got.max(last), false);
    }
    let ok = c.wait().is_ok_and(|s| s.success());
    if cancel.load(Ordering::Relaxed) {
        return Got::Stopped;
    }
    let why = reason(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    if !ok {
        return Got::Failed(why);
    }
    // the finished file; unjoined streams have the format's number in their name
    let mut v: Vec<(u64, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("v.")).map(|f| (f.metadata().map(|m| m.len()).unwrap_or(0), f.path())).collect();
    v.sort();
    match v.pop() {
        Some((n, f)) if n > 0 => Got::File(f),
        _ => Got::Failed("The video helper saved no file.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_links() {
        let j = json!({ "title": "A/B: c & d", "language": "en-US",
            "formats": [
                { "vcodec": "none", "acodec": "mp4a", "ext": "m4a", "filesize": 100 },
                { "vcodec": "avc1", "acodec": "none", "ext": "mp4", "height": 1080, "filesize": 1000 },
                { "vcodec": "vp9", "acodec": "none", "ext": "webm", "height": 1080, "filesize": 700 },
                { "vcodec": "avc1", "acodec": "mp4a", "ext": "mp4", "height": 360, "filesize": 300 }],
            "automatic_captions": { "en-orig": [], "de": [] } });
        let r = rows(&j, "https://a.example/watch?v=1", true);
        assert_eq!(r.len(), 3);
        assert_eq!((r[0]["h"].as_u64(), r[0]["size"].as_u64()), (Some(1080), Some(1100)));
        let p = parse(r[0]["url"].as_str().unwrap()).unwrap();
        assert_eq!((p.page.as_str(), p.what.as_str(), p.size), ("https://a.example/watch?v=1", "1080", Some(1100)));
        assert_eq!(p.name, "A B_ c & d 1080p.mp4");
        assert_eq!(parse(r[2]["url"].as_str().unwrap()).unwrap().what, "sub-en-orig");
        // without a joiner only whole files are left
        let r = rows(&j, "https://a.example/watch?v=1", false);
        assert_eq!(r[0]["h"], 360);
        for bad in ["--exec", "best", "1080+x", "sub-", "sub-a,b", "+5"] {
            assert!(parse(&format!("https://a.example/#pelican-down={bad}")).is_none(), "{bad}");
        }
        assert!(parse("https://a.example/#top").is_none());
    }
    #[test]
    fn instagram_sign_in() {
        assert!(login_error("Instagram sent an empty media response. Check if this post is accessible in your browser without being logged-in."));
        assert!(login_error("[Instagram] x: Use --cookies-from-browser or --cookies for the authentication"));
        assert!(!login_error("The site gave no video. Try again."));
        assert!(is_instagram("https://www.instagram.com/reel/abc/"));
        assert!(is_instagram("https://m.instagram.com/stories/someone/123/"));
        assert!(!is_instagram("https://example.com/instagram"));
        assert!(!is_instagram("not a url"));
        let mut o = Options::default();
        // off until the person turns it on, also for a link that says it needs the sign-in
        let (post, asks) = ("https://www.instagram.com/p/x/", "Instagram sent an empty media response.");
        assert!(!o.insta_sign_in);
        assert_eq!(cookie_browser(&o, post), None);
        assert!(sign_in_hint(&o, post, asks.into()).contains("Settings"));
        assert_eq!(sign_in_hint(&o, "https://example.com/v", asks.into()), asks);
        assert_eq!(sign_in_hint(&o, post, "No connection.".into()), "No connection.");
        o.insta_sign_in = true;
        assert_eq!(sign_in_hint(&o, post, asks.into()), asks);
        assert_eq!(cookie_browser(&o, "https://www.instagram.com/p/x/"), Some(("chrome", "Google Chrome")));
        o.browsers = vec![("Google Chrome".into(), false), ("Microsoft Edge".into(), true)];
        assert_eq!(cookie_browser(&o, "https://www.instagram.com/p/x/"), Some(("edge", "Microsoft Edge")));
        assert_eq!(cookie_browser(&o, "https://example.com/v"), None);
        assert!(parse("https://a.example/#pelican-down=1080&ck=1").unwrap().cookies);
        assert!(!parse("https://a.example/#pelican-down=1080").unwrap().cookies);
    }
    /// Reaches Instagram with this computer's helper (network; run with
    /// `cargo test -- --ignored live_instagram`).
    #[test]
    #[ignore]
    fn live_instagram() {
        let o = Options { insta_sign_in: true, ..Default::default() };
        // a public reel answers without a sign-in
        let v = look(&o, "https://www.instagram.com/reel/DaI91choaNb/").unwrap();
        assert!(v["rows"].as_array().is_some_and(|r| !r.is_empty()));
        // a post that asks for a sign-in: lists when a browser is signed in,
        // otherwise says so plainly
        match look(&o, "https://www.instagram.com/p/Dgux6iaBrB7/") {
            Ok(v) => assert!(v["rows"].as_array().is_some_and(|r| !r.is_empty())),
            Err(e) => assert!(e.contains("Instagram") && e.contains("Log in"), "{e}"),
        }
    }
}

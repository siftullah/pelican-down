//! Opening addresses (HTTP, HTTPS, FTP), video playlists and ZIP listings.
use regex::Regex;
use std::sync::LazyLock;
use crate::model::*;
use reqwest::blocking::{Client, Response};
use std::io::Read;
use std::time::Duration;

#[derive(Clone, Default)]
pub struct Req {
    pub url: String,
    pub referer: String,
    pub cookies: String,
    pub user_agent: String,
    pub user: String,
    pub pass: String,
    pub ftp_active: bool,
}
impl Req {
    pub fn from_item(i: &Item, o: &Options) -> Req {
        let mut r = Req {
            url: i.url.clone(),
            referer: i.referer.clone(),
            cookies: i.cookies.0.clone(),
            user_agent: if i.user_agent.is_empty() { o.user_agent.clone() } else { i.user_agent.clone() },
            user: i.user.clone(),
            pass: i.pass.0.clone(),
            ftp_active: !o.ftp_pasv,
        };
        if r.user.is_empty() {
            if let Some(l) = o.login_for(&i.url) {
                r.user = l.user.clone();
                r.pass = l.pass.0.clone();
            }
        }
        r
    }
}

pub struct Opened {
    pub body: Box<dyn Read + Send>,
    pub size: Option<u64>,
    pub ranged: bool,
    pub etag: String,
    pub modified: String,
    pub name: Option<String>,
    pub ctype: String,
}

#[derive(Debug)]
pub enum NetErr {
    /// The file changed on the server, or it ignores resume requests.
    Changed,
    /// Asking again won't help (not found, forbidden...).
    Fatal(String),
    Retry(String),
    /// A video whose parts only the helper can join.
    Helper,
}
impl NetErr {
    pub fn text(&self) -> String {
        match self {
            NetErr::Changed => "The file changed on the server.".into(),
            NetErr::Helper => "This video needs the video helper. Select Help, Browser add-on.".into(),
            NetErr::Fatal(s) | NetErr::Retry(s) => s.clone(),
        }
    }
}

pub fn client(o: &Options) -> Result<Client, String> {
    builder(o)?.build().map_err(|e| e.to_string())
}
/// For the video helper's own files: https only, redirects included. Without
/// `follow`, a redirect comes back as the answer.
pub fn helper_client(o: &Options, follow: bool) -> Result<Client, String> {
    let r = if follow { reqwest::redirect::Policy::limited(10) } else { reqwest::redirect::Policy::none() };
    builder(o)?.https_only(true).redirect(r).build().map_err(|e| e.to_string())
}
fn builder(o: &Options) -> Result<reqwest::blocking::ClientBuilder, String> {
    let mut b = Client::builder()
        .timeout(Duration::from_secs(o.timeout.max(5)))
        .connect_timeout(Duration::from_secs(o.timeout.max(5)))
        // separate connections, not one shared HTTP/2 connection
        .http1_only()
        .redirect(reqwest::redirect::Policy::limited(15));
    match o.proxy {
        ProxyMode::None => b = b.no_proxy(),
        ProxyMode::System => {
            let w = crate::platform::windows_proxy();
            if w.on() {
                b = b.no_proxy().proxy(reqwest::Proxy::custom(move |u| w.pick(u.as_str()).and_then(|p| url::Url::parse(&p).ok())));
            }
        }
        ProxyMode::Manual => {
            let mut u = url::Url::parse(&format!("{}://{}:{}", o.proxy_type, o.proxy_host, o.proxy_port)).map_err(|e| format!("Proxy: {e}"))?;
            if !o.proxy_user.is_empty() {
                let _ = u.set_username(&o.proxy_user);
                let _ = u.set_password(Some(&o.proxy_pass.0));
            }
            let skip = || reqwest::NoProxy::from_string(&o.proxy_skip);
            b = b.no_proxy();
            if o.proxy_http {
                b = b.proxy(reqwest::Proxy::http(u.as_str()).map_err(|e| format!("Proxy: {e}"))?.no_proxy(skip()));
            }
            if o.proxy_https {
                b = b.proxy(reqwest::Proxy::https(u.as_str()).map_err(|e| format!("Proxy: {e}"))?.no_proxy(skip()));
            }
        }
        ProxyMode::Script => {
            let s = o.proxy_script.trim().to_string();
            b = b.no_proxy().proxy(reqwest::Proxy::custom(move |u| crate::platform::script_proxy(&s, u.as_str()).and_then(|p| url::Url::parse(&p).ok())));
        }
    }
    Ok(b)
}

fn get(c: &Client, r: &Req, url: &str) -> reqwest::blocking::RequestBuilder {
    let mut q = c.get(url).header("User-Agent", &r.user_agent).header("Accept", "*/*").header("Accept-Encoding", "identity");
    if !r.referer.is_empty() {
        q = q.header("Referer", &r.referer);
    }
    // sign-in details only go to the site they belong to
    if host_of(url) == host_of(&r.url) {
        if !r.cookies.is_empty() {
            q = q.header("Cookie", &r.cookies);
        }
        if !r.user.is_empty() {
            q = q.basic_auth(&r.user, Some(&r.pass));
        }
    }
    q
}
fn send(q: reqwest::blocking::RequestBuilder) -> Result<Response, NetErr> {
    let resp = q.send().map_err(|e| {
        let why = std::error::Error::source(&e).map(|s| s.to_string()).unwrap_or_default();
        NetErr::Retry(if e.is_timeout() { "The server did not answer in time.".into() } else { format!("Pelican Down cannot connect. {why}") })
    })?;
    let s = resp.status();
    if s.is_success() {
        return Ok(resp);
    }
    let msg = match s.as_u16() {
        401 | 407 => "The site needs a user name and a password.".to_string(),
        403 => "The site refused access (403).".into(),
        404 | 410 => "The file is not on the server.".into(),
        416 => return Err(NetErr::Changed),
        n => format!("The server gave error {n}."),
    };
    Err(if s.is_server_error() || s.as_u16() == 429 || s.as_u16() == 408 { NetErr::Retry(msg) } else { NetErr::Fatal(msg) })
}
fn head(r: &Response, n: &str) -> String {
    r.headers().get(n).map(|v| String::from_utf8_lossy(v.as_bytes()).to_string()).unwrap_or_default()
}

/// Opens `url` at byte `from` (up to `to`, exclusive). `check` is the ETag or date seen before.
pub fn open(c: &Client, r: &Req, from: u64, to: Option<u64>, check: &str) -> Result<Opened, NetErr> {
    if r.url.starts_with("ftp://") {
        return open_ftp(r, from);
    }
    let end = to.map(|t| (t - 1).to_string()).unwrap_or_default();
    let mut q = get(c, r, &r.url).header("Range", format!("bytes={from}-{end}"));
    if from > 0 && !check.is_empty() {
        q = q.header("If-Range", check);
    }
    let resp = match send(q) {
        // an empty file can't satisfy any range
        Err(NetErr::Changed) if from == 0 => send(get(c, r, &r.url))?,
        x => x?,
    };
    let ranged = resp.status().as_u16() == 206;
    if from > 0 && !ranged {
        return Err(NetErr::Changed);
    }
    let cr = head(&resp, "content-range");
    let mut size = resp.content_length();
    if ranged {
        let (span, total) = cr.trim_start_matches("bytes").trim().split_once('/').unwrap_or(("", ""));
        if span.split('-').next().and_then(|s| s.parse::<u64>().ok()) != Some(from) {
            return Err(NetErr::Changed);
        }
        size = total.parse().ok();
    } else if resp.headers().contains_key("transfer-encoding") || resp.headers().contains_key("content-encoding") {
        size = None;
    }
    let et = head(&resp, "etag");
    let mut name = disposition_name(&head(&resp, "content-disposition"));
    let ctype = head(&resp, "content-type");
    if name.is_none() {
        let n = name_from_url(resp.url().as_str());
        name = Some(fix_ext(n, &ctype));
    }
    Ok(Opened {
        size,
        ranged: ranged && size.is_some(),
        etag: if et.starts_with("W/") { String::new() } else { et },
        modified: head(&resp, "last-modified"),
        name,
        ctype,
        body: Box::new(resp),
    })
}

/// A page-like address that serves a known file type gets that type's ending.
fn fix_ext(n: String, ctype: &str) -> String {
    let t = ctype.split(';').next().unwrap_or("").trim().to_lowercase();
    let e = match t.as_str() {
        "application/zip" => "zip",
        "application/pdf" => "pdf",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "audio/mpeg" => "mp3",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "application/vnd.apple.mpegurl" | "application/x-mpegurl" => "m3u8",
        _ => return n,
    };
    let have = ext_of(&n);
    if have.is_empty() || matches!(have.as_str(), "html" | "php" | "asp" | "aspx") {
        let stem = n.rsplit_once('.').map(|x| x.0).unwrap_or(&n);
        format!("{stem}.{e}")
    } else {
        n
    }
}

pub fn disposition_name(h: &str) -> Option<String> {
    static LONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)filename\*\s*=\s*(?:utf-8|iso-8859-1)''([^;]+)"#).unwrap());
    static SHORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)filename\s*=\s*(?:"([^"]+)"|([^;]+))"#).unwrap());
    if let Some(c) = LONG.captures(h) {
        let d = percent_encoding::percent_decode_str(c[1].trim().trim_matches('"')).decode_utf8_lossy().to_string();
        return Some(clean_name(&d));
    }
    let c = SHORT.captures(h)?;
    let raw = c.get(1).or(c.get(2))?.as_str().trim();
    Some(clean_name(&percent_encoding::percent_decode_str(raw).decode_utf8_lossy()))
}

struct FtpBody<D> {
    _ctl: suppaftp::FtpStream,
    data: D,
}
impl<D: Read> Read for FtpBody<D> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.data.read(b)
    }
}
fn open_ftp(r: &Req, from: u64) -> Result<Opened, NetErr> {
    use std::net::ToSocketAddrs;
    let e = |e: suppaftp::FtpError| NetErr::Retry(format!("FTP: {e}"));
    let u = url::Url::parse(&r.url).map_err(|e| NetErr::Fatal(e.to_string()))?;
    let host = u.host_str().unwrap_or("").trim_matches(|c| "[]".contains(c));
    let all: Vec<_> = (host, u.port().unwrap_or(21)).to_socket_addrs().map(Iterator::collect).unwrap_or_default();
    // a name can have several addresses, and not all may answer
    let mut f = None;
    let mut why = NetErr::Retry("Pelican Down cannot find the server.".into());
    for a in all {
        match suppaftp::FtpStream::connect_timeout(a, Duration::from_secs(if a.is_ipv6() { 10 } else { 30 })) {
            Ok(x) => {
                f = Some((x, a.is_ipv6()));
                break;
            }
            Err(x) => why = e(x),
        }
    }
    let Some((mut f, v6)) = f else { return Err(why) };
    let _ = f.get_ref().set_read_timeout(Some(Duration::from_secs(30)));
    let dec = |s: &str| percent_encoding::percent_decode_str(s).decode_utf8_lossy().to_string();
    let (user, pass) = if !r.user.is_empty() {
        (r.user.clone(), r.pass.clone())
    } else if !u.username().is_empty() {
        (dec(u.username()), dec(u.password().unwrap_or("")))
    } else {
        ("anonymous".into(), "guest@example.com".into())
    };
    let path = dec(u.path());
    if [&path, &user, &pass].iter().any(|s| s.contains(['\r', '\n'])) {
        return Err(NetErr::Fatal("The address is not correct.".into()));
    }
    // a server behind a router may give an address of its own network
    f.set_passive_nat_workaround(true);
    if r.ftp_active {
        f.set_mode(suppaftp::Mode::Active);
    } else if v6 {
        f.set_mode(suppaftp::Mode::ExtendedPassive);
    }
    f.login(user, pass).map_err(|e| match e {
        // a wrong name or password; anything else may pass
        suppaftp::FtpError::UnexpectedResponse(x) if x.status.code() == 530 => NetErr::Fatal("The FTP sign-in failed. Check the user name and password.".into()),
        e => NetErr::Retry(format!("The FTP sign-in failed. {e}")),
    })?;
    f.transfer_type(suppaftp::types::FileType::Binary).map_err(e)?;
    let size = f.size(&path).ok().map(|n| n as u64);
    let can = f.resume_transfer(from as usize).is_ok();
    if from > 0 && !can {
        return Err(NetErr::Changed);
    }
    let data = f.retr_as_stream(&path).map_err(|x| match x {
        suppaftp::FtpError::UnexpectedResponse(m) if m.status.code() == 550 => NetErr::Fatal("The file is not on the server.".into()),
        x => e(x),
    })?;
    let _ = data.get_ref().set_read_timeout(Some(Duration::from_secs(30)));
    Ok(Opened {
        body: Box::new(FtpBody { _ctl: f, data }),
        size,
        ranged: can && size.is_some(),
        etag: String::new(),
        modified: String::new(),
        name: Some(name_from_url(&r.url)),
        ctype: String::new(),
    })
}

pub fn fetch(c: &Client, r: &Req, url: &str, cap: u64) -> Result<(Vec<u8>, String, String), NetErr> {
    let resp = send(get(c, r, url))?;
    let t = head(&resp, "content-type");
    let fin = resp.url().to_string();
    let mut v = vec![];
    resp.take(cap).read_to_end(&mut v).map_err(|e| NetErr::Retry(e.to_string()))?;
    Ok((v, t, fin))
}

pub fn is_hls(url: &str, ctype: &str) -> bool {
    let p = url::Url::parse(url).map(|u| u.path().to_lowercase()).unwrap_or_default();
    p.ends_with(".m3u8") || ctype.to_lowercase().contains("mpegurl")
}

/// A list only the video helper understands.
pub fn is_dash(url: &str, ctype: &str) -> bool {
    let p = url::Url::parse(url).map(|u| u.path().to_lowercase()).unwrap_or_default();
    p.ends_with(".mpd") || ctype.to_lowercase().contains("dash+xml")
}

/// The pieces of a video playlist, best quality first choice. `true` = MP4 pieces.
pub fn hls_parts(c: &Client, r: &Req) -> Result<(Vec<String>, bool), NetErr> {
    let mut url = r.url.clone();
    for _ in 0..3 {
        let (b, _, base) = fetch(c, r, &url, 8 << 20)?;
        match parse_hls(&String::from_utf8_lossy(&b), &base).map_err(NetErr::Fatal)? {
            Hls::Master(u) => url = u,
            Hls::Split => return Err(NetErr::Helper),
            Hls::Media(p, mp4) => return Ok((p, mp4)),
        }
    }
    Err(NetErr::Fatal("Pelican Down cannot read the video list.".into()))
}
#[derive(Debug, PartialEq)]
pub enum Hls {
    Master(String),
    /// Picture and sound apart, or parts of one big file.
    Split,
    Media(Vec<String>, bool),
}
pub fn parse_hls(text: &str, base: &str) -> Result<Hls, String> {
    let base = url::Url::parse(base).map_err(|e| e.to_string())?;
    let abs = |s: &str| base.join(s.trim()).map(|u| u.to_string()).map_err(|e| e.to_string());
    if !text.trim_start().trim_start_matches('\u{feff}').starts_with("#EXTM3U") {
        return Err("This is not a video list.".into());
    }
    static BAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[:,]BANDWIDTH=(\d+)").unwrap());
    static URI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"URI="([^"]+)""#).unwrap());
    static GROUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"GROUP-ID="([^"]+)""#).unwrap());
    static AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[:,]AUDIO="([^"]+)""#).unwrap());
    let (mut sounds, mut split) = (vec![], false);
    let mut best: Option<(u64, String, Option<String>)> = None;
    let mut pending: Option<(u64, Option<String>)> = None;
    let (mut parts, mut mp4) = (vec![], false);
    for l in text.lines().map(str::trim) {
        if l.starts_with("#EXT-X-STREAM-INF") {
            pending = Some((BAND.captures(l).and_then(|c| c[1].parse().ok()).unwrap_or(0), AUDIO.captures(l).map(|c| c[1].to_string())));
        } else if l.starts_with("#EXT-X-MEDIA:") && l.contains("TYPE=AUDIO") && URI.is_match(l) {
            sounds.extend(GROUP.captures(l).map(|c| c[1].to_string()));
        } else if l.starts_with("#EXT-X-KEY") && !l.contains("METHOD=NONE") {
            return Err("This video is protected. Pelican Down cannot save it.".into());
        } else if l.starts_with("#EXT-X-BYTERANGE") {
            split = true;
        } else if l.starts_with("#EXT-X-MAP") {
            split |= l.contains("BYTERANGE");
            if let Some(c) = URI.captures(l) {
                mp4 = true;
                parts.push(abs(&c[1])?);
            }
        } else if !l.is_empty() && !l.starts_with('#') {
            match pending.take() {
                Some((b, sound)) => {
                    if best.as_ref().map(|x| b > x.0).unwrap_or(true) {
                        best = Some((b, abs(l)?, sound));
                    }
                }
                None => parts.push(abs(l)?),
            }
        }
    }
    if let Some((_, u, sound)) = best {
        return Ok(if sound.is_some_and(|s| sounds.contains(&s)) { Hls::Split } else { Hls::Master(u) });
    }
    if !text.contains("#EXT-X-ENDLIST") {
        return Err("Pelican Down cannot save live video.".into());
    }
    if parts.is_empty() {
        return Err("The video list is empty.".into());
    }
    Ok(if split { Hls::Split } else { Hls::Media(parts, mp4) })
}

/// Lists a ZIP on the server by reading only its end.
pub fn zip_list(c: &Client, r: &Req) -> Result<Vec<(String, u64)>, String> {
    let o = open(c, r, 0, Some(1), "").map_err(|e| e.text())?;
    let size = o.size.filter(|_| o.ranged).ok_or("The server cannot show the contents of this file.")?;
    drop(o);
    let from = size.saturating_sub(4 << 20);
    let mut v = vec![];
    open(c, r, from, Some(size), "").map_err(|e| e.text())?.body.take(size - from).read_to_end(&mut v).map_err(|e| e.to_string())?;
    parse_zip(&v, from)
}
pub fn parse_zip(v: &[u8], base: u64) -> Result<Vec<(String, u64)>, String> {
    let u16_ = |i: usize| v.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_ = |i: usize| v.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u64);
    let end = v.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("This is not a ZIP file.")?;
    let cd = u32_(end + 16).ok_or("The ZIP file is damaged.")?;
    let mut i = cd.checked_sub(base).ok_or("The ZIP list is too long.")? as usize;
    let mut out = vec![];
    while v.get(i..i + 4) == Some(b"PK\x01\x02") {
        let (Some(n), Some(x), Some(k), Some(s)) = (u16_(i + 28), u16_(i + 30), u16_(i + 32), u32_(i + 24)) else { break };
        let Some(name) = v.get(i + 46..i + 46 + n) else { break };
        out.push((String::from_utf8_lossy(name).to_string(), s));
        i += 46 + n + x + k;
    }
    Ok(out)
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod servers;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disposition() {
        assert_eq!(disposition_name("attachment; filename=\"a b.zip\"").unwrap(), "a b.zip");
        assert_eq!(disposition_name("attachment; filename*=UTF-8''%e2%82%ac.pdf; filename=x").unwrap(), "€.pdf");
        assert_eq!(disposition_name("attachment; filename=\"..\\..\\x.exe\"").unwrap(), "x.exe");
        assert!(disposition_name("inline").is_none());
    }
    #[test]
    fn playlists() {
        let m = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=10\nlo.m3u8\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=1,BANDWIDTH=99\nhi.m3u8";
        assert_eq!(parse_hls(m, "http://a/b/x.m3u8").unwrap(), Hls::Master("http://a/b/hi.m3u8".into()));
        let p = "#EXTM3U\n#EXTINF:4,\n1.ts\n#EXTINF:4,\n2.ts\n#EXT-X-ENDLIST";
        assert_eq!(parse_hls(p, "http://a/x.m3u8").unwrap(), Hls::Media(vec!["http://a/1.ts".into(), "http://a/2.ts".into()], false));
        let apart = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",URI=\"s.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=9,AUDIO=\"a\"\nv.m3u8";
        assert_eq!(parse_hls(apart, "http://a/x").unwrap(), Hls::Split);
        assert_eq!(parse_hls(&apart.replace(",URI=\"s.m3u8\"", ""), "http://a/x").unwrap(), Hls::Master("http://a/v.m3u8".into()));
        assert!(parse_hls("#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n1.ts\n#EXT-X-ENDLIST", "http://a/x").is_err());
    }
}

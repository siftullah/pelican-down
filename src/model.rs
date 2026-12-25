//! Saved data: downloads, queues, options.
use crate::platform;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::{Path, PathBuf};

/// A password, encrypted for the signed-in Windows user when saved.
#[derive(Clone, Default, PartialEq)]
pub struct Secret(pub String);
impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&platform::protect(&self.0))
    }
}
impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Secret(platform::unprotect(&String::deserialize(d)?)))
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Status {
    Paused,
    Running,
    Complete,
    Error,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seg {
    pub start: u64,
    pub pos: u64,
    pub end: u64,
    #[serde(skip)]
    pub busy: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: u64,
    pub url: String,
    pub referer: String,
    pub cookies: Secret,
    pub user_agent: String,
    pub user: String,
    pub pass: Secret,
    pub name: String,
    pub auto_name: bool,
    pub dir: PathBuf,
    pub category: String,
    pub desc: String,
    pub queue: Option<String>,
    pub size: Option<u64>,
    pub done: u64,
    pub resumable: bool,
    pub etag: String,
    pub modified: String,
    pub status: Status,
    pub error: String,
    pub segs: Vec<Seg>,
    pub added: i64,
    pub last_try: i64,
    pub tries: u32,
    pub limit_kb: u64,
    pub show_window: bool,
    pub shutdown_after: bool,
    pub exit_after: bool,
    pub hls_index: usize,
}
impl Default for Item {
    fn default() -> Self {
        Item {
            id: 0, url: String::new(), referer: String::new(), cookies: Secret::default(), user_agent: String::new(),
            user: String::new(), pass: Secret::default(), name: String::new(), auto_name: false, dir: PathBuf::new(),
            category: "General".into(), desc: String::new(), queue: None, size: None, done: 0, resumable: false,
            etag: String::new(), modified: String::new(), status: Status::Paused, error: String::new(), segs: vec![],
            added: 0, last_try: 0, tries: 0, limit_kb: 0, show_window: false, shutdown_after: false, exit_after: false,
            hls_index: 0,
        }
    }
}
impl Item {
    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.name)
    }
    pub fn reset(&mut self) {
        self.segs.clear();
        self.done = 0;
        self.size = None;
        self.error.clear();
        self.hls_index = 0;
        self.etag.clear();
        self.modified.clear();
        self.status = Status::Paused;
    }
    /// True when a word (in small letters) is in what the list can be searched by.
    pub fn holds(&self, word: &str) -> bool {
        [&self.name, &self.url, &self.desc].iter().any(|t| t.to_lowercase().contains(word))
    }
    pub fn percent(&self) -> Option<f32> {
        self.size.filter(|s| *s > 0).map(|s| self.done as f32 / s as f32)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Queue {
    pub name: String,
    pub max_active: usize,
    pub sched: bool,
    pub start_on: bool,
    pub start: String,
    pub stop_on: bool,
    pub stop: String,
    pub daily: bool,
    pub days: [bool; 7],
    pub once: String,
    pub repeat_on: bool,
    pub repeat_hours: u32,
    pub sync: bool,
    pub retries: u32,
    pub open_file: String,
    pub hangup: bool,
    pub exit: bool,
    pub shutdown: bool,
    #[serde(skip)]
    pub running: bool,
    #[serde(skip)]
    pub last_run: i64,
    #[serde(skip)]
    pub last_minute: i64,
}
impl Default for Queue {
    fn default() -> Self {
        Queue {
            name: String::new(), max_active: 4, sched: false, start_on: false, start: "23:00".into(), stop_on: false,
            stop: "07:30".into(), daily: true, days: [true; 7], once: chrono::Local::now().format("%Y-%m-%d").to_string(),
            repeat_on: false, repeat_hours: 2, sync: false, retries: 10, open_file: String::new(), hangup: false,
            exit: false, shutdown: false, running: false, last_run: 0, last_minute: 0,
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    pub exts: String,
    pub sites: String,
    pub dir: PathBuf,
    #[serde(default)]
    pub remember: bool,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Login {
    pub site: String,
    pub user: String,
    pub pass: Secret,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ProxyMode {
    None,
    System,
    Manual,
    Script,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub run_at_startup: bool,
    pub browser_capture: bool,
    pub clipboard: bool,
    pub close_to_tray: bool,
    pub auto_exts: String,
    pub skip_sites: String,
    pub max_conn: usize,
    pub conn_exceptions: String,
    pub quota_on: bool,
    pub quota_mb: u64,
    pub quota_hours: u64,
    pub temp: PathBuf,
    pub show_info: bool,
    pub show_progress: bool,
    pub progress_minimized: bool,
    pub show_complete: bool,
    pub server_time: bool,
    pub duplicate: u8,
    pub timeout: u64,
    pub retries: u32,
    pub virus_exe: String,
    pub virus_args: String,
    pub virus_exts: String,
    pub user_agent: String,
    pub proxy: ProxyMode,
    pub proxy_type: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub proxy_user: String,
    pub proxy_pass: Secret,
    pub proxy_skip: String,
    pub logins: Vec<Login>,
    pub dial_entry: String,
    pub dial_user: String,
    pub dial_pass: Secret,
    pub sound_done: String,
    pub sound_done_on: bool,
    pub sound_fail: String,
    pub sound_fail_on: bool,
    pub sound_queue: String,
    pub sound_queue_on: bool,
    pub speed_on: bool,
    pub speed_kb: u64,
    pub dark: bool,
    /// 0 = like the system, 1 = light, 2 = dark.
    pub theme: u8,
    pub font: f32,
    /// Which text size scale `font` is on: 0 the first one (11, 12, 14, 16), 1 version 1.4.2's
    /// (13, 14, 15, 17), 2 today's (12, 13, 14, 16). Lists saved before have no value: 0.
    #[serde(default)]
    pub font_scale: u8,
    pub cols: [bool; 8],
    pub browsers: Vec<(String, bool)>,
    pub prevent_key: String,
    pub force_key: String,
    pub link_menu: bool,
    pub panels: bool,
    /// Look up a playing video's versions before the bar is clicked.
    pub video_ready: bool,
    /// Seconds a video plays before its versions are read; 0 = as soon as the video is found.
    pub video_ready_after: u32,
    /// Let the video helper read the browser's cookies when an Instagram post asks for a sign-in.
    pub insta_sign_in: bool,
    pub helper_auto: bool,
    /// Look for a newer Pelican Down at the start and twice a day.
    pub update_check: bool,
    /// A version the person chose to skip: it isn't offered again (a later one is).
    pub update_skip: String,
    pub history: Vec<String>,
    pub skip_addrs: String,
    pub quota_warn: bool,
    pub queue_panel: bool,
    pub ignore_modified: bool,
    pub dup_link: u8,
    pub proxy_retry: bool,
    pub proxy_script: String,
    pub proxy_http: bool,
    pub proxy_https: bool,
    pub ftp_pasv: bool,
    pub dial_on: bool,
    pub dial_save: bool,
    pub redial: u32,
    pub redial_wait: u64,
    pub sound_start: String,
    pub sound_start_on: bool,
    pub big_toolbar: bool,
    pub show_categories: bool,
    pub drop_target: bool,
    pub simple: bool,
    pub details: bool,
    pub categories: Vec<Category>,
}
impl Default for Options {
    fn default() -> Self {
        let d = downloads_dir();
        let c = |n: &str, e: &str| Category { name: n.into(), exts: e.into(), sites: String::new(), dir: d.join(n), remember: false };
        Options {
            run_at_startup: false, browser_capture: true, clipboard: false, close_to_tray: true,
            auto_exts: "3GP 7Z AAC ACE AIF APK ARJ ASF AVI BIN BZ2 EXE GZ GZIP IMG ISO LZH M4A M4V MKV MOV MP3 MP4 MPA MPE MPEG MPG MSI MSU OGG OGV PDF PLJ PPS PPT QT R0* R1* RA RAR RM RMVB SEA SIT SITX TAR TIF TIFF WAV WMA WMV Z ZIP".into(),
            skip_sites: "*.update.microsoft.com download.windowsupdate.com *.download.windowsupdate.com siteseal.thawte.com ecom.cimetz.com *.voice2page.com".into(), max_conn: 8, conn_exceptions: String::new(), quota_on: false, quota_mb: 200,
            quota_hours: 5, temp: platform::data_dir().join("temp"), show_info: true, show_progress: true,
            progress_minimized: false, show_complete: true, server_time: false, duplicate: 0,
            timeout: 30, retries: 20, virus_exe: String::new(), virus_args: String::new(),
            virus_exts: "exe zip rar 7z msi doc docx".into(),
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36".into(),
            proxy: ProxyMode::System, proxy_type: "http".into(), proxy_host: String::new(), proxy_port: 8080,
            proxy_user: String::new(), proxy_pass: Secret::default(), proxy_skip: "localhost,127.0.0.1".into(),
            logins: vec![], dial_entry: String::new(), dial_user: String::new(), dial_pass: Secret::default(),
            sound_done: String::new(), sound_done_on: false, sound_fail: String::new(), sound_fail_on: false,
            sound_queue: String::new(), sound_queue_on: false, speed_on: false, speed_kb: 512, dark: true, theme: 0, font: 13.0, font_scale: 2, cols: [true; 8],
            browsers: ["Google Chrome", "Microsoft Edge", "Opera", "Other Chromium browsers"].iter().map(|b| (b.to_string(), true)).collect(),
            prevent_key: "Alt".into(), force_key: "Ctrl".into(), link_menu: true, panels: true, video_ready: true, video_ready_after: 0, insta_sign_in: false, helper_auto: true, update_check: true, update_skip: String::new(), history: vec![], skip_addrs: String::new(), quota_warn: true, queue_panel: true, ignore_modified: false,
            dup_link: 0, proxy_retry: true, proxy_script: String::new(), proxy_http: true, proxy_https: true, ftp_pasv: true,
            dial_on: false, dial_save: false, redial: 1, redial_wait: 30, sound_start: String::new(), sound_start_on: false,
            big_toolbar: true, show_categories: true, drop_target: false, simple: false, details: true,
            categories: vec![
                c("Compressed", "zip rar r0* r1* arj gz sit sitx sea ace bz2 7z"),
                c("Documents", "doc pdf ppt pps docx pptx"),
                c("Music", "mp3 wav wma mpa ram ra aac aif m4a tsa"),
                c("Programs", "exe msi"),
                c("Video", "avi mpg mpe mpeg asf wmv mov qt rm mp4 flv m4v webm ogv ogg mkv ts tsv m3u8"),
                Category { name: "General".into(), exts: String::new(), sites: String::new(), dir: d, remember: false },
            ],
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GrabProject {
    pub name: String,
    pub start: String,
    pub depth: u32,
    pub external: bool,
    pub exts: String,
    pub exclude: String,
    pub include_path: String,
    pub dir: PathBuf,
    pub by_category: bool,
    pub max_pages: usize,
    pub cookies: Secret,
    pub logout: String,
    pub user: String,
    pub pass: Secret,
    pub found: Vec<Found>,
}
impl Default for GrabProject {
    fn default() -> Self {
        GrabProject {
            name: "Project 1".into(), start: String::new(), depth: 2, external: false,
            exts: "jpg jpeg png gif webp".into(), exclude: String::new(), include_path: String::new(),
            dir: downloads_dir().join("Sites"), by_category: false, max_pages: 200, cookies: Secret::default(), logout: "logout signout".into(), user: String::new(),
            pass: Secret::default(), found: vec![],
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Found {
    pub url: String,
    pub page: String,
    pub pick: bool,
}

pub const MAIN: &str = "Main queue";
pub const SYNC: &str = "Sync queue";

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub items: Vec<Item>,
    pub queues: Vec<Queue>,
    pub options: Options,
    pub grabs: Vec<GrabProject>,
    pub next_id: u64,
    pub quota_from: i64,
    pub quota_used: u64,
}
impl Default for State {
    fn default() -> Self {
        State {
            items: vec![],
            queues: vec![
                Queue { name: MAIN.into(), ..Default::default() },
                Queue { name: SYNC.into(), sync: true, ..Default::default() },
            ],
            options: Options::default(), grabs: vec![], next_id: 1, quota_from: 0, quota_used: 0,
        }
    }
}

impl State {
    pub fn load(p: &Path) -> State {
        let Ok(text) = std::fs::read_to_string(p) else { return State::default() };
        match serde_json::from_str::<State>(&text) {
            Ok(mut s) => {
                for i in &mut s.items {
                    if i.status == Status::Running {
                        i.status = Status::Paused;
                    }
                }
                s.short_names();
                // the text sizes moved to a new scale: each earlier choice (Small, Normal, Large,
                // Extra large) becomes the same choice on today's scale (12, 13, 14, 16)
                if s.options.font_scale < 2 {
                    let f = s.options.font;
                    let k = if s.options.font_scale == 0 { [11.0, 12.0, 14.0, 16.0] } else { [13.0, 14.0, 15.0, 17.0] }
                        .iter()
                        .enumerate()
                        .min_by(|a, b| (a.1 - f).abs().total_cmp(&(b.1 - f).abs()))
                        .map_or(1, |(k, _)| k);
                    s.options.font = [12.0, 13.0, 14.0, 16.0][k];
                    s.options.font_scale = 2;
                }
                s
            }
            Err(_) => {
                // keep the unreadable list aside instead of overwriting it
                let _ = std::fs::rename(p, p.with_extension("broken.json"));
                State::default()
            }
        }
    }
    /// The first two queues had longer names before.
    fn short_names(&mut self) {
        for (old, new) in [("Main download queue", MAIN), ("Synchronization queue", SYNC)] {
            if self.queues.iter().any(|q| q.name == new) {
                continue;
            }
            for q in self.queues.iter_mut().filter(|q| q.name == old) {
                q.name = new.into();
            }
            for i in self.items.iter_mut().filter(|i| i.queue.as_deref() == Some(old)) {
                i.queue = Some(new.into());
            }
        }
    }
    pub fn item(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }
    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
}

impl Options {
    pub fn category_for(&self, name: &str, url: &str) -> String {
        let host = host_of(url);
        for c in &self.categories {
            let sites_ok = c.sites.trim().is_empty() || c.sites.split_whitespace().any(|s| site_matches(s, &host));
            if sites_ok && ext_in(name, &c.exts) {
                return c.name.clone();
            }
        }
        "General".into()
    }
    pub fn dir_for(&self, cat: &str) -> PathBuf {
        self.categories.iter().find(|c| c.name == cat).map(|c| c.dir.clone()).unwrap_or_else(downloads_dir)
    }
    pub fn login_for(&self, url: &str) -> Option<&Login> {
        let h = host_of(url);
        self.logins.iter().find(|l| site_matches(&l.site, &h))
    }
    pub fn conns_for(&self, url: &str) -> usize {
        let h = host_of(url);
        for line in self.conn_exceptions.lines() {
            let mut p = line.split_whitespace();
            if let (Some(s), Some(n)) = (p.next(), p.next()) {
                if site_matches(s, &h) {
                    if let Ok(n) = n.parse::<usize>() {
                        return n.clamp(1, 32);
                    }
                }
            }
        }
        self.max_conn.clamp(1, 32)
    }
}

pub fn host_of(u: &str) -> String {
    url::Url::parse(u).ok().and_then(|u| u.host_str().map(|s| s.to_lowercase())).unwrap_or_default()
}
/// `example.com` and `*.example.com` both cover the site and its sub-domains.
pub fn site_matches(pattern: &str, host: &str) -> bool {
    let p = pattern.trim().trim_start_matches("http://").trim_start_matches("https://");
    let p = p.trim_start_matches("*.").split('/').next().unwrap_or("").to_lowercase();
    !p.is_empty() && (host == p || host.ends_with(&format!(".{p}")))
}
pub fn ext_of(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default()
}
pub fn ext_in(name: &str, list: &str) -> bool {
    let e = ext_of(name);
    !e.is_empty()
        && list.split_whitespace().any(|x| {
            let x = x.to_lowercase();
            match x.strip_suffix('*') {
                Some(p) => e.starts_with(p) && e.len() == p.len() + 1,
                None => x == e,
            }
        })
}
/// True when an address matches one of the lines; `*` stands for anything.
pub fn addr_in(url: &str, list: &str) -> bool {
    let url = url.to_lowercase();
    list.lines().map(str::trim).filter(|l| !l.is_empty()).any(|l| wild(&l.to_lowercase(), &url))
}
fn wild(pattern: &str, text: &str) -> bool {
    let Some((first, rest)) = pattern.split_once('*') else { return pattern == text };
    let Some(mut left) = text.strip_prefix(first) else { return false };
    let mut parts = rest.split('*').peekable();
    while let Some(p) = parts.next() {
        if parts.peek().is_none() {
            return left.ends_with(p);
        }
        match left.find(p) {
            Some(k) => left = &left[k + p.len()..],
            None => return false,
        }
    }
    true
}
pub fn downloads_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join("Downloads")
}
pub fn now() -> i64 {
    chrono::Local::now().timestamp()
}
pub fn is_link(s: &str) -> bool {
    let s = s.trim();
    (s.starts_with("http://") || s.starts_with("https://") || s.starts_with("ftp://"))
        && !s.contains(char::is_whitespace)
        && url::Url::parse(s).is_ok()
}
pub fn clean_name(s: &str) -> String {
    // last path component only, no characters or device names Windows refuses
    let s = s.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = s.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let mut s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.chars().count() > 180 {
        let e = ext_of(&s);
        s = s.chars().take(160).collect::<String>() + if e.is_empty() { "" } else { "." } + &e.chars().take(12).collect::<String>();
    }
    let stem = s.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if s.is_empty() {
        "download".into()
    } else if reserved {
        format!("_{s}")
    } else {
        s
    }
}
pub fn name_from_url(u: &str) -> String {
    if let Some(p) = crate::video::parse(u) {
        return p.name;
    }
    let last = url::Url::parse(u).ok().and_then(|u| u.path_segments().and_then(|mut s| s.next_back().map(String::from))).unwrap_or_default();
    let dec = percent_encoding::percent_decode_str(&last).decode_utf8_lossy().to_string();
    let n = clean_name(&dec);
    if n == "download" { "index.html".into() } else { n }
}
pub fn fmt_size(n: u64) -> String {
    let f = n as f64;
    if f >= 1073741824.0 {
        format!("{:.2} GB", f / 1073741824.0)
    } else if f >= 1048576.0 {
        format!("{:.2} MB", f / 1048576.0)
    } else if f >= 1024.0 {
        format!("{:.2} KB", f / 1024.0)
    } else {
        format!("{n} B")
    }
}
pub fn fmt_time(s: u64) -> String {
    if s >= 3600 {
        format!("{} h {} min", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{} min {} sec", s / 60, s % 60)
    } else {
        format!("{s} sec")
    }
}
pub fn fmt_date(t: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(t, 0).single().filter(|_| t > 0).map(|d| d.format("%b %d %H:%M:%S %Y").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_safe() {
        assert_eq!(clean_name("..\\..\\evil.exe"), "evil.exe");
        assert_eq!(clean_name("a:b?.zip"), "a_b_.zip");
        assert_eq!(clean_name("con.txt"), "_con.txt");
        assert_eq!(clean_name(".."), "download");
        assert_eq!(name_from_url("https://x.org/a/My%20file.zip?x=1"), "My file.zip");
        assert_eq!(name_from_url("https://x.org/%2e%2e%5cx.exe"), "x.exe");
    }
    #[test]
    fn skipped_addresses() {
        assert!(addr_in("http://a/x.zip", "http://a/*") && !addr_in("http://b/x", "http://a/*"));
    }
    #[test]
    fn categories() {
        let o = Options::default();
        assert_eq!(o.category_for("a.R07", "http://x"), "Compressed");
        assert_eq!(o.category_for("a.mp4", "http://x"), "Video");
        assert_eq!(o.category_for("a.xyz", "http://x"), "General");
        assert!(site_matches("*.a.com", "b.a.com") && !site_matches("a.com", "ba.com"));
    }
}

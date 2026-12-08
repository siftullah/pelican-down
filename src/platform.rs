//! What differs between Windows, macOS and Linux: password protection, tray, sounds,
//! shutdown, start at login, the browser link, proxies and VPNs.
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

pub const TITLE: &str = "Pelican Down";
/// The main window's title bar is Pelican Down's own top bar. Windows and Linux: no system
/// frame, so the bar carries its own minimise, maximise and close buttons. macOS: the content
/// runs under a hidden title bar and the system's traffic lights stay at the top left.
pub fn own_title_bar(vp: eframe::egui::ViewportBuilder) -> eframe::egui::ViewportBuilder {
    if cfg!(target_os = "macos") {
        vp.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    } else {
        vp.with_decorations(false).with_transparent(false)
    }
}
/// Whether the top bar draws the window buttons and the window's resize edges itself.
pub const OWN_WINDOW_BUTTONS: bool = !cfg!(target_os = "macos");
/// Room left at the start of the top bar for the system's window buttons (macOS traffic lights).
pub const BAR_INSET: f32 = if cfg!(target_os = "macos") { 72.0 } else { 0.0 };
/// What "close to tray" does: the window closes, the app keeps running with its tray (Windows),
/// menu bar (macOS) or panel (Linux) icon.
pub const KEEP_RUNNING: &str = if cfg!(windows) {
    "Keep running in the tray after the window closes"
} else if cfg!(target_os = "macos") {
    "Keep running in the menu bar after the window closes"
} else {
    "Keep running after the window closes"
};
/// The system's name, for labels.
pub const OS: &str = if cfg!(windows) { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else { "Linux" };

fn current_or_legacy(current: PathBuf, legacy: PathBuf) -> PathBuf {
    if current.exists() || !legacy.exists() { current } else { legacy }
}

pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("PELICAN_DOWN_HOME") {
        return PathBuf::from(p);
    }
    // portable.txt beside the program keeps everything in a folder next to it
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        if dir.join("portable.txt").is_file() {
            return current_or_legacy(dir.join("PelicanDownData"), dir.join("PDMData"));
        }
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(windows) {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        current_or_legacy(base.join("PelicanDown"), base.join("ParallelDownloadManager"))
    } else if cfg!(target_os = "macos") {
        current_or_legacy(home().join("Library/Application Support/Pelican Down"), home().join("Library/Application Support/ParallelDownloadManager"))
    } else {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".local/share"));
        current_or_legacy(base.join("pelican-down"), base.join("pdm"))
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}
pub fn random_token() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("random");
    hex(&b)
}

#[cfg(windows)]
pub fn crypt(data: &[u8], enc: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    unsafe {
        let mut b = data.to_vec();
        let input = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_mut_ptr() };
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let n = std::ptr::null();
        let ok = if enc {
            CryptProtectData(&input, n, n as _, n as _, n as _, 1, &mut out)
        } else {
            CryptUnprotectData(&input, n as _, n as _, n as _, n as _, 1, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}
/// A key of this person's own, in the macOS Keychain or a private file; a SHA-256 keystream
/// with a random nonce, and a tag so a wrong key gives nothing.
#[cfg(not(windows))]
pub fn crypt(data: &[u8], enc: bool) -> Option<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let key = secret_key()?;
    let stream = |nonce: &[u8], body: &[u8]| -> Vec<u8> {
        body.chunks(32).enumerate().flat_map(|(i, c)| {
            let k = Sha256::new().chain_update(&key).chain_update(nonce).chain_update((i as u64).to_le_bytes()).finalize();
            c.iter().zip(k).map(|(a, b)| a ^ b).collect::<Vec<_>>()
        }).collect()
    };
    let tag = |nonce: &[u8], body: &[u8]| Sha256::new().chain_update(b"tag").chain_update(&key).chain_update(nonce).chain_update(body).finalize()[..16].to_vec();
    if enc {
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).ok()?;
        let body = stream(&nonce, data);
        Some([nonce.to_vec(), body.clone(), tag(&nonce, &body)].concat())
    } else {
        if data.len() < 32 {
            return None;
        }
        let (nonce, rest) = data.split_at(16);
        let (body, t) = rest.split_at(rest.len() - 16);
        (tag(nonce, body) == t).then(|| stream(nonce, body))
    }
}
#[cfg(not(windows))]
fn secret_key() -> Option<Vec<u8>> {
    static K: Mutex<Option<Vec<u8>>> = Mutex::new(None);
    let mut g = K.lock().unwrap();
    if let Some(k) = &*g {
        return Some(k.clone());
    }
    let fresh = || {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).ok().map(|_| hex(&b))
    };
    // the Keychain on a Mac (not for tests, which have a home of their own)
    #[cfg(target_os = "macos")]
    if std::env::var_os("PELICAN_DOWN_HOME").is_none() {
        let get = |service: &str| {
            let o = Command::new("security").args(["find-generic-password", "-s", service, "-a", "passwords", "-w"]).output().ok()?;
            let value = String::from_utf8_lossy(&o.stdout).trim().to_string();
            (o.status.success() && value.len() == 64).then_some(value)
        };
        let k = get("PelicanDown").or_else(|| get("ParallelDownloadManager")).or_else(|| {
            let k = fresh()?;
            let ok = Command::new("security").args(["add-generic-password", "-U", "-s", "PelicanDown", "-a", "passwords", "-w", &k]).status().ok()?.success();
            ok.then_some(k)
        });
        if let Some(k) = k {
            *g = Some(unhex(&k));
            return g.clone();
        }
    }
    // elsewhere a file only this account can read
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let f = data_dir().join("key");
    let t = std::fs::read_to_string(&f).ok().map(|t| t.trim().to_string()).filter(|t| t.len() == 64);
    let k = match t {
        Some(t) => t,
        None => {
            let k = fresh()?;
            let _ = std::fs::create_dir_all(data_dir());
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create(true).truncate(true).mode(0o600);
            std::io::Write::write_all(&mut o.open(&f).ok()?, k.as_bytes()).ok()?;
            let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
            k
        }
    };
    *g = Some(unhex(&k));
    g.clone()
}
/// Never falls back to readable text: without protection the password isn't saved.
pub fn protect(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    // asked for on every save; the same password keeps its saved form
    static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut g = KNOWN.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(x) = m.get(s) {
        return x.clone();
    }
    let x = crypt(s.as_bytes(), true).map(|v| hex(&v)).unwrap_or_default();
    if m.len() > 500 {
        m.clear();
    }
    if !x.is_empty() {
        m.insert(s.into(), x.clone());
    }
    x
}
pub fn unprotect(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    crypt(&unhex(s), false).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}

pub fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}
/// The system's opener: Explorer, `open` on a Mac, `xdg-open` on Linux.
fn opener() -> Command {
    if cfg!(windows) {
        Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    }
}
pub fn open(p: &Path) {
    let _ = opener().arg(p).spawn();
}
pub fn open_with(p: &Path) {
    if cfg!(windows) {
        let _ = quiet(Command::new("rundll32").arg("shell32.dll,OpenAs_RunDLL").arg(p)).spawn();
    } else if cfg!(target_os = "macos") {
        // Finder's choice of programs for it
        let _ = Command::new("osascript").args(["-e", "on run a", "-e", "tell application \"Finder\" to open (POSIX file (item 1 of a) as alias) using (choose application)", "-e", "end run"]).arg(p).spawn();
    } else {
        let _ = Command::new("gio").arg("open").arg(p).spawn().or_else(|_| Command::new("xdg-open").arg(p).spawn());
    }
}
pub fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // file managers that can select it, else its folder
        let uri = url::Url::from_file_path(p).map(|u| u.to_string()).unwrap_or_default();
        let shown = Command::new("dbus-send")
            .args(["--session", "--dest=org.freedesktop.FileManager1", "--type=method_call", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
            .arg(format!("array:string:{uri}")).arg("string:")
            .status().is_ok_and(|s| s.success());
        if !shown {
            open(p.parent().unwrap_or(p));
        }
    }
}
#[cfg(not(windows))]
static SHUTDOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Turns the computer off in a minute, unless cancelled.
pub fn shutdown() {
    #[cfg(windows)]
    let _ = quiet(Command::new("shutdown").args(["/s", "/t", "60"])).spawn();
    #[cfg(not(windows))]
    {
        use std::sync::atomic::Ordering;
        let me = SHUTDOWN.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(60));
            if SHUTDOWN.load(Ordering::SeqCst) != me {
                return;
            }
            if cfg!(target_os = "macos") {
                let _ = Command::new("osascript").args(["-e", "tell application \"System Events\" to shut down"]).status();
            } else if !Command::new("systemctl").arg("poweroff").status().is_ok_and(|s| s.success()) {
                let _ = Command::new("shutdown").args(["-h", "now"]).status();
            }
        });
    }
}
pub fn cancel_shutdown() {
    #[cfg(windows)]
    let _ = quiet(Command::new("shutdown").arg("/a")).spawn();
    #[cfg(not(windows))]
    SHUTDOWN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}
/// Dials until connected; `tries` 0 = keep trying.
pub fn dial(entry: &str, user: &str, pass: &str, tries: u32, wait: u64) {
    if entry.is_empty() {
        return;
    }
    let mut n = 0;
    loop {
        let mut c = if cfg!(windows) {
            Command::new("rasdial")
        } else if cfg!(target_os = "macos") {
            Command::new("scutil")
        } else {
            Command::new("nmcli")
        };
        if cfg!(windows) {
            c.arg(entry);
            if !user.is_empty() {
                c.arg(user).arg(pass);
            }
        } else if cfg!(target_os = "macos") {
            c.args(["--nc", "start", entry]);
            if !user.is_empty() {
                c.args(["--user", user, "--password", pass]);
            }
        } else {
            c.args(["connection", "up", "id", entry]);
        }
        n += 1;
        if quiet(&mut c).status().map(|s| s.success()).unwrap_or(true) || n == tries {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(wait.max(1)));
    }
}
/// Names of the dial-up and VPN entries in the system's settings.
pub fn dial_entries() -> Vec<String> {
    static E: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        if cfg!(target_os = "macos") {
            // * 0 (Disconnected)  ID  PPP --> L2TP  "Office"  [PPP/L2TP]
            let o = Command::new("scutil").args(["--nc", "list"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            return o.lines().filter_map(|l| l.split('"').nth(1).map(String::from)).collect();
        }
        if !cfg!(windows) {
            let o = Command::new("nmcli").args(["-t", "-f", "NAME,TYPE", "connection", "show"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            return o.lines().filter_map(|l| l.rsplit_once(':')).filter(|(_, t)| t.contains("vpn") || t.contains("wireguard") || t.contains("gsm") || t.contains("pppoe")).map(|(n, _)| n.replace("\\:", ":")).collect();
        }
        let p = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk");
        let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
        t.lines().filter_map(|l| l.trim().strip_prefix('[')?.strip_suffix(']').map(String::from)).collect()
    })
    .clone()
}
/// What Windows' own network settings say: servers, sites that go directly, script.
#[derive(Clone, Default)]
pub struct WinProxy {
    pub server: String,
    pub skip: String,
    pub script: String,
}
#[cfg(windows)]
pub fn windows_proxy() -> WinProxy {
    use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinHttp::*};
    // only tests set this
    if let Ok(server) = std::env::var("PELICAN_DOWN_SYSPROXY") {
        return WinProxy { server, ..Default::default() };
    }
    unsafe {
        let mut c: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = std::mem::zeroed();
        if WinHttpGetIEProxyConfigForCurrentUser(&mut c) == 0 {
            return WinProxy::default();
        }
        let take = |p: *mut u16| {
            if p.is_null() {
                return String::new();
            }
            let n = (0..).take_while(|k| *p.add(*k) != 0).count();
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            GlobalFree(p as _);
            t
        };
        WinProxy { server: take(c.lpszProxy), skip: take(c.lpszProxyBypass), script: take(c.lpszAutoConfigUrl) }
    }
}
/// The same from macOS' network settings, or Linux' proxy variables.
#[cfg(not(windows))]
pub fn windows_proxy() -> WinProxy {
    if let Ok(server) = std::env::var("PELICAN_DOWN_SYSPROXY") {
        return WinProxy { server, ..Default::default() };
    }
    let mut p = WinProxy::default();
    if cfg!(target_os = "macos") {
        let t = Command::new("scutil").arg("--proxy").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let get = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k)?.trim().strip_prefix(':').map(|v| v.trim().to_string())).unwrap_or_default();
        let mut parts = vec![];
        for (on, host, port, kind) in [("HTTPEnable", "HTTPProxy", "HTTPPort", "http"), ("HTTPSEnable", "HTTPSProxy", "HTTPSPort", "https"), ("SOCKSEnable", "SOCKSProxy", "SOCKSPort", "socks")] {
            if get(on) == "1" && !get(host).is_empty() {
                parts.push(format!("{kind}={}:{}", get(host), get(port)));
            }
        }
        p.server = parts.join(";");
        // ExceptionsList : <array> { 0 : *.local 1 : 169.254/16 }
        let mut skip = vec![];
        let mut inside = false;
        for l in t.lines() {
            let l = l.trim();
            if l.starts_with("ExceptionsList") {
                inside = true;
            } else if inside && l == "}" {
                inside = false;
            } else if inside {
                if let Some((_, v)) = l.split_once(" : ") {
                    skip.push(v.trim().to_string());
                }
            }
        }
        if get("ExcludeSimpleHostnames") == "1" {
            skip.push("<local>".into());
        }
        p.skip = skip.join(";");
        if get("ProxyAutoConfigEnable") == "1" {
            p.script = get("ProxyAutoConfigURLString");
        }
    } else {
        let var = |k: &str| std::env::var(k).or_else(|_| std::env::var(k.to_uppercase())).unwrap_or_default();
        let strip = |v: String| v.split("://").last().unwrap_or("").trim_end_matches('/').to_string();
        let mut parts = vec![];
        for (k, kind) in [("http_proxy", "http"), ("https_proxy", "https"), ("all_proxy", "socks")] {
            let v = var(k);
            if !v.is_empty() {
                parts.push(format!("{kind}={}", strip(v)));
            }
        }
        p.server = parts.join(";");
        p.skip = var("no_proxy").replace(',', ";");
    }
    p
}
impl WinProxy {
    pub fn on(&self) -> bool {
        !self.server.is_empty() || !self.script.is_empty()
    }
    /// The proxy for an address; none = directly.
    pub fn pick(&self, url: &str) -> Option<String> {
        if !self.script.is_empty() {
            if let Some(p) = script_proxy(&self.script, url) {
                return Some(p);
            }
        }
        let u = url::Url::parse(url).ok()?;
        let host = u.host_str()?.to_lowercase();
        if host == "localhost" || host == "[::1]" || host.starts_with("127.") {
            return None;
        }
        let skip = self.skip.to_lowercase();
        for s in skip.split([';', ' ', ',']).filter(|s| !s.is_empty()) {
            let s = s.split("://").last().unwrap_or(s);
            if s == "<local>" && !host.contains('.') || like(s, &host) || u.port().is_some_and(|p| like(s, &format!("{host}:{p}"))) {
                return None;
            }
        }
        let list: Vec<&str> = self.server.split([';', ' ']).filter(|s| !s.is_empty()).collect();
        let of = |k: &str| list.iter().find_map(|s| s.strip_prefix(k)).map(str::to_string);
        let named = of(&format!("{}=", u.scheme())).or_else(|| list.iter().find(|s| !s.contains('=')).map(|s| s.to_string()));
        let (p, kind) = match named {
            Some(p) => (p, "http"),
            None => (of("socks=")?, "socks4"),
        };
        Some(if p.contains("://") { p } else { format!("{kind}://{p}") })
    }
}
/// `*` stands for anything.
fn like(pattern: &str, t: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == t,
        Some((a, rest)) => t.strip_prefix(a).is_some_and(|t| (0..=t.len()).filter(|k| t.is_char_boundary(*k)).any(|k| like(rest, &t[k..]))),
    }
}
/// The server and port in Windows' settings.
pub fn system_proxy() -> Option<(String, u16)> {
    let p = WinProxy { skip: String::new(), script: String::new(), ..windows_proxy() }.pick("http://example.com/")?;
    let u = url::Url::parse(&p).ok()?;
    Some((u.host_str()?.into(), u.port_or_known_default()?))
}/// Asks an automatic configuration script which proxy to use for an address.
#[cfg(windows)]
pub fn script_proxy(script: &str, url: &str) -> Option<String> {
    use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinHttp::*};
    unsafe {
        let agent = wide("Pelican Down");
        let s = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
        if s.is_null() {
            return None;
        }
        let (sw, uw) = (wide(script), wide(url));
        let mut o: WINHTTP_AUTOPROXY_OPTIONS = std::mem::zeroed();
        o.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL;
        o.lpszAutoConfigUrl = sw.as_ptr();
        let mut i: WINHTTP_PROXY_INFO = std::mem::zeroed();
        let ok = WinHttpGetProxyForUrl(s, uw.as_ptr(), &mut o, &mut i);
        let mut out = None;
        if ok != 0 && !i.lpszProxy.is_null() {
            let n = (0..).take_while(|k| *i.lpszProxy.add(*k) != 0).count();
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(i.lpszProxy, n));
            out = t.split([';', ' ']).find(|x| !x.is_empty()).map(|x| if x.contains("://") { x.into() } else { format!("http://{x}") });
        }
        if ok != 0 {
            GlobalFree(i.lpszProxy as _);
            GlobalFree(i.lpszProxyBypass as _);
        }
        WinHttpCloseHandle(s);
        out
    }
}
#[cfg(not(windows))]
pub fn script_proxy(_: &str, _: &str) -> Option<String> {
    None
}
pub fn hang_up() {
    if cfg!(windows) {
        let _ = quiet(Command::new("rasdial").arg("/disconnect")).spawn();
    } else if cfg!(target_os = "macos") {
        for e in dial_entries() {
            let _ = Command::new("scutil").args(["--nc", "stop", &e]).spawn();
        }
    } else {
        for e in dial_entries() {
            let _ = Command::new("nmcli").args(["connection", "down", "id", &e]).spawn();
        }
    }
}
/// Where macOS and Linux keep the entry that starts it at login.
#[cfg(not(windows))]
fn login_item() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library/LaunchAgents/io.github.myominnoo.pelican-down.plist")
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(home.join(".config")).join("autostart/pelican-down.desktop")
    }
}
#[cfg(not(windows))]
fn legacy_login_item() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library/LaunchAgents/com.paralleldm.pdm.plist")
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(home.join(".config")).join("autostart/pdm.desktop")
    }
}
/// The command that starts the program at login, if any.
pub fn startup() -> Option<String> {
    #[cfg(not(windows))]
    return std::fs::read_to_string(login_item()).or_else(|_| std::fs::read_to_string(legacy_login_item())).ok();
    #[cfg(windows)]
    {
        for name in ["PelicanDown", "ParallelDownloadManager"] {
            if let Ok(o) = quiet(Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", name])).output() {
                if o.status.success() {
                    return Some(String::from_utf8_lossy(&o.stdout).to_string());
                }
            }
        }
        None
    }
}
pub fn set_startup(exe: Option<&Path>) {
    #[cfg(not(windows))]
    {
        let f = login_item();
        match exe {
            None => {
                let _ = std::fs::remove_file(&f);
                let _ = std::fs::remove_file(legacy_login_item());
            }
            Some(exe) => {
                let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                let t = if cfg!(target_os = "macos") {
                    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.myominnoo.pelican-down</string>\n<key>ProgramArguments</key><array><string>{}</string><string>/tray</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n", x(&exe.to_string_lossy()))
                } else {
                    format!("[Desktop Entry]\nType=Application\nName={TITLE}\nExec=\"{}\" /tray\nIcon=pelican-down\nX-GNOME-Autostart-enabled=true\n", exe.display())
                };
                if let Some(d) = f.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(&f, t);
                let _ = std::fs::remove_file(legacy_login_item());
            }
        }
    }
    #[cfg(windows)]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let mut c = Command::new("reg");
        if let Some(exe) = exe {
            c.args(["add", key, "/v", "PelicanDown", "/t", "REG_SZ", "/f", "/d"]).arg(format!("\"{}\" /tray", exe.display()));
        } else {
            c.args(["delete", key, "/v", "PelicanDown", "/f"]);
        }
        let _ = quiet(&mut c).spawn();
        let _ = quiet(Command::new("reg").args(["delete", key, "/v", "ParallelDownloadManager", "/f"])).spawn();
    }
}
/// Tells Windows the file came from the internet, so its own safety checks apply.
pub fn mark_from_web(p: &Path) {
    #[cfg(windows)]
    {
        let mut s = p.as_os_str().to_owned();
        s.push(":Zone.Identifier");
        let _ = std::fs::write(s, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    // Gatekeeper's mark, as browsers set it
    #[cfg(target_os = "macos")]
    {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = Command::new("xattr").args(["-w", "com.apple.quarantine", &format!("0081;{t:08x};Pelican Down;")]).arg(p).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    }
    let _ = p;
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn sound(file: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{Media::Audio::*, System::Diagnostics::Debug::MessageBeep};
        if file.is_empty() {
            MessageBeep(0x40);
        } else {
            PlaySoundW(wide(file).as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_NODEFAULT);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let f = if file.is_empty() { "/System/Library/Sounds/Glass.aiff" } else { file };
        let _ = Command::new("afplay").arg(f).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let f = if file.is_empty() { "/usr/share/sounds/freedesktop/stereo/complete.oga" } else { file };
        if Command::new("paplay").arg(f).spawn().is_err() && Command::new("pw-play").arg(f).spawn().is_err() {
            let _ = Command::new("aplay").arg("-q").arg(f).spawn();
        }
    }
    let _ = file;
}

#[cfg(windows)]
pub fn show(visible: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = FindWindowW(std::ptr::null(), wide(TITLE).as_ptr());
        if !h.is_null() {
            if visible {
                ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(h);
            } else {
                ShowWindow(h, SW_HIDE);
            }
        }
    }
}
/// macOS and Linux have no window handle to reach from here, so the main window's context is
/// kept and asked instead: out of the Dock or taskbar and to the front, or into it.
#[cfg(not(windows))]
static WINDOW: std::sync::OnceLock<eframe::egui::Context> = std::sync::OnceLock::new();
pub fn remember_window(_ctx: &eframe::egui::Context) {
    #[cfg(not(windows))]
    let _ = WINDOW.set(_ctx.clone());
}
/// macOS: the whole app hides, as Cmd+H does; the Dock icon or the menu bar icon brings it back.
#[cfg(target_os = "macos")]
pub fn show(visible: bool) {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
    let me = NSRunningApplication::currentApplication();
    if visible {
        me.unhide();
        #[allow(deprecated)]
        me.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
        if let Some(c) = WINDOW.get() {
            c.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
            c.request_repaint();
        }
    } else {
        me.hide();
    }
}
/// Linux: the window goes away when there is a panel icon to bring it back, else to the taskbar.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn show(visible: bool) {
    use eframe::egui::ViewportCommand as V;
    if let Some(c) = WINDOW.get() {
        if visible {
            c.send_viewport_cmd(V::Visible(true));
            c.send_viewport_cmd(V::Minimized(false));
            c.send_viewport_cmd(V::Focus);
        } else if tray_on() {
            c.send_viewport_cmd(V::Visible(false));
        } else {
            c.send_viewport_cmd(V::Minimized(true));
        }
        c.request_repaint();
    }
}

/// Ends copies of this program that came before there was a way to ask them.
pub fn close_other_copies() {
    let me = std::process::id();
    if let Some(n) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())) {
        #[cfg(windows)]
        let _ = quiet(&mut Command::new("taskkill")).args(["/F", "/IM", &n, "/FI", &format!("PID ne {me}")]).status();
        #[cfg(not(windows))]
        {
            let o = Command::new("pgrep").args(["-x", &n]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            for pid in o.split_whitespace().filter(|p| *p != me.to_string()) {
                let _ = Command::new("kill").arg(pid).status();
            }
        }
    }
}
/// Starts this program beside the clock, without the pipes a browser gave us.
pub fn start_hidden() {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
            SetHandleInformation(h as _, HANDLE_FLAG_INHERIT, 0);
        }
    }
    use std::process::Stdio;
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("/tray").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}
/// The id Chromium browsers give an unpacked add-on in this folder.
pub fn addon_id(dir: &Path) -> String {
    use sha2::Digest;
    // Windows hashes the path as UTF-16, the others as UTF-8
    let b: Vec<u8> = if cfg!(windows) { dir.to_string_lossy().encode_utf16().flat_map(u16::to_le_bytes).collect() } else { dir.to_string_lossy().as_bytes().to_vec() };
    sha2::Sha256::digest(b)[..16].iter().flat_map(|x| [x >> 4, x & 15]).map(|x| (b'a' + x) as char).collect()
}
/// Ids of our add-on: the one in `dir`, and one in a source checkout above the program.
/// The browser link and the local server let in these and no others.
pub fn addon_ids(dir: &Path) -> Vec<String> {
    let mut dirs = vec![dir.to_path_buf()];
    if let Ok(exe) = std::env::current_exe() {
        dirs.extend(exe.ancestors().skip(1).map(|p| p.join("browser-addon")).filter(|p| p.join("manifest.json").exists()));
    }
    dirs.iter().map(|d| addon_id(d)).collect()
}
/// Lets the add-on in this folder (and only that) start the program.
pub fn register_host(dir: &Path) {
    // tests use their own name, never the person's entry
    let test = std::env::var("PELICAN_DOWN_HOST").ok();
    if std::env::var_os("PELICAN_DOWN_HOME").is_some() && test.is_none() {
        return;
    }
    let name = test.unwrap_or("io.github.myominnoo.pelican_down.link".into());
    let Ok(exe) = std::env::current_exe() else { return };
    let who: Vec<String> = addon_ids(dir).iter().map(|id| format!("chrome-extension://{id}/")).collect();
    let j = serde_json::json!({"name": name, "description": "Starts Pelican Down", "path": exe, "type": "stdio", "allowed_origins": who});
    let file = data_dir().join("native-host.json");
    if std::fs::write(&file, j.to_string()).is_err() {
        return;
    }
    #[cfg(windows)]
    for b in [r"Google\Chrome", r"Microsoft\Edge", "Chromium"] {
        let key = format!(r"HKCU\Software\{b}\NativeMessagingHosts\{name}");
        let _ = quiet(Command::new("reg").args(["add", &key, "/ve", "/t", "REG_SZ", "/f", "/d"]).arg(&file)).spawn();
    }
    // elsewhere each browser reads a copy in its own folder
    #[cfg(not(windows))]
    for d in host_dirs() {
        if d.parent().is_some_and(|p| p.is_dir()) && std::fs::create_dir_all(&d).is_ok() {
            let _ = std::fs::write(d.join(format!("{name}.json")), j.to_string());
        }
    }
}
/// The folders Chromium browsers look in for native messaging hosts.
#[cfg(not(windows))]
fn host_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let (base, names): (PathBuf, &[&str]) = if cfg!(target_os = "macos") {
        (home.join("Library/Application Support"), &["Google/Chrome", "Microsoft Edge", "Chromium", "BraveSoftware/Brave-Browser", "Vivaldi"])
    } else {
        (std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(home.join(".config")), &["google-chrome", "microsoft-edge", "chromium", "BraveSoftware/Brave-Browser", "vivaldi"])
    };
    names.iter().map(|n| base.join(n).join("NativeMessagingHosts")).collect()
}
/// Points the browser entry at `new` when it starts the program file `old`.
pub fn move_host(old: &Path, new: &Path) {
    let file = data_dir().join("native-host.json");
    let Some(mut j) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    if j["path"].as_str().map(Path::new) == Some(old) {
        j["path"] = serde_json::json!(new);
        let _ = std::fs::write(&file, j.to_string());
    }
}
/// Takes the browser entry away again, when it starts this program file.
pub fn unregister_host(exe: &Path) {
    let file = data_dir().join("native-host.json");
    let j: serde_json::Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if j["path"].as_str().map(Path::new) != Some(exe) {
        return;
    }
    let Some(name) = j["name"].as_str() else { return };
    #[cfg(not(windows))]
    for d in host_dirs() {
        let _ = std::fs::remove_file(d.join(format!("{name}.json")));
    }
    #[cfg(windows)]
    for b in [r"Google\Chrome", r"Microsoft\Edge", "Chromium"] {
        let _ = quiet(Command::new("reg").args(["delete", &format!(r"HKCU\Software\{b}\NativeMessagingHosts\{name}"), "/f"])).status();
    }
    let _ = std::fs::remove_file(file);
}
/// Opens the add-ons page of a browser ("chrome" or "msedge").
pub fn extensions_page(browser: &str) {
    let page = if browser == "chrome" { "chrome://extensions/" } else { "edge://extensions/" };
    #[cfg(windows)]
    let _ = quiet(&mut Command::new("cmd")).args(["/C", "start", "", browser, page]).status();
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").args(["-a", if browser == "chrome" { "Google Chrome" } else { "Microsoft Edge" }, page]).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let progs: &[&str] = if browser == "chrome" { &["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"] } else { &["microsoft-edge", "microsoft-edge-stable"] };
        let _ = progs.iter().find(|p| Command::new(p).arg(page).spawn().is_ok());
    }
}
/// The icon beside the clock (Windows), in the menu bar (macOS) or in the panel (Linux), with
/// Open, Add download, Stop all and Exit. It keeps the app reachable after its window closes.
#[cfg(not(target_os = "linux"))]
pub struct Tray(#[allow(dead_code)] tray_icon::TrayIcon);
#[cfg(target_os = "linux")]
pub struct Tray;
/// Whether the icon is there, so closing the window can hide it instead of minimizing it.
static TRAY_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[allow(dead_code)] // read on Linux only
pub fn tray_on() -> bool {
    TRAY_ON.load(std::sync::atomic::Ordering::Relaxed)
}
/// Windows and macOS: on the main thread, with its event loop already running.
#[cfg(not(target_os = "linux"))]
pub fn tray(act: impl Fn(&str) + Send + Sync + 'static) -> Option<Tray> {
    let t = make_tray(act).map(Tray);
    TRAY_ON.store(t.is_some(), std::sync::atomic::Ordering::Relaxed);
    t
}
/// Linux: GTK runs the icon on a thread of its own. A desktop without an indicator library
/// gets no icon, and closing the window then minimizes it as before.
#[cfg(target_os = "linux")]
pub fn tray(act: impl Fn(&str) + Send + Sync + 'static) -> Option<Tray> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| gtk::init().ok().and_then(|_| make_tray(act))));
        let ok = matches!(made, Ok(Some(_)));
        let _ = tx.send(ok);
        if let Ok(Some(_icon)) = made {
            gtk::main();
        }
    });
    let ok = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or(false);
    TRAY_ON.store(ok, std::sync::atomic::Ordering::Relaxed);
    ok.then_some(Tray)
}
fn make_tray(act: impl Fn(&str) + Send + Sync + 'static) -> Option<tray_icon::TrayIcon> {
    use tray_icon::{menu::{Menu, MenuEvent, MenuItem}, Icon, TrayIconBuilder, TrayIconEvent};
    let menu = Menu::new();
    for (id, label) in [("show", "Open"), ("add", "Add download"), ("pause", "Stop all"), ("exit", "Exit")] {
        menu.append(&MenuItem::with_id(id, label, true, None)).ok()?;
    }
    let act = std::sync::Arc::new(act);
    let a2 = act.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| a2(&e.id.0)));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick { .. } = e {
            act("show")
        }
    }));
    // a small picture: the menu bar and panels show 16-22 points
    let im = image::load_from_memory(include_bytes!("../browser-addon/icon48.png")).ok()?.to_rgba8();
    let (w, h) = im.dimensions();
    TrayIconBuilder::new()
        .with_tooltip(TITLE)
        .with_menu(Box::new(menu))
        // Windows opens the menu on a right-click; the menu bar and panels on any click
        .with_menu_on_left_click(!cfg!(windows))
        .with_icon(Icon::from_rgba(im.into_raw(), w, h).ok()?)
        .build()
        .ok()
}

/// The program's mark: three lines above a tray, on a blue tile.
pub fn icon() -> (Vec<u8>, u32, u32) {
    let im = image::load_from_memory(include_bytes!("../browser-addon/icon256.png")).map(|i| i.to_rgba8()).unwrap_or_default();
    let (w, h) = im.dimensions();
    (im.into_raw(), w, h)
}
#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_proxy_rules() {
        let p = super::WinProxy { server: "http=a:80;https=b:81;socks=c:82".into(), skip: "*.in.example;<local>;10.*".into(), script: String::new() };
        assert_eq!(p.pick("http://x.org/").unwrap(), "http://a:80");
        assert_eq!(p.pick("https://x.org/").unwrap(), "http://b:81");
        for d in ["http://w.in.example/", "http://nas/", "http://10.1.2.3/", "http://127.0.0.1:9/", "http://localhost/"] {
            assert!(p.pick(d).is_none(), "{d}");
        }
        let one = super::WinProxy { server: "s:3128".into(), ..Default::default() };
        assert_eq!(one.pick("https://x.org/").unwrap(), "http://s:3128");
        let socks = super::WinProxy { server: "socks=c:82".into(), ..Default::default() };
        assert_eq!(socks.pick("https://x.org/").unwrap(), "socks4://c:82");
        super::windows_proxy();
    }
    #[test]
    fn secrets_round_trip() {
        let p = super::protect("hunter2");
        assert!(!p.is_empty() && !p.contains("hunter2"));
        assert_eq!(super::unprotect(&p), "hunter2");
    }
}

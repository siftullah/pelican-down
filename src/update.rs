//! Keeps the app current: asks GitHub for the latest release, and when it is newer, fetches the
//! file for this computer, checks it against the SHA-256 GitHub publishes for it, puts it in place
//! and starts the new version. Where the app was installed in a way it can't replace itself (a
//! .deb or .rpm, a copy run from a disk image), it opens the release page instead.
use crate::{engine::Engine, model::Options, net};
use sha2::Digest;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const API: &str = "https://api.github.com/repos/siftullah/pelican-down/releases/latest";
pub const PAGE: &str = "https://github.com/siftullah/pelican-down/releases/latest";
/// Pelican Down's website.
pub const SITE: &str = "https://siftullah.github.io/pelican-down/";

#[derive(Clone, Default)]
pub struct Release {
    pub version: String,
    pub page: String,
    /// The file for this computer, its address and its SHA-256; none when it must be done by hand.
    pub asset: Option<(String, String, String)>,
}
#[derive(Clone, Default)]
pub struct Status {
    pub checking: bool,
    pub checked: bool,
    pub newer: Option<Release>,
    pub doing: String,
    pub error: String,
}
static STATE: Mutex<Status> = Mutex::new(Status { checking: false, checked: false, newer: None, doing: String::new(), error: String::new() });
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn status() -> Status {
    STATE.lock().unwrap().clone()
}
/// The version already offered in a pop-up during this run, so it is asked about once.
static OFFERED: Mutex<String> = Mutex::new(String::new());
/// A newer version to ask about now: not skipped, not offered yet in this run.
pub fn to_offer(skip: &str) -> Option<Release> {
    let r = status().newer?;
    let mut o = OFFERED.lock().unwrap();
    if r.version == skip || *o == r.version || busy() {
        return None;
    }
    *o = r.version.clone();
    Some(r)
}
pub fn busy() -> bool {
    BUSY.load(Ordering::Relaxed)
}
pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// "1.10.0" > "1.9.2"; anything after a "-" is ignored.
fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split('-').next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
}
pub fn is_newer(latest: &str, now: &str) -> bool {
    let (mut a, mut b) = (parts(latest), parts(now));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// How this copy was installed, which says how it can be replaced.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    WindowsSetup,
    MacApp,
    AppImage,
    ByHand,
}
fn way() -> Way {
    let exe = std::env::current_exe().unwrap_or_default();
    if cfg!(windows) {
        let portable = exe.parent().is_some_and(|d| d.join("portable.txt").is_file());
        let installed = std::env::var_os("LOCALAPPDATA").is_some_and(|l| exe.starts_with(Path::new(&l).join("Programs")));
        return if installed && !portable { Way::WindowsSetup } else { Way::ByHand };
    }
    if cfg!(target_os = "macos") {
        // a copy in a folder it can write to, not one run from the disk image
        return match mac_bundle(&exe) {
            Some(b) if !b.starts_with("/Volumes") && b.parent().is_some_and(writable) => Way::MacApp,
            _ => Way::ByHand,
        };
    }
    if std::env::var_os("APPIMAGE").is_some() {
        return Way::AppImage;
    }
    Way::ByHand
}
fn mac_bundle(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}
fn writable(d: &Path) -> bool {
    let probe = d.join(format!(".pelican-down-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}
/// Which file of a release this copy updates from.
fn wanted(name: &str, w: Way) -> bool {
    let n = name.to_lowercase();
    match w {
        Way::WindowsSetup => n.starts_with("pelican-down-setup") && n.ends_with(".exe"),
        Way::MacApp => n.ends_with(".dmg"),
        Way::AppImage => n.ends_with(".appimage") && n.contains(if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" }),
        Way::ByHand => false,
    }
}

/// Asks GitHub in the background; `quiet` leaves no error behind (the automatic checks).
pub fn check(e: &Arc<Engine>, quiet: bool) {
    {
        let mut s = STATE.lock().unwrap();
        if s.checking || e.demo {
            return;
        }
        s.checking = true;
        s.error.clear();
    }
    let e = e.clone();
    std::thread::spawn(move || {
        let r = latest(&e.opts());
        let mut s = STATE.lock().unwrap();
        s.checking = false;
        s.checked = true;
        match r {
            Ok(rel) => s.newer = is_newer(&rel.version, current()).then_some(rel),
            Err(m) if !quiet => s.error = m,
            Err(_) => {}
        }
        drop(s);
        e.repaint();
    });
}
fn latest(o: &Options) -> Result<Release, String> {
    let c = net::client(o)?;
    let r = c
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("Pelican-Down/{}", current()))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Pelican Down cannot reach GitHub. {}", e.without_url()))?;
    let mut t = String::new();
    r.take(4 << 20).read_to_string(&mut t).map_err(|e| e.to_string())?;
    parse(&t, way())
}
fn parse(json: &str, w: Way) -> Result<Release, String> {
    let j: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub's answer could not be read.".to_string())?;
    let version = j["tag_name"].as_str().ok_or("GitHub's answer has no version.")?.trim_start_matches('v').to_string();
    let page = j["html_url"].as_str().unwrap_or(PAGE).to_string();
    let asset = j["assets"].as_array().into_iter().flatten().find_map(|a| {
        let name = a["name"].as_str()?;
        let url = a["browser_download_url"].as_str()?;
        let sum = a["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
        (wanted(name, w) && url.starts_with("https://github.com/") && sum.len() == 64).then(|| (name.to_string(), url.to_string(), sum))
    });
    Ok(Release { version, page, asset })
}

/// Fetches, checks and installs the newer version, then starts it and ends this one. Without a
/// file to install from, opens the release page.
pub fn install(e: &Arc<Engine>, ctx: &eframe::egui::Context) {
    let Some(rel) = status().newer else { return };
    let Some((name, url, sum)) = rel.asset.clone() else {
        ctx.open_url(eframe::egui::OpenUrl::new_tab(&rel.page));
        return;
    };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let e = e.clone();
    std::thread::spawn(move || {
        let say = |t: String| {
            STATE.lock().unwrap().doing = t;
            e.repaint();
        };
        STATE.lock().unwrap().error.clear();
        let r = fetch(&e.opts(), &name, &url, &sum, &say).and_then(|f| {
            say("Installing the update...".into());
            apply(&f)
        });
        match r {
            Ok(()) => {
                say("Restarting...".into());
                e.exit();
            }
            Err(m) => {
                let mut s = STATE.lock().unwrap();
                s.doing.clear();
                s.error = m;
                drop(s);
                BUSY.store(false, Ordering::SeqCst);
                e.repaint();
            }
        }
    });
}
fn fetch(o: &Options, name: &str, url: &str, want: &str, say: &dyn Fn(String)) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("pelican-down-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(name);
    let c = net::client(o)?;
    let mut r = c
        .get(url)
        .timeout(Duration::from_secs(3600))
        .header("User-Agent", format!("Pelican-Down/{}", current()))
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("The update could not be downloaded. {}", e.without_url()))?;
    let size = r.content_length().unwrap_or(0);
    let mut f = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let mut h = sha2::Sha256::new();
    let (mut b, mut got, mut shown) = (vec![0u8; 1 << 16], 0u64, Instant::now());
    loop {
        let n = r.read(&mut b).map_err(|e| format!("The connection stopped. {e}"))?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > 1 << 30 {
            return Err("The update is too large.".into());
        }
        h.update(&b[..n]);
        f.write_all(&b[..n]).map_err(|e| e.to_string())?;
        if shown.elapsed() > Duration::from_millis(150) {
            shown = Instant::now();
            say(format!("Downloading the update - {}", (got * 100).checked_div(size).map_or_else(|| format!("{} KB", got / 1024), |p| format!("{p}%"))));
        }
    }
    drop(f);
    let hex: String = h.finalize().iter().map(|x| format!("{x:02x}")).collect();
    if hex != want {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("The update's checksum is not correct. Pelican Down deleted it.".into());
    }
    Ok(file)
}
fn quiet(c: &mut Command) -> &mut Command {
    crate::platform::quiet(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
/// Puts the new version in place and arranges for it to start once this one has ended.
fn apply(f: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let pid = std::process::id().to_string();
    match way() {
        Way::WindowsSetup => {
            // the setup closes this copy itself, installs quietly and starts the new one
            quiet(Command::new(f).args(["--install", "/S", "--start"])).spawn().map_err(|e| format!("The update could not start. {e}"))?;
            Ok(())
        }
        Way::MacApp => {
            let bundle = mac_bundle(&exe).ok_or("Pelican Down is not in an app bundle.")?;
            let mount = f.with_extension("mount");
            let ok = quiet(Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-mountpoint"]).arg(&mount).arg(f)).status().is_ok_and(|s| s.success());
            if !ok {
                return Err("The update's disk image could not be opened.".into());
            }
            let new = std::fs::read_dir(&mount).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app")));
            let staged = bundle.with_extension("update");
            let _ = std::fs::remove_dir_all(&staged);
            let copied = new.is_some_and(|n| quiet(Command::new("ditto").arg(n).arg(&staged)).status().is_ok_and(|s| s.success()));
            let _ = quiet(Command::new("hdiutil").args(["detach", "-quiet"]).arg(&mount)).status();
            if !copied {
                let _ = std::fs::remove_dir_all(&staged);
                return Err("The new app could not be copied.".into());
            }
            let _ = quiet(Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(&staged)).status();
            // after this copy ends: swap the bundles, keep the old one only if the swap fails
            let old = bundle.with_extension("old");
            let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.3; done
rm -rf "$4"; mv "$2" "$4" && mv "$3" "$2" && rm -rf "$4" || { [ -e "$2" ] || mv "$4" "$2"; }
open "$2""#;
            quiet(Command::new("/bin/sh").args(["-c", script, "sh", &pid]).arg(&bundle).arg(&staged).arg(&old)).spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        Way::AppImage => {
            let target = PathBuf::from(std::env::var_os("APPIMAGE").ok_or("This is not an AppImage.")?);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            }
            // beside the old file first, so the swap is one rename on the same disk
            let staged = target.with_extension("update");
            std::fs::copy(f, &staged).map_err(|e| format!("The update could not be saved beside the app. {e}"))?;
            std::fs::rename(&staged, &target).map_err(|e| e.to_string())?;
            let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.3; done; exec "$2""#;
            quiet(Command::new("/bin/sh").args(["-c", script, "sh", &pid]).arg(&target)).spawn().map_err(|e| e.to_string())?;
            Ok(())
        }
        Way::ByHand => Err("This copy is updated by hand.".into()),
    }
}

/// At the start (after a short wait) and then twice a day, when the setting is on.
pub fn watch(e: &Arc<Engine>) {
    let e = e.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        loop {
            if e.opts().update_check {
                check(&e, true);
            }
            std::thread::sleep(Duration::from_secs(12 * 3600));
        }
    });
}
/// What the button says to do with a newer release.
pub fn can_install(r: &Release) -> bool {
    r.asset.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(is_newer("v1.1.1", "1.1.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(is_newer("2", "1.9"));
        assert!(!is_newer("1.1.0", "1.1.0"));
        assert!(!is_newer("v1.0.9", "1.1.0"));
        assert!(!is_newer("1.1.0-beta", "1.1.0"));
    }
    #[test]
    fn picks_the_file_and_its_checksum() {
        let sum = "a".repeat(64);
        let j = format!(
            r#"{{"tag_name":"v9.0.0","html_url":"https://github.com/x/y/releases/tag/v9.0.0","assets":[
            {{"name":"pelican-down-setup-9.0.0-x64.exe","browser_download_url":"https://github.com/x/setup.exe","digest":"sha256:{sum}"}},
            {{"name":"pelican-down-9.0.0-macos-universal.dmg","browser_download_url":"https://github.com/x/a.dmg","digest":"sha256:{sum}"}},
            {{"name":"pelican-down-9.0.0-linux-x86_64.AppImage","browser_download_url":"https://github.com/x/a.AppImage"}}]}}"#
        );
        let r = parse(&j, Way::MacApp).unwrap();
        assert_eq!(r.version, "9.0.0");
        assert_eq!(r.asset.unwrap().0, "pelican-down-9.0.0-macos-universal.dmg");
        assert!(parse(&j, Way::WindowsSetup).unwrap().asset.is_some());
        // no published checksum, no install
        assert!(parse(&j, Way::AppImage).unwrap().asset.is_none());
        assert!(parse(&j, Way::ByHand).unwrap().asset.is_none());
    }
    /// Asks the real GitHub (network; `cargo test -- --ignored live_latest`).
    #[test]
    #[ignore]
    fn live_latest() {
        let r = latest(&Default::default()).unwrap();
        assert!(!r.version.is_empty());
        let r = parse(&format!("{{\"tag_name\":\"v{}\",\"assets\":[]}}", r.version), Way::MacApp).unwrap();
        assert!(r.asset.is_none());
        let j = reqwest::blocking::Client::new().get(API).header("User-Agent", "test").send().unwrap().text().unwrap();
        // releases carry only an x86_64 AppImage
        let linux = if cfg!(target_arch = "x86_64") { vec![Way::AppImage] } else { vec![] };
        for w in [vec![Way::WindowsSetup, Way::MacApp], linux].concat() {
            assert!(parse(&j, w).unwrap().asset.is_some(), "{w:?} has no file");
        }
    }
}

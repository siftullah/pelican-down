//! Fetches the video helper (yt-dlp) and the two programs it needs from their
//! makers' release pages, into this program's own folder, over https only. A file
//! is only kept when it matches the checksum published beside it. yt-dlp's list of
//! checksums must carry its makers' signature, and on a Mac, Deno and ffmpeg their
//! makers' Apple signatures.
use crate::{engine::Engine, model::*, net, openpgp, platform, video};
use reqwest::blocking::Client;
use sha2::Digest;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Part {
    exe: &'static str,
    url: &'static str,
    sums: &'static str,
}
/// `sums` of "" = the checksum sits beside the file the address leads to, as `<file>.sha256`.
/// yt-dlp's `url` and `sums` are file names in its latest release, whose list is signed.
macro_rules! parts {
    ($yt:literal, $deno:literal, $ff:literal, $ffsums:expr) => {
        [
            Part { exe: "yt-dlp", url: $yt, sums: "SHA2-256SUMS" },
            Part { exe: "deno", url: concat!("https://github.com/denoland/deno/releases/latest/download/", $deno), sums: concat!("https://github.com/denoland/deno/releases/latest/download/", $deno, ".sha256sum") },
            Part { exe: "ffmpeg", url: $ff, sums: $ffsums },
        ]
    };
}
#[cfg(windows)]
const PARTS: [Part; 3] = parts!("yt-dlp.exe", "deno-x86_64-pc-windows-msvc.zip", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/checksums.sha256");
// yt-dlp_macos runs on both kinds of Mac; ffmpeg comes from a builder that publishes checksums
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const PARTS: [Part; 3] = parts!("yt-dlp_macos", "deno-aarch64-apple-darwin.zip", "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/snapshot/ffmpeg.zip", "");
// Intel: the builder's release builds, as its Intel snapshots stopped; it ends these in January 2027
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const PARTS: [Part; 3] = parts!("yt-dlp_macos", "deno-x86_64-apple-darwin.zip", "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip", "");
#[cfg(all(unix, not(target_os = "macos"), target_arch = "aarch64"))]
const PARTS: [Part; 3] = parts!("yt-dlp_linux_aarch64", "deno-aarch64-unknown-linux-gnu.zip", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-linuxarm64-gpl.tar.xz", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/checksums.sha256");
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "aarch64")))]
const PARTS: [Part; 3] = parts!("yt-dlp_linux", "deno-x86_64-unknown-linux-gnu.zip", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-linux64-gpl.tar.xz", "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/checksums.sha256");
/// The program's file name here: `yt-dlp.exe` on Windows, `yt-dlp` elsewhere.
fn exe(n: &str) -> String {
    if cfg!(windows) { format!("{n}.exe") } else { n.to_string() }
}
static BUSY: AtomicBool = AtomicBool::new(false);
/// What is happening, and the last thing that went wrong.
static NOTE: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

static FAILED: Mutex<Option<Instant>> = Mutex::new(None);

pub fn busy() -> bool {
    BUSY.load(Ordering::Relaxed)
}
/// (progress, last error), either may be empty.
pub fn note() -> (String, String) {
    NOTE.lock().unwrap().clone()
}
pub fn complete() -> bool {
    // asked on every frame and by every open list, so the disk is looked at now and then
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut g = LAST.lock().unwrap();
    match *g {
        Some((t, r)) if t.elapsed() < Duration::from_secs(1) => r,
        _ => {
            let r = PARTS.iter().all(|p| video::find(p.exe).is_some());
            *g = Some((Instant::now(), r));
            r
        }
    }
}
fn own() -> PathBuf {
    platform::data_dir().join("tools")
}

/// Fetches what is missing, in the background; true while that runs.
pub fn install(e: &Arc<Engine>) -> bool {
    if e.demo || !e.opts().helper_auto {
        return busy();
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return true;
    }
    let e = e.clone();
    std::thread::spawn(move || {
        let r = work(&e.opts(), &|t| {
            NOTE.lock().unwrap().0 = t;
            e.repaint();
        });
        *FAILED.lock().unwrap() = r.is_err().then(Instant::now);
        *NOTE.lock().unwrap() = (String::new(), r.err().unwrap_or_default());
        BUSY.store(false, Ordering::SeqCst);
        e.repaint();
    });
    true
}
/// The same, but not again right after a failure.
pub fn retry(e: &Arc<Engine>) -> bool {
    let wait = FAILED.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(60));
    if wait && !busy() {
        return false;
    }
    install(e)
}
/// At the start and then once a day: installs, and keeps our own yt-dlp current,
/// because video sites change often.
pub fn watch(e: &Arc<Engine>) {
    let e = e.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        loop {
            if !complete() || due() {
                install(&e);
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
fn due() -> bool {
    let f = own().join(exe("yt-dlp"));
    let checked = std::fs::metadata(own().join("checked")).and_then(|m| m.modified()).ok();
    f.is_file() && checked.and_then(|t| t.elapsed().ok()).is_none_or(|t| t > Duration::from_secs(24 * 3600))
}
fn work(o: &Options, say: &dyn Fn(String)) -> Result<(), String> {
    let c = net::helper_client(o, true)?;
    let stay = net::helper_client(o, false)?;
    let dir = own();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Pelican Down cannot make the folder for the video helper. {e}"))?;
    for p in &PARTS {
        let mine = dir.join(exe(p.exe));
        let update = p.exe == "yt-dlp" && mine.is_file() && due();
        if video::find(p.exe).is_some() && !update {
            continue;
        }
        let (url, want) = published(&c, &stay, p).map_err(|m| format!("{}: {m}", p.exe))?;
        if update {
            let _ = std::fs::write(dir.join("checked"), "");
            if std::fs::read(&mine).is_ok_and(|b| hex(&sha2::Sha256::digest(&b)) == want) {
                continue;
            }
        }
        // a folder of its own for each download
        let tmp = dir.join(format!("new-{}", p.exe));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let r = fetch(&c, p, &url, &want, &tmp, say).and_then(|f| {
            if p.exe == "yt-dlp" {
                current(&f, &mine)?;
            }
            put(&f, &mine)
        });
        let _ = std::fs::remove_dir_all(&tmp);
        r.map_err(|m| format!("{}: {m}", p.exe))?;
        if p.exe == "yt-dlp" {
            let _ = std::fs::write(dir.join("checked"), "");
        }
    }
    Ok(())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
/// Finds a file's checksum in the list published with it.
fn checksum(list: &str, file: &str) -> Option<String> {
    let sum = |l: &str| l.split_whitespace().map(|w| w.trim_start_matches('*')).find(|w| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit())).map(str::to_lowercase);
    let named = list.lines().find(|l| l.split_whitespace().last().is_some_and(|w| w.trim_start_matches('*') == file)).and_then(sum);
    // some publish one file's checksum alone
    let mut all = list.lines().filter_map(sum);
    let only = all.next().filter(|_| all.next().is_none());
    named.or(only)
}
/// The address to fetch and the checksum it must have. `stay` does not follow redirects.
fn published(c: &Client, stay: &Client, p: &Part) -> Result<(String, String), String> {
    let (url, list) = if p.exe == "yt-dlp" {
        // the list, its signature and the program, all from one release
        let latest = located(stay, "https://github.com/yt-dlp/yt-dlp/releases/latest")?;
        let tag = latest.path().strip_prefix("/yt-dlp/yt-dlp/releases/tag/").filter(|t| t.starts_with(|c: char| c.is_ascii_alphanumeric()) && t.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)));
        let at = format!("https://github.com/yt-dlp/yt-dlp/releases/download/{}/", tag.ok_or("Pelican Down cannot find its latest release.")?);
        let list = small(c, &format!("{at}{}", p.sums))?;
        let sig = small(c, &format!("{at}{}.sig", p.sums)).map_err(|_| "Pelican Down cannot get its signature, so it did not install it.")?;
        openpgp::verify(&list, &sig).map_err(|_| "Its signature does not match, so Pelican Down did not install it.")?;
        (format!("{at}{}", p.url), list)
    } else if p.sums.is_empty() {
        // a "latest" address leads to one fixed build; its checksum is beside it
        let u = located(stay, p.url)?.to_string();
        let list = small(c, &format!("{u}.sha256"))?;
        (u, list)
    } else {
        (p.url.to_string(), small(c, p.sums)?)
    };
    let sum = checksum(&String::from_utf8_lossy(&list), url.rsplit('/').next().unwrap_or("")).ok_or("There is no checksum for it.")?;
    Ok((url, sum))
}
/// Where an address leads, from its redirect, which is not followed (nor its body read).
fn located(stay: &Client, url: &str) -> Result<url::Url, String> {
    let r = stay.get(url).send().and_then(|r| r.error_for_status()).map_err(why)?;
    let to = r.headers().get(reqwest::header::LOCATION).filter(|_| r.status().is_redirection()).and_then(|v| v.to_str().ok());
    beside(r.url(), to)
}
/// A redirect's address, which must stay on the same server, over https.
fn beside(from: &url::Url, to: Option<&str>) -> Result<url::Url, String> {
    let u = to.and_then(|t| from.join(t).ok()).ok_or("The server did not say where the file is.")?;
    if u.scheme() != "https" || u.origin() != from.origin() {
        return Err("The file's address is not on the same secure server.".into());
    }
    Ok(u)
}
/// A list of checksums or a signature.
fn small(c: &Client, url: &str) -> Result<Vec<u8>, String> {
    let r = c.get(url).send().and_then(|r| r.error_for_status()).map_err(why)?;
    let mut v = vec![];
    r.take(1 << 20).read_to_end(&mut v).map_err(|e| e.to_string())?;
    Ok(v)
}
fn why(e: reqwest::Error) -> String {
    let s = std::error::Error::source(&e).map(|s| format!(" ({s})")).unwrap_or_default();
    format!("{}{s}", e.without_url())
}
fn fetch(c: &Client, p: &Part, url: &str, want: &str, tmp: &Path, say: &dyn Fn(String)) -> Result<PathBuf, String> {
    let zip = url.ends_with(".zip");
    let txz = url.ends_with(".tar.xz");
    let file = tmp.join(if zip { "pack.zip".to_string() } else if txz { "pack.tar.xz".to_string() } else { exe(p.exe) });
    // big files: the whole download may take longer than one request is allowed
    let mut r = c.get(url).timeout(Duration::from_secs(3600)).send().and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
    let size = r.content_length().unwrap_or(0);
    let mut f = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let mut sum = sha2::Sha256::new();
    let (mut b, mut got) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = r.read(&mut b).map_err(|e| format!("The connection stopped. {e}"))?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > 1 << 30 {
            return Err("The file is too large.".into());
        }
        sum.update(&b[..n]);
        f.write_all(&b[..n]).map_err(|e| e.to_string())?;
        say(format!("Getting {} - {}", p.exe, (got * 100).checked_div(size).map_or_else(|| fmt_size(got), |n| format!("{n}%"))));
    }
    drop(f);
    say(format!("Checking {}", p.exe));
    if hex(&sum.finalize()) != want {
        return Err("The checksum is not correct. Pelican Down deleted the file.".into());
    }
    let name = exe(p.exe);
    let out = if !zip && !txz {
        tmp.to_path_buf()
    } else {
        let out = tmp.join("out");
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        if !unpack(&file, &out, &name, zip) {
            return Err("Pelican Down cannot unpack the file.".into());
        }
        out
    };
    ready(&out, &name, p.exe)
}
/// Takes the one program out of a package with the system's own unpacker.
fn unpack(file: &Path, out: &Path, name: &str, zip: bool) -> bool {
    let run = |c: &mut Command| platform::quiet(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if cfg!(windows) {
        // by its full path
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe");
        return run(Command::new(tar).arg("-xf").arg(file).arg("-C").arg(out).args(["--include", &format!("*{name}")]));
    }
    // macOS' tar reads zip and xz; GNU tar on Linux reads xz but not zip
    if cfg!(target_os = "macos") {
        return run(Command::new("/usr/bin/tar").arg("-xf").arg(file).arg("-C").arg(out));
    }
    if !zip {
        return run(Command::new("/usr/bin/tar").arg("-xf").arg(file).arg("-C").arg(out))
            || run(Command::new("tar").arg("-xf").arg(file).arg("-C").arg(out));
    }
    run(Command::new("unzip").arg("-oq").arg(file).arg("-d").arg(out))
        || run(Command::new("bsdtar").arg("-xf").arg(file).arg("-C").arg(out))
        || run(Command::new("python3").args(["-I", "-m", "zipfile", "-e"]).arg(file).arg(out))
}
/// The program found in `out` and made ready to run: a plain file inside that folder
/// (not a link to one elsewhere), on a Mac signed by its maker, then executable and,
/// on a Mac, not held back as a download.
fn ready(out: &Path, name: &str, exe: &str) -> Result<PathBuf, String> {
    let f = look(out, name, 4).ok_or("The program is not in the package.")?;
    let inside = f.canonicalize().ok().zip(out.canonicalize().ok()).is_some_and(|(f, o)| f.starts_with(o));
    if !inside || !plain(&f) {
        return Err("The program is not in the package.".into());
    }
    #[cfg(target_os = "macos")]
    signed(&f, exe)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("/usr/bin/xattr").args(["-d", "com.apple.quarantine"]).arg(&f).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = exe;
    Ok(f)
}
/// A file of its own, not a link.
fn plain(f: &Path) -> bool {
    std::fs::symlink_metadata(f).is_ok_and(|m| m.file_type().is_file())
}
/// macOS: Deno and ffmpeg must carry their makers' Developer ID signatures; yt-dlp_macos
/// has none, but its checksum is signed. (On Windows and Linux these two are checked
/// against their published checksums only.)
#[cfg(target_os = "macos")]
fn signed(f: &Path, exe: &str) -> Result<(), String> {
    let team = match exe {
        // Deno Land Inc.
        "deno" => "2H4KBF436B",
        // Martin Riedl, who builds ffmpeg for Macs
        "ffmpeg" => "KU3N25YGLU",
        _ => return Ok(()),
    };
    let req = format!("=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{team}\"");
    let ok = Command::new("/usr/bin/codesign").args(["--verify", "--strict", "-R", &req]).arg(f).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !ok {
        let _ = std::fs::remove_file(f);
        return Err("Its Apple signature is not its maker's, so Pelican Down did not install it.".into());
    }
    Ok(())
}
fn look(d: &Path, name: &str, deep: u32) -> Option<PathBuf> {
    let f = d.join(name);
    if plain(&f) {
        return Some(f);
    }
    std::fs::read_dir(d).ok()?.flatten().filter(|e| deep > 0 && e.file_type().is_ok_and(|t| t.is_dir())).find_map(|e| look(&e.path(), name, deep - 1))
}
/// The oldest yt-dlp taken, whatever a release offers.
const OLDEST: [u32; 3] = [2026, 12, 6];
/// yt-dlp: its signed list of checksums names no version, so an older release could be
/// passed off as the latest. The new copy (already checked) must tell its version and be
/// no older than the copy installed, or than `OLDEST`.
fn current(new: &Path, mine: &Path) -> Result<(), String> {
    let v = version_of(new).ok_or("Pelican Down cannot read its version, so it did not install it.")?;
    if too_old(&v, version_of(mine)) {
        return Err("It is an older version than Pelican Down accepts, so it did not install it.".into());
    }
    Ok(())
}
/// Older than the copy installed (when that tells its version) or than `OLDEST`.
fn too_old(v: &[u32], have: Option<Vec<u32>>) -> bool {
    have.into_iter().chain([OLDEST.to_vec()]).any(|h| v < h.as_slice())
}
/// What yt-dlp says its version is; nothing if it does not answer within 30 seconds.
fn version_of(f: &Path) -> Option<Vec<u32>> {
    let mut c = Command::new(f);
    platform::quiet(&mut c).args(["--ignore-config", "--version"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut ch = c.spawn().ok()?;
    let t = Instant::now();
    let ok = loop {
        match ch.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if t.elapsed() < Duration::from_secs(30) => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = ch.kill();
                let _ = ch.wait();
                return None;
            }
        }
    };
    let mut s = String::new();
    ch.stdout.take()?.take(1024).read_to_string(&mut s).ok()?;
    version(&s).filter(|_| ok)
}
/// 2026.12.06, or with a fourth part, as numbers to compare part by part.
fn version(s: &str) -> Option<Vec<u32>> {
    let w = s.split_whitespace().next()?;
    let v = w.split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<Vec<u32>>>()?;
    (3..=4).contains(&v.len()).then_some(v)
}
/// Puts a finished program in its place; one in use is moved aside first.
fn put(from: &Path, to: &Path) -> Result<(), String> {
    let old = to.with_extension("old");
    let _ = std::fs::remove_file(&old);
    if to.exists() && std::fs::rename(to, &old).is_err() {
        return Err("It is in use. Pelican Down updates it later.".into());
    }
    if let Err(e) = std::fs::rename(from, to) {
        let _ = std::fs::rename(&old, to);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksums() {
        let (a, b) = ("a".repeat(64), "B".repeat(64));
        let list = format!("{a}  x.exe\n{b} *y.zip\n");
        assert_eq!(checksum(&list, "x.exe"), Some(a.clone()));
        assert_eq!(checksum(&list, "y.zip"), Some("b".repeat(64)));
        assert_eq!(checksum(&list, "exe"), None);
        assert_eq!(checksum(&format!("Algorithm : SHA256\nHash : {b}\nPath : C:\\a\\z.zip"), "z.zip"), Some("b".repeat(64)));
    }
    #[test]
    fn versions() {
        assert_eq!(version("2026.12.06\n"), Some(vec![2026, 12, 6]));
        assert_eq!(version("2026.12.06.232425"), Some(vec![2026, 12, 6, 232425]));
        assert_eq!(version("2027.01.02 (pip)"), Some(vec![2027, 1, 2]));
        for bad in ["", "yt-dlp", "2026.12", "2026.12.06.1.2", "2026.12.+6", "2026.12.x", "2026..06", "-1.2.3", "99999999999.1.1"] {
            assert_eq!(version(bad), None, "{bad}");
        }
        let v = |s| version(s).unwrap();
        // part by part, as numbers: 2026.9.1 comes before 2026.12.06
        assert!(v("2026.9.1") < v("2026.12.06") && v("2026.12.06") < v("2026.12.06.1"));
        assert!(!too_old(&v("2026.12.06"), None));
        assert!(too_old(&v("2024.07.01"), None));
        assert!(too_old(&v("2026.9.30"), None));
        assert!(too_old(&v("2026.12.06"), Some(v("2027.01.02"))));
        assert!(too_old(&v("2027.01.02"), Some(v("2027.01.02.1"))));
        assert!(!too_old(&v("2027.01.02"), Some(v("2027.01.02"))));
        assert!(!too_old(&v("2027.01.10"), Some(v("2026.12.31"))));
        // an installed copy older than the oldest taken does not lower it
        assert!(too_old(&v("2026.12.01"), Some(v("2025.01.01"))));
    }
    #[test]
    fn redirects_stay() {
        let from = url::Url::parse("https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/snapshot/ffmpeg.zip").unwrap();
        assert_eq!(beside(&from, Some("/download/macos/arm64/1_N-1/ffmpeg.zip")).unwrap().as_str(), "https://ffmpeg.martin-riedl.de/download/macos/arm64/1_N-1/ffmpeg.zip");
        assert!(beside(&from, Some("https://ffmpeg.martin-riedl.de/download/x/ffmpeg.zip")).is_ok());
        for bad in ["http://ffmpeg.martin-riedl.de/x.zip", "https://evil.example/x.zip", "//evil.example/x.zip", "https://ffmpeg.martin-riedl.de:8443/x.zip", "https://ffmpeg.martin-riedl.de.evil.example/x.zip"] {
            assert!(beside(&from, Some(bad)).is_err(), "{bad}");
        }
        assert!(beside(&from, None).is_err());
        let latest = url::Url::parse("https://github.com/yt-dlp/yt-dlp/releases/latest").unwrap();
        assert!(beside(&latest, Some("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.06")).is_ok());
    }
    /// A link in a package must not lead out of it, here to a private file.
    #[cfg(unix)]
    #[test]
    fn links_stay_out() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let d = std::env::temp_dir().join(format!("pelican-down-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (src, out) = (d.join("src/deno-x/bin"), d.join("new-deno/out"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let key = d.join("key");
        std::fs::write(&key, "secret").unwrap();
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        // packed as deno-x/bin/deno -> ../../../../key, which leads to it once unpacked
        symlink("../../../../key", src.join("deno")).unwrap();
        let pack = d.join("pack.tar");
        assert!(Command::new("tar").arg("-cf").arg(&pack).arg("-C").arg(d.join("src")).arg("deno-x").status().unwrap().success());
        assert!(unpack(&pack, &out, "deno", false));
        assert!(std::fs::symlink_metadata(out.join("deno-x/bin/deno")).unwrap().file_type().is_symlink());
        assert!(ready(&out, "deno", "deno").is_err());
        // and one at the top, straight to it
        symlink(&key, out.join("deno")).unwrap();
        assert!(ready(&out, "deno", "deno").is_err());
        assert_eq!(std::fs::metadata(&key).unwrap().permissions().mode() & 0o777, 0o600);
        // a plain file is taken, and made executable
        std::fs::write(out.join("deno-x/yt-dlp"), "x").unwrap();
        let f = ready(&out, "yt-dlp", "yt-dlp").unwrap();
        assert_eq!(std::fs::metadata(f).unwrap().permissions().mode() & 0o777, 0o755);
        let _ = std::fs::remove_dir_all(d);
    }
    /// Fetches the real helper for this computer into a scratch folder
    /// (network; run with `cargo test -- --ignored live_install`).
    #[test]
    #[ignore]
    fn live_install() {
        let d = std::env::temp_dir().join(format!("pelican-down-helper-{}", std::process::id()));
        std::env::set_var("PELICAN_DOWN_HOME", &d);
        std::env::set_var("PATH", "/usr/bin:/bin");
        super::work(&Default::default(), &|_| {}).unwrap();
        for p in &super::PARTS {
            let f = d.join("tools").join(super::exe(p.exe));
            let ok = std::process::Command::new(&f).arg(if p.exe == "ffmpeg" { "-version" } else { "--version" }).output().unwrap();
            assert!(ok.status.success(), "{} does not run", p.exe);
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

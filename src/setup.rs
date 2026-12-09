//! Puts the program on this computer, and takes it off again. For one person, so
//! Windows asks for no permission. The setup file is the program itself under
//! another name.
use crate::look::{self, button, card, foot, mark, pal, primary, quiet, strong, switch_row};
use crate::{model::is_link, platform, server};
use eframe::egui::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NAME: &str = "Pelican Down";
const EXE: &str = "pelican-down.exe";

#[derive(Clone, Copy, PartialEq)]
pub enum Job {
    Install,
    Uninstall,
}

/// What this start is for, when it's not a normal one.
pub fn wanted(args: &[String]) -> Option<Job> {
    let has = |n: &str| args.iter().any(|a| a.eq_ignore_ascii_case(n));
    if has("--uninstall") {
        return Some(Job::Uninstall);
    }
    let me = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).unwrap_or_default();
    // a link or a browser never starts the setup
    (has("--install") || me.starts_with("pelican-down-setup") && !args.iter().any(|a| is_link(a) || a == "--screenshot")).then_some(Job::Install)
}

/// Only tests change the place, so they leave this computer as it was.
fn test_root() -> Option<PathBuf> {
    std::env::var_os("PELICAN_DOWN_SETUP").map(PathBuf::from)
}
fn folder() -> PathBuf {
    test_root().unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs")).join(NAME)
}
fn key() -> String {
    format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PelicanDown{}", if test_root().is_some() { ".test" } else { "" })
}

fn reg(a: &[&str]) -> bool {
    platform::quiet(Command::new("reg").args(a)).status().is_ok_and(|s| s.success())
}
/// Runs a small script; its values go in the environment, never in its text.
fn script(text: &str, vars: &[(&str, &Path)]) -> bool {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", text]);
    for (k, v) in vars {
        c.env(k, v);
    }
    platform::quiet(&mut c).status().is_ok_and(|s| s.success())
}
const PLACES: &str = "$s=New-Object -ComObject WScript.Shell; if($env:PELICAN_DOWN_SETUP){$m=\"$env:PELICAN_DOWN_SETUP\\Start\";$d=\"$env:PELICAN_DOWN_SETUP\\Desktop\"; [void](New-Item -ItemType Directory -Force $m,$d)}else{$m=$s.SpecialFolders.Item('Programs');$d=$s.SpecialFolders.Item('Desktop')}; $n='\\Pelican Down.lnk'; ";

/// An icon file made of the pictures we have.
fn ico() -> Vec<u8> {
    let all: [(u8, &[u8]); 4] = [
        (16, include_bytes!("../browser-addon/icon16.png")),
        (32, include_bytes!("../browser-addon/icon32.png")),
        (48, include_bytes!("../browser-addon/icon48.png")),
        (128, include_bytes!("../browser-addon/icon128.png")),
    ];
    let mut v = vec![0, 0, 1, 0, all.len() as u8, 0];
    let mut at = 6 + 16 * all.len() as u32;
    for (n, b) in all {
        v.extend([n, n, 0, 0, 1, 0, 32, 0]);
        v.extend((b.len() as u32).to_le_bytes());
        v.extend(at.to_le_bytes());
        at += b.len() as u32;
    }
    for (_, b) in all {
        v.extend(b);
    }
    v
}

fn install(desktop: bool) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Pelican Down cannot make the folder. {e}"))?;
    let exe = dir.join(EXE);
    if !server::close_running() {
        return Err("Pelican Down is open. Exit Pelican Down. Then try again.".into());
    }
    if me.canonicalize().ok() != exe.canonicalize().ok() || !exe.exists() {
        let new = dir.join("new.tmp");
        std::fs::copy(&me, &new).map_err(|e| format!("Pelican Down cannot copy the program. {e}"))?;
        // the old one may need a moment to end
        let mut r = Ok(());
        for _ in 0..25 {
            r = std::fs::rename(&new, &exe);
            if r.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if let Err(e) = r {
            let _ = std::fs::remove_file(&new);
            return Err(format!("Pelican Down is open. Exit Pelican Down. Then try again. {e}"));
        }
    }
    let icon = dir.join("pelican-down.ico");
    std::fs::write(&icon, ico()).map_err(|e| format!("Pelican Down cannot copy the icon. {e}"))?;
    let text = format!("{PLACES}foreach($f in @($m{})){{$l=$s.CreateShortcut($f+$n);$l.TargetPath=$env:PELICAN_DOWN_EXE;$l.WorkingDirectory=$env:PELICAN_DOWN_DIR;$l.IconLocation=$env:PELICAN_DOWN_ICO;$l.Save()}}", if desktop { ",$d" } else { "" });
    if !script(&text, &[("PELICAN_DOWN_EXE", &exe), ("PELICAN_DOWN_DIR", &dir), ("PELICAN_DOWN_ICO", &icon)]) {
        return Err("Pelican Down cannot make the Start menu entry.".into());
    }
    let k = key();
    let path = exe.display().to_string();
    let size = (std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0) / 1024).to_string();
    let (un, quiet_un) = (format!("\"{path}\" --uninstall"), format!("\"{path}\" --uninstall /S"));
    for (n, t, v) in [
        ("DisplayName", "REG_SZ", NAME),
        ("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION")),
        ("Publisher", "REG_SZ", NAME),
        ("DisplayIcon", "REG_SZ", &icon.display().to_string()),
        ("InstallLocation", "REG_SZ", &dir.display().to_string()),
        ("UninstallString", "REG_SZ", &un),
        ("QuietUninstallString", "REG_SZ", &quiet_un),
        ("EstimatedSize", "REG_DWORD", &size),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ] {
        if !reg(&["add", &k, "/v", n, "/t", t, "/f", "/d", v]) {
            return Err("Windows refused the entry in its list of apps.".into());
        }
    }
    // a start with Windows now starts this copy
    if test_root().is_none() && platform::startup().is_some() {
        platform::set_startup(Some(&exe));
    }
    Ok(())
}

/// `data` = also the list, the settings and the video helper.
fn uninstall(data: bool) -> Result<(), String> {
    let dir = folder();
    let exe = dir.join(EXE);
    if !server::close_running() {
        return Err("Pelican Down is open. Exit Pelican Down. Then try again.".into());
    }
    script(&format!("{PLACES}foreach($f in @($m,$d)){{if((Test-Path -LiteralPath ($f+$n)) -and $s.CreateShortcut($f+$n).TargetPath -eq $env:PELICAN_DOWN_EXE){{Remove-Item -LiteralPath ($f+$n)}}}}"), &[("PELICAN_DOWN_EXE", &exe)]);
    reg(&["delete", &key(), "/f"]);
    if test_root().is_none() {
        let mine = exe.display().to_string().to_lowercase();
        if platform::startup().is_some_and(|s| s.to_lowercase().contains(&mine)) {
            platform::set_startup(None);
        }
        platform::unregister_host(&exe);
    }
    if data {
        let d = platform::data_dir();
        if d.join("token").is_file() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("Pelican Down cannot delete its data. {e}"))?;
        }
    }
    // a program cannot delete itself while it runs; the folder goes only when it's empty
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let f = |n: &str| dir.join(n).display().to_string();
        let mut c = Command::new("cmd");
        c.current_dir(std::env::temp_dir()).raw_arg(format!("/S /C \"ping -n 4 127.0.0.1 >nul & del /q \"{}\" \"{}\" & rmdir \"{}\"\"", f(EXE), f("pelican-down.ico"), dir.display()));
        platform::quiet(&mut c).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

type Answer = Arc<Mutex<Option<Result<(), String>>>>;
struct Window {
    job: Job,
    desktop: bool,
    data: bool,
    busy: bool,
    answer: Answer,
    shot: Option<PathBuf>,
    frames: u32,
}

pub fn run(job: Job, args: &[String], shot: Option<PathBuf>) -> eframe::Result {
    if shot.is_none() && args.iter().any(|a| a.eq_ignore_ascii_case("/S")) {
        let r = match job {
            Job::Install => install(false),
            Job::Uninstall => uninstall(false),
        };
        // an update from inside the app starts the new version when it's in place
        if r.is_ok() && matches!(job, Job::Install) && args.iter().any(|a| a == "--start") {
            let _ = Command::new(folder().join(EXE)).current_dir(folder()).spawn();
        }
        std::process::exit(r.is_err() as i32);
    }
    let (px, w, h) = platform::icon();
    let vp = ViewportBuilder::default()
        .with_title(if job == Job::Install { "Pelican Down setup" } else { "Uninstall Pelican Down" })
        .with_inner_size([460.0, 330.0])
        .with_resizable(false)
        .with_maximize_button(false)
        .with_icon(IconData { rgba: px, width: w, height: h });
    eframe::run_native("pelican-down-setup", eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() }, Box::new(move |cc| {
        look::fonts(&cc.egui_ctx, shot.is_some());
        look::theme(&cc.egui_ctx, if shot.is_none() { 0 } else { 1 }, 13.0);
        Ok(Box::new(Window { job, desktop: true, data: false, busy: false, answer: Default::default(), shot, frames: 0 }))
    }))
}

impl Window {
    fn begin(&mut self, ctx: &Context) {
        self.busy = true;
        *self.answer.lock().unwrap() = None;
        let (job, desktop, data, a, ctx) = (self.job, self.desktop, self.data, self.answer.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = match job {
                Job::Install => install(desktop),
                Job::Uninstall => uninstall(data),
            };
            *a.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }
}
impl eframe::App for Window {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let answer = self.answer.lock().unwrap().clone();
        if answer.is_some() {
            self.busy = false;
        }
        let done = matches!(answer, Some(Ok(())));
        let install = self.job == Job::Install;
        CentralPanel::default().frame(Frame::NONE.fill(look::of(ctx.style().visuals.dark_mode).page).inner_margin(Margin::same(18))).show(ctx, |ui| {
            let p = pal(ui);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                mark(ui.painter(), r, p);
                ui.vertical(|ui| {
                    ui.add_space(1.0);
                    ui.label(strong(NAME, look::size(ui, look::SECTION)));
                    quiet(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
                });
            });
            ui.add_space(8.0);
            card(ui, |ui| match (&answer, install) {
                (Some(Ok(())), true) => {
                    ui.label(strong("Pelican Down is installed.", look::size(ui, look::CARD)));
                    quiet(ui, "You can find it in the Start menu.");
                }
                (Some(Ok(())), false) => {
                    ui.label(strong("Pelican Down is uninstalled.", look::size(ui, look::CARD)));
                    quiet(ui, "Your downloaded files are not changed.");
                }
                (_, true) => {
                    quiet(ui, "Folder");
                    ui.add(Label::new(folder().display().to_string()).wrap());
                    ui.add_enabled_ui(!self.busy, |ui| switch_row(ui, &mut self.desktop, "Add to the desktop"));
                    quiet(ui, "If Pelican Down is open, this closes it. Active downloads stop.");
                }
                (_, false) => {
                    ui.label("Delete Pelican Down from this computer?");
                    ui.add_enabled_ui(!self.busy, |ui| switch_row(ui, &mut self.data, "Delete the list and settings"));
                    quiet(ui, "Your downloaded files stay. If Pelican Down is open, this closes it.");
                }
            });
            if let Some(Err(m)) = &answer {
                ui.add(Label::new(RichText::new(m).color(p.bad)).wrap());
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                foot(ui, |ui| {
                    if done {
                        if install && primary(ui, true, "Open Pelican Down") {
                            let exe = folder().join(EXE);
                            // the installed copy starts as it always will
                            let _ = Command::new(exe).current_dir(folder()).spawn();
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        if button(ui, "Close") {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        return;
                    }
                    let t = match (install, self.busy) {
                        (true, false) => "Install",
                        (true, true) => "Installing...",
                        (false, false) => "Uninstall",
                        (false, true) => "Uninstalling...",
                    };
                    if primary(ui, !self.busy, t) {
                        self.begin(ctx);
                    }
                    if look::button_if(ui, !self.busy, "Cancel") {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            });
        });
        if let Some(f) = self.shot.clone() {
            self.frames += 1;
            if self.frames == 3 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let Some(i) = img {
                let b: Vec<u8> = i.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ = image::save_buffer(&f, &b, i.width() as u32, i.height() as u32, image::ColorType::Rgba8);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_file() {
        let v = super::ico();
        let at = u32::from_le_bytes([v[18], v[19], v[20], v[21]]) as usize;
        assert_eq!(&v[at + 1..at + 4], b"PNG");
    }
}

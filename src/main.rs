#![cfg_attr(windows, windows_subsystem = "windows")]
mod chrome;
mod demo;
mod dialogs;
mod engine;
mod grabber;
mod helper;
mod look;
mod model;
mod net;
mod openpgp;
mod platform;
mod server;
mod setup;
mod ui;
mod update;
mod video;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a.starts_with("chrome-extension://")) {
        server::native_host();
        return Ok(());
    }
    let val = |n: &str| args.iter().position(|a| a == n).and_then(|p| args.get(p + 1).cloned());
    let shot = val("--screenshot").map(PathBuf::from);
    let screen = val("--screen").unwrap_or_default();
    let demo = shot.is_some();
    let dark = args.iter().any(|a| a == "--dark");
    let job = match screen.as_str() {
        "setup" => Some(setup::Job::Install),
        "uninstall" => Some(setup::Job::Uninstall),
        _ => setup::wanted(&args),
    };
    if let Some(j) = job {
        return setup::run(j, &args, shot);
    }
    let tray = args.iter().any(|a| a.eq_ignore_ascii_case("/tray"));

    if !demo {
        platform::unquarantine_self();
        if !tray {
            server::replace_older();
        }
        dialogs::refresh_addon();
    }
    let e = engine::Engine::new(demo);
    if !demo {
        let inc = server::parse_args(&args);
        if !server::start(&e) && server::forward(&e.token, &inc) {
            return Ok(()); // a copy is already running and took the command
        }
        e.start_ticker();
        helper::watch(&e);
        update::watch(&e);
        watch_clipboard(&e);
        if !inc.show {
            server::accept(&e, inc);
        }
    }

    let (px, w, h) = platform::icon();
    let mut vp = egui::ViewportBuilder::default()
        .with_title(if demo { "Pelican Down (check)" } else { platform::TITLE })
        .with_inner_size(if demo && !matches!(screen.as_str(), "" | "simple" | "wide") { [900.0, 620.0] } else if demo && screen.is_empty() { [800.0, 440.0] } else { [1280.0, 720.0] })
        .with_min_inner_size([560.0, 340.0])
        .with_icon(egui::IconData { rgba: px, width: w, height: h });
    vp = platform::own_title_bar(vp);
    if demo {
        vp = vp.with_active(false);
        #[cfg(windows)]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    if tray && !demo {
        vp = vp.with_active(false);
    }
    #[allow(unused_mut)]
    let mut opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    let e2 = e.clone();
    eframe::run_native("pelican-down", opts, Box::new(move |cc| {
        let mut a = ui::App::new(cc, e2, shot, &screen);
        a.hide_first = tray && !demo;
        if demo {
            // screenshots for the README and the website: light, or dark with --dark
            a.shot_theme = if dark { 2 } else { 1 };
            a.opts.theme = a.shot_theme;
            a.set_look(&cc.egui_ctx);
        }
        Ok(Box::new(a))
    }))?;
    e.stop_all();
    e.save();
    Ok(())
}

fn watch_clipboard(e: &std::sync::Arc<engine::Engine>) {
    let e = e.clone();
    std::thread::spawn(move || {
        let mut last = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(800));
            if !e.state().options.clipboard {
                continue;
            }
            let Ok(t) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) else { continue };
            if t == last {
                continue;
            }
            last = t.clone();
            let t = t.trim().to_string();
            if !model::is_link(&t) {
                continue;
            }
            let wanted = {
                let o = &e.state().options;
                let host = model::host_of(&t);
                model::ext_in(&model::name_from_url(&t), &o.auto_exts) && !model::addr_in(&t, &o.skip_addrs) && !o.skip_sites.split_whitespace().any(|s| model::site_matches(s, &host))
            };
            if wanted {
                e.push(engine::Ev::Add(engine::Incoming { url: t, ..Default::default() }));
                platform::show(true);
            }
        }
    });
}

//! The Settings and Schedule windows: a side list and one page of cards.
use super::*;
use crate::look::{button, button_if, caption, card, foot, nav, primary, quiet, row, seg, strong, switch, switch_row, table};
use crate::model::Options;
use crate::ui::move_in_queue;

/// Small windows opened from a settings page.
pub(super) enum Sub {
    Cat(Option<usize>, Category),
    Conn(Option<usize>, String, u32),
    Login(Option<usize>, Login),
}

const PAGES: [(&str, &str); 9] = [
    ("Settings", "General"), ("Types", "File types"), ("Folder", "Folders"), ("All", "Downloads"), ("Speed", "Connection"),
    ("Globe", "Proxy"), ("Key", "Sign-in"), ("Link", "Dial-up and VPN"), ("Sound", "Sounds"),
];

/// A side list and a page beside it, over the whole window.
fn panes<T>(ui: &mut Ui, t: &mut T, side: impl FnOnce(&mut Ui, &mut T), page: impl FnOnce(&mut Ui, &mut T)) {
    let full = ui.available_rect_before_wrap();
    ui.allocate_rect(full, Sense::hover());
    let p = crate::look::pal(ui);
    let (l, r) = full.split_left_right_at_x(full.left() + 176.0);
    ui.painter().rect_filled(l, 0.0, p.side);
    let mut a = ui.new_child(UiBuilder::new().id_salt("side").max_rect(l.shrink(8.0)));
    a.spacing_mut().item_spacing.y = 2.0;
    side(&mut a, t);
    let mut b = ui.new_child(UiBuilder::new().id_salt("page").max_rect(r.shrink2(vec2(16.0, 12.0))));
    b.set_clip_rect(r.intersect(ui.clip_rect()));
    page(&mut b, t);
}
/// The page's cards; the last row of the window stays below them.
fn cards(ui: &mut Ui, id: impl std::hash::Hash, add: impl FnOnce(&mut Ui)) {
    let h = (ui.available_height() - 46.0).max(80.0);
    ScrollArea::vertical().id_salt(id).max_height(h).min_scrolled_height(h).auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.spacing_mut().item_spacing.y = 8.0;
        add(ui);
    });
}
fn num<N: egui::emath::Numeric>(ui: &mut Ui, v: &mut N, r: std::ops::RangeInclusive<N>) -> bool {
    ui.add_sized([64.0, 26.0], DragValue::new(v).range(r)).changed()
}
fn num_row<N: egui::emath::Numeric>(ui: &mut Ui, t: &str, unit: &str, v: &mut N, r: std::ops::RangeInclusive<N>) -> bool {
    row(ui, t, 140.0, |ui| {
        if !unit.is_empty() {
            quiet(ui, unit);
        }
        num(ui, v, r)
    })
}
/// A choice of names, as a drop-down at the right.
fn pick_row(ui: &mut Ui, t: &str, w: f32, v: &mut String, all: &[&str]) -> bool {
    row(ui, t, w, |ui| {
        let old = v.clone();
        ComboBox::from_id_salt(t).selected_text(v.as_str()).width(w - 10.0).show_ui(ui, |ui| {
            for a in all {
                ui.selectable_value(v, a.to_string(), *a);
            }
        });
        *v != old
    })
}
fn pick_theme(ui: &mut Ui, v: &mut u8) {
    let t = match v { 1 => "Light", 2 => "Dark", _ => "Follow the system" };
    row(ui, &format!("Theme: {t}"), 92.0, |ui| crate::look::theme_toggle(ui, v));
}
fn area(ui: &mut Ui, id: &str, v: &mut String, h: f32) {
    ScrollArea::vertical().id_salt(id).max_height(h + 4.0).show(ui, |ui| {
        ui.add(TextEdit::multiline(v).desired_rows(((h - 12.0) / 16.0) as usize).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 6)));
    });
}
fn limits(ui: &mut Ui, o: &mut Options) {
    card(ui, |ui| {
        switch_row(ui, &mut o.quota_on, "Use a download limit");
        ui.add_enabled_ui(o.quota_on, |ui| {
            num_row(ui, "Maximum", "MB", &mut o.quota_mb, 0..=10_000_000);
            num_row(ui, "In", "hours", &mut o.quota_hours, 0..=720);
            switch_row(ui, &mut o.quota_warn, "Tell me before downloads stop");
        });
    });
}

impl App {
    /// What you change applies at once.
    pub(super) fn options(&mut self, ui: &mut Ui, d: &mut OptD) -> bool {
        let mut keep = true;
        let mut o = self.opts.clone();
        panes(
            ui,
            d,
            |ui, d| {
                for (k, (icon, t)) in PAGES.iter().enumerate() {
                    if nav(ui, icon, t, d.tab == k, false).clicked() {
                        d.tab = k;
                        d.row = None;
                    }
                }
            },
            |ui, d| {
                let k = d.tab.min(8);
                ui.label(strong(PAGES[k].1, look::size(ui, look::SECTION)));
                cards(ui, ("page", k), |ui| match k {
                    0 => self.opt_general(ui, &mut o),
                    1 => opt_types(ui, &mut o),
                    2 => opt_save(ui, d, &mut o),
                    3 => opt_downloads(ui, &mut o),
                    4 => opt_conn(ui, d, &mut o),
                    5 => opt_proxy(ui, d, &mut o),
                    6 => opt_logins(ui, d, &mut o),
                    7 => opt_dial(ui, d, &mut o),
                    _ => opt_sounds(ui, &mut o),
                });
                foot(ui, |ui| {
                    keep = !primary(ui, true, "Close");
                });
            },
        );
        sub_window(ui, d, &mut o);
        if o != self.opts {
            self.set_opts(o);
        }
        keep
    }

    fn opt_general(&mut self, ui: &mut Ui, o: &mut Options) {
        card(ui, |ui| {
            caption(ui, "Browser");
            row(ui, "Browser add-on", 90.0, |ui| {
                if button(ui, "Set up") {
                    self.open(Kind::Addon);
                }
            });
            switch_row(ui, &mut o.browser_capture, "Take downloads from browsers");
            ui.add_enabled_ui(o.browser_capture, |ui| {
                for b in &mut o.browsers {
                    switch_row(ui, &mut b.1, &b.0);
                }
            });
            switch_row(ui, &mut o.panels, "Show the download bar on videos");
            ui.add_enabled_ui(o.panels, |ui| {
                switch_row(ui, &mut o.video_ready, "Prepare video download options before I click");
                ui.add_enabled_ui(o.video_ready, |ui| {
                    row(ui, "Start preparing", 300.0, |ui| {
                        crate::look::seg(ui, &mut o.video_ready_after, &[(0u32, "As soon as found"), (1, "After 1 s"), (3, "3 s"), (5, "5 s")])
                    });
                });
            });
            switch_row(ui, &mut o.insta_sign_in, "Use my browser's sign-in for Instagram videos");
            switch_row(ui, &mut o.link_menu, "Show the command in the right-click menu");
        });
        card(ui, |ui| {
            caption(ui, "View");
            pick_theme(ui, &mut o.theme);
            row(ui, "Text size", 300.0, |ui| seg(ui, &mut o.font, &[(12.0, "Small"), (13.0, "Normal"), (14.0, "Large"), (16.0, "Extra large")]));
            row(ui, "Buttons", 220.0, |ui| seg(ui, &mut o.big_toolbar, &[(true, "Icon and word"), (false, "Icon only")]));
            let sorts: [(Option<(usize, bool)>, &str); 6] = [(None, "Date added"), (Some((0, true)), "Name"), (Some((2, true)), "Size"), (Some((3, true)), "Status"), (Some((6, true)), "Last try"), (Some((7, true)), "Note")];
            let now = sorts.iter().find(|s| s.0.map(|x| x.0) == self.sort.map(|x| x.0)).map_or("Date added", |s| s.1);
            row(ui, "Sort the list by", 150.0, |ui| {
                ComboBox::from_id_salt("sort-by").selected_text(now).width(140.0).show_ui(ui, |ui| {
                    for (k, t) in sorts {
                        if ui.selectable_label(t == now, t).clicked() {
                            self.sort = k;
                        }
                    }
                });
            });
            row(ui, "Columns in the list", 90.0, |ui| {
                if button(ui, "Choose") {
                    self.open(Kind::Columns);
                }
            });
            switch_row(ui, &mut o.show_categories, "Wide side list");
            switch_row(ui, &mut o.details, "Details panel");
            switch_row(ui, &mut o.drop_target, "Drop target");
            row(ui, "Language", 150.0, |ui| quiet(ui, "English"));
        });
        card(ui, |ui| {
            caption(ui, "Keys");
            let all = ["Alt", "Ctrl", "Shift", "None"];
            pick_row(ui, "Hold to prevent a download", 110.0, &mut o.prevent_key, &all);
            pick_row(ui, "Hold to force a download", 110.0, &mut o.force_key, &all);
        });
        card(ui, |ui| {
            caption(ui, crate::platform::OS);
            switch_row(ui, &mut o.run_at_startup, if cfg!(windows) { "Start with Windows" } else { "Start when I log in" });
            switch_row(ui, &mut o.close_to_tray, crate::platform::KEEP_RUNNING);
            switch_row(ui, &mut o.clipboard, "Add addresses from the clipboard");
            row(ui, "Turn off the computer later", 120.0, |ui| {
                if button(ui, "Cancel shutdown") {
                    crate::platform::cancel_shutdown();
                }
            });
            row(ui, "Stop every download and close Pelican Down", 90.0, |ui| {
                if button(ui, "Quit") {
                    self.quit();
                }
            });
        });
        card(ui, |ui| {
            caption(ui, "Updates");
            switch_row(ui, &mut o.update_check, "Look for new versions of Pelican Down");
            let s = crate::update::status();
            let line = if !s.doing.is_empty() {
                s.doing.clone()
            } else if s.checking {
                "Looking for updates...".into()
            } else if !s.error.is_empty() {
                s.error.clone()
            } else if let Some(r) = &s.newer {
                format!("Version {} is out.", r.version)
            } else if s.checked {
                "This is the latest version.".into()
            } else {
                String::new()
            };
            if s.checking || crate::update::busy() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
            ui.horizontal(|ui| {
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                if !line.is_empty() {
                    quiet(ui, line);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = s.checking || crate::update::busy();
                    if let Some(r) = s.newer.as_ref().filter(|_| !busy) {
                        if button(ui, if crate::update::can_install(r) { "Update now" } else { "Open download page" }) {
                            crate::update::install(&self.e, ui.ctx());
                        }
                    } else if button_if(ui, !busy, "Check for updates") {
                        crate::update::check(&self.e, false);
                    }
                });
            });
            // a row of their own, below the version and its update button
            ui.horizontal(|ui| {
                if button(ui, "Website") {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(crate::update::SITE));
                }
                if button(ui, "Shortcuts") {
                    self.open(Kind::Note(crate::ui::SHORTCUTS.into()));
                }
                if button(ui, "About") {
                    self.open(Kind::About);
                }
            });
        });
        card(ui, |ui| {
            caption(ui, "Reset");
            // asked twice, so one click can't undo every choice
            let ask = Id::new("reset-settings");
            let asking = ui.data(|d| d.get_temp::<bool>(ask).unwrap_or(false));
            row(ui, if asking { "Reset every setting to how it came? Your categories and their folders, sign-ins and address history stay." } else { "Reset all settings to their defaults" }, 220.0, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !asking {
                        if button(ui, "Reset to defaults") {
                            ui.data_mut(|d| d.insert_temp(ask, true));
                        }
                        return;
                    }
                    if button(ui, "Cancel") {
                        ui.data_mut(|d| d.insert_temp(ask, false));
                    }
                    if primary(ui, true, "Reset") {
                        *o = reset_keeping_yours(o);
                        ui.data_mut(|d| d.insert_temp(ask, false));
                    }
                });
            });
        });
    }
}

/// Every setting back to how it came, except what the person made: categories and their folders,
/// saved sign-ins, and the address history.
pub fn reset_keeping_yours(o: &Options) -> Options {
    Options { categories: o.categories.clone(), logins: o.logins.clone(), history: o.history.clone(), ..Options::default() }
}

fn opt_types(ui: &mut Ui, o: &mut Options) {
    let def = |ui: &mut Ui, t: &str, v: &mut String, d: fn(Options) -> String| {
        row(ui, t, 90.0, |ui| {
            if button(ui, "Default") {
                *v = d(Options::default());
            }
        });
    };
    card(ui, |ui| {
        def(ui, "Download these file types automatically", &mut o.auto_exts, |o| o.auto_exts);
        area(ui, "exts", &mut o.auto_exts, 68.0);
    });
    card(ui, |ui| {
        def(ui, "Do not download from these sites", &mut o.skip_sites, |o| o.skip_sites);
        area(ui, "sites", &mut o.skip_sites, 52.0);
        quiet(ui, "Put a space between names.");
    });
    card(ui, |ui| {
        ui.label("Do not download these addresses");
        area(ui, "addrs", &mut o.skip_addrs, 68.0);
        quiet(ui, "One address on each line. Use * for any text.");
    });
}

fn opt_save(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    card(ui, |ui| {
        let names: Vec<String> = o.categories.iter().map(|c| c.name.clone()).collect();
        d.cat = d.cat.min(names.len().saturating_sub(1));
        let mut cur = names.get(d.cat).cloned().unwrap_or_default();
        row(ui, "Type", 310.0, |ui| {
            if button(ui, "Add") {
                d.sub = Some(Sub::Cat(None, Category { remember: true, ..Default::default() }));
            }
            if button_if(ui, cur != "General", "Edit") {
                d.sub = Some(Sub::Cat(Some(d.cat), o.categories[d.cat].clone()));
            }
            ComboBox::from_id_salt("cat").selected_text(cur.as_str()).width(150.0).show_ui(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    if ui.selectable_value(&mut cur, n.clone(), n).clicked() {
                        d.cat = k;
                    }
                }
            });
        });
        let Some(c) = o.categories.get_mut(d.cat) else { return };
        quiet(ui, if c.name == "General" { "All other file types" } else { c.exts.as_str() });
        path_field(ui, "Folder", &mut c.dir);
        switch_row(ui, &mut c.remember, "Use the last folder again");
    });
    card(ui, |ui| {
        path_field(ui, "Temporary", &mut o.temp);
        quiet(ui, "Pelican Down keeps file parts here. Finish all downloads before you change it.");
        switch_row(ui, &mut o.server_time, "Use the file date from the server");
    });
}

fn opt_downloads(ui: &mut Ui, o: &mut Options) {
    card(ui, |ui| {
        caption(ui, "Windows");
        switch_row(ui, &mut o.show_info, "Ask before a download starts");
        switch_row(ui, &mut o.show_progress, "Show progress");
        ui.add_enabled_ui(o.show_progress, |ui| switch_row(ui, &mut o.progress_minimized, "Keep progress behind other windows"));
        switch_row(ui, &mut o.show_complete, "Tell me when a download is done");
        switch_row(ui, &mut o.queue_panel, "Ask for a queue when I add a batch");
        quiet(ui, "Queues do not use these settings.");
    });
    card(ui, |ui| {
        caption(ui, "Same again");
        row(ui, "File exists", 220.0, |ui| seg(ui, &mut o.duplicate, &[(0, "Add a number"), (1, "Replace")]));
        row(ui, "Address is in the list", 220.0, |ui| seg(ui, &mut o.dup_link, &[(0, "Ask"), (1, "Add again"), (2, "Continue")]));
        switch_row(ui, &mut o.ignore_modified, "Continue a file that has a new date");
    });
    card(ui, |ui| {
        caption(ui, "Virus scan");
        file_field(ui, "Program", &mut o.virus_exe);
        field(ui, "Parameters", &mut o.virus_args);
        field(ui, "File types", &mut o.virus_exts);
    });
    card(ui, |ui| {
        caption(ui, "Browser name sent to servers");
        ui.add(edit(&mut o.user_agent).desired_width(f32::INFINITY));
    });
}

fn opt_conn(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    card(ui, |ui| {
        let mut v = o.max_conn.to_string();
        if pick_row(ui, "Connections for each file", 90.0, &mut v, &["1", "2", "4", "8", "16", "24", "32"]) {
            o.max_conn = v.parse().unwrap_or(8);
        }
        num_row(ui, "Wait for an answer", "seconds", &mut o.timeout, 1..=600);
        num_row(ui, "Tries", "", &mut o.retries, 0..=1000);
    });
    card(ui, |ui| {
        caption(ui, "Other numbers for these servers");
        let rows: Vec<(&str, &str)> = o.conn_exceptions.lines().map(|l| l.split_once(char::is_whitespace).unwrap_or((l, "1"))).collect();
        let dbl = table(ui, "conn", 78.0, &[("Server", 3.0), ("Connections", 1.0)], rows.len(), &mut d.row, |r, c| if c == 0 { rows[r].0 } else { rows[r].1 }.trim().into());
        let sel = d.row.filter(|k| *k < rows.len());
        let open = sel.map(|k| Sub::Conn(sel, rows[k].0.into(), rows[k].1.trim().parse().unwrap_or(1)));
        let mut del = false;
        ui.horizontal(|ui| {
            if button(ui, "Add") {
                d.sub = Some(Sub::Conn(None, String::new(), 1));
            }
            if button_if(ui, sel.is_some(), "Edit") || dbl {
                if let Some(s) = open {
                    d.sub = Some(s);
                }
            }
            del = button_if(ui, sel.is_some(), "Delete");
        });
        if del {
            let keep: Vec<&str> = o.conn_exceptions.lines().enumerate().filter(|(k, _)| Some(*k) != sel).map(|x| x.1).collect();
            o.conn_exceptions = keep.join("\n");
            d.row = None;
        }
    });
    limits(ui, o);
}

fn opt_proxy(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    card(ui, |ui| {
        seg(ui, &mut o.proxy, &[(ProxyMode::None, "No proxy"), (ProxyMode::System, "System proxy"), (ProxyMode::Script, "Script"), (ProxyMode::Manual, "Manual")]);
        match o.proxy {
            ProxyMode::None => {
                quiet(ui, "Pelican Down connects directly.");
            }
            ProxyMode::System => {
                quiet(
                    ui,
                    match d.sys.get_or_insert_with(platform::system_proxy) {
                        Some((h, p)) => format!("{} uses {h}:{p}.", crate::platform::OS),
                        None => format!("{} does not use a proxy now.", crate::platform::OS),
                    },
                );
            }
            ProxyMode::Script => {
                field(ui, "Address", &mut o.proxy_script);
            }
            ProxyMode::Manual => {
                let all: Vec<String> = ["http", "https", "socks4", "socks5", "socks5h"].iter().map(|s| s.to_string()).collect();
                combo(ui, "pt", "Type", &mut o.proxy_type, &all);
                field(ui, "Server", &mut o.proxy_host);
                num_row(ui, "Port", "", &mut o.proxy_port, 1..=65535);
                field(ui, "User", &mut o.proxy_user);
                secret(ui, "Password", &mut o.proxy_pass.0);
                field(ui, "Not for sites", &mut o.proxy_skip);
                switch_row(ui, &mut o.proxy_http, "Use for http");
                switch_row(ui, &mut o.proxy_https, "Use for https");
                if button(ui, "Copy the system proxy") {
                    if let Some((h, port)) = platform::system_proxy() {
                        o.proxy_host = h;
                        o.proxy_port = port;
                    }
                }
            }
        }
    });
    card(ui, |ui| {
        switch_row(ui, &mut o.proxy_retry, "If a browser download does not connect, try the system proxy");
        switch_row(ui, &mut o.ftp_pasv, "Use FTP passive mode");
        quiet(ui, "FTP does not use the proxy.");
    });
}

fn opt_logins(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    card(ui, |ui| {
        let l = &o.logins;
        let dbl = table(ui, "logins", 250.0, &[("Site", 3.0), ("User", 2.0), ("Password", 1.0)], l.len(), &mut d.row, |r, c| match c {
            0 => l[r].site.clone(),
            1 => l[r].user.clone(),
            _ => "\u{2022}\u{2022}\u{2022}\u{2022}".into(),
        });
        let sel = d.row.filter(|k| *k < l.len());
        ui.horizontal(|ui| {
            if button(ui, "Add") {
                d.sub = Some(Sub::Login(None, Login::default()));
            }
            if let (true, Some(k)) = (button_if(ui, sel.is_some(), "Edit") || dbl, sel) {
                d.sub = Some(Sub::Login(sel, o.logins[k].clone()));
            }
            if let (true, Some(k)) = (button_if(ui, sel.is_some(), "Delete"), sel) {
                o.logins.remove(k);
                d.row = None;
            }
        });
        quiet(ui, if cfg!(windows) { "Windows encrypts these passwords for your account." } else if cfg!(target_os = "macos") { "Pelican Down encrypts these passwords with a key in your Keychain." } else { "Pelican Down encrypts these passwords with a key only your account can read." });
    });
}

fn opt_dial(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    let all = d.dial.get_or_insert_with(platform::dial_entries);
    card(ui, |ui| {
        switch_row(ui, &mut o.dial_on, "Use dial-up or VPN");
        ui.add_enabled_ui(o.dial_on, |ui| {
            combo(ui, "dial", "Connection", &mut o.dial_entry, all);
            field(ui, "User", &mut o.dial_user);
            secret(ui, "Password", &mut o.dial_pass.0);
            switch_row(ui, &mut o.dial_save, "Save the password");
            if button_if(ui, !o.dial_entry.is_empty(), "Connect") {
                let o = o.clone();
                std::thread::spawn(move || platform::dial(&o.dial_entry, &o.dial_user, &o.dial_pass.0, 1, 0));
            }
        });
    });
    card(ui, |ui| {
        ui.add_enabled_ui(o.dial_on, |ui| {
            num_row(ui, "Dial again (0 = no limit)", "times", &mut o.redial, 0..=1000);
            num_row(ui, "Wait between", "seconds", &mut o.redial_wait, 0..=3600);
        });
    });
}

fn opt_sounds(ui: &mut Ui, o: &mut Options) {
    for (on, file, t) in [
        (&mut o.sound_done_on, &mut o.sound_done, "Download is done"),
        (&mut o.sound_fail_on, &mut o.sound_fail, "Download fails"),
        (&mut o.sound_start_on, &mut o.sound_start, "Queue starts"),
        (&mut o.sound_queue_on, &mut o.sound_queue, "Queue stops"),
    ] {
        card(ui, |ui| {
            row(ui, t, 190.0, |ui| {
                switch(ui, on, t);
                if button(ui, "Play") {
                    let f = file.clone();
                    std::thread::spawn(move || platform::sound(&f));
                }
                if button(ui, "Browse") {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Sounds", if cfg!(windows) { &["wav"][..] } else { &["wav", "aiff", "aif", "mp3", "m4a", "ogg", "oga"][..] }).pick_file() {
                        *file = f.to_string_lossy().to_string();
                        *on = true;
                    }
                }
            });
            let name = file.rsplit(['\\', '/']).next().unwrap_or("");
            quiet(ui, if name.is_empty() { "System sound" } else { name });
        });
    }
}

fn sub_window(ui: &mut Ui, d: &mut OptD, o: &mut Options) {
    let Some(s) = &mut d.sub else { return };
    let mut close = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)).then_some(false);
    let mut delete = false;
    Modal::new(Id::new("optsub")).show(ui.ctx(), |ui| {
        ui.set_width(360.0);
        let (title, ok) = match s {
            Sub::Cat(k, c) => ("Type", !c.name.trim().is_empty() && !o.categories.iter().enumerate().any(|(i, x)| x.name == c.name && Some(i) != *k)),
            Sub::Conn(_, s, _) => ("Server", !s.trim().is_empty() && !s.trim().contains(char::is_whitespace)),
            Sub::Login(_, l) => ("Sign-in", !l.site.trim().is_empty()),
        };
        ui.label(strong(title, look::size(ui, look::SECTION)));
        match s {
            Sub::Cat(_, c) => {
                field(ui, "Name", &mut c.name);
                field(ui, "File types", &mut c.exts);
                field(ui, "Only from sites", &mut c.sites);
            }
            Sub::Conn(_, s, n) => {
                field(ui, "Server", s);
                num_row(ui, "Connections", "", n, 1..=32);
            }
            Sub::Login(_, l) => {
                field(ui, "Site", &mut l.site);
                field(ui, "User", &mut l.user);
                secret(ui, "Password", &mut l.pass.0);
            }
        }
        foot(ui, |ui| {
            if primary(ui, ok, "Save") {
                close = Some(true);
            }
            if button(ui, "Cancel") {
                close = Some(false);
            }
            if matches!(s, Sub::Cat(Some(_), _)) && button(ui, "Delete") {
                delete = true;
                close = Some(false);
            }
        });
    });
    let Some(save) = close else { return };
    match d.sub.take() {
        Some(Sub::Cat(Some(k), _)) if delete => {
            if k < o.categories.len() {
                o.categories.remove(k);
            }
            d.cat = o.categories.iter().position(|c| c.name == "General").unwrap_or(0);
        }
        Some(Sub::Cat(k, mut c)) if save => match k.and_then(|k| o.categories.get_mut(k)) {
            Some(x) => {
                c.dir = x.dir.clone();
                c.remember = x.remember;
                *x = c;
            }
            None => {
                c.dir = downloads_dir().join(clean_name(&c.name));
                o.categories.insert(0, c);
                d.cat = 0;
            }
        },
        Some(Sub::Conn(k, s, n)) if save => {
            let mut l: Vec<String> = o.conn_exceptions.lines().map(String::from).collect();
            let t = format!("{} {n}", s.trim());
            match k.and_then(|k| l.get_mut(k)) {
                Some(x) => *x = t,
                None => l.push(t),
            }
            o.conn_exceptions = l.join("\n");
        }
        Some(Sub::Login(k, l)) if save => match k.and_then(|k| o.logins.get_mut(k)) {
            Some(x) => *x = l,
            None => o.logins.push(l),
        },
        _ => {}
    }
}

impl App {
    pub(super) fn scheduler(&mut self, ui: &mut Ui, d: &mut SchedD) -> bool {
        let mut keep = true;
        panes(
            ui,
            d,
            |ui, d| {
                let n = d.qs.len();
                for (k, q) in d.qs.iter().enumerate() {
                    if nav(ui, if q.sync { "Sync" } else { "Wait" }, &q.name, d.sel == k, q.running).clicked() {
                        d.sel = k;
                        d.row = None;
                    }
                }
                if nav(ui, "Speed", "Download limit", d.sel >= n, false).clicked() {
                    d.sel = n;
                }
                ui.add_space(6.0);
                ui.separator();
                if nav(ui, "Add", "Add queue", false, false).clicked() {
                    d.newq = Some(format!("Queue {}", n + 1));
                }
                if d.sel > 1 && d.sel < n && nav(ui, "Delete", "Delete queue", false, false).clicked() {
                    d.removed.push(d.qs.remove(d.sel).name);
                    d.sel = 0;
                }
            },
            |ui, d| {
                let limit = d.sel >= d.qs.len();
                let title = if limit { "Download limit".to_string() } else { d.qs[d.sel].name.clone() };
                ui.horizontal(|ui| {
                    ui.label(strong(&title, look::size(ui, look::SECTION)));
                    if !limit {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| seg(ui, &mut d.tab, &[(0, "Times"), (1, "Files")]));
                    }
                });
                cards(ui, ("sched", d.sel, d.tab), |ui| {
                    if limit {
                        let mut o = self.opts.clone();
                        limits(ui, &mut o);
                        if o != self.opts {
                            self.set_opts(o);
                        }
                    } else if d.tab == 0 {
                        schedule_page(ui, &mut d.qs[d.sel]);
                    } else {
                        self.queue_files(ui, d, &title);
                    }
                });
                let running = self.e.state().queues.iter().any(|q| q.name == title && q.running);
                foot(ui, |ui| {
                    if primary(ui, true, "Save") {
                        self.apply_queues(d);
                        keep = false;
                    }
                    if button(ui, "Cancel") {
                        keep = false;
                    }
                    if running {
                        if button(ui, "Stop queue") {
                            self.e.stop_queue(&title);
                        }
                    } else if button_if(ui, !limit, "Start queue") {
                        self.apply_queues(d);
                        self.e.start_queue(&title);
                    }
                });
            },
        );
        if let Some(name) = &mut d.newq {
            let mut done = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)).then_some(false);
            Modal::new(Id::new("newq")).show(ui.ctx(), |ui| {
                ui.set_width(300.0);
                ui.label(strong("Add queue", look::size(ui, look::SECTION)));
                field(ui, "Name", name);
                foot(ui, |ui| {
                    let ok = !name.trim().is_empty() && !d.qs.iter().any(|q| q.name == *name);
                    if primary(ui, ok, "Add") {
                        done = Some(true);
                    }
                    if button(ui, "Cancel") {
                        done = Some(false);
                    }
                });
            });
            if let Some(add) = done {
                let name = d.newq.take().unwrap_or_default();
                if add {
                    d.qs.push(Queue { name, ..Default::default() });
                    d.sel = d.qs.len() - 1;
                }
            }
        }
        keep
    }
    fn queue_files(&mut self, ui: &mut Ui, d: &mut SchedD, title: &str) {
        card(ui, |ui| {
            num_row(ui, "Files at the same time", "", &mut d.qs[d.sel].max_active, 1..=32);
            let ids: Vec<u64> = self.e.state().items.iter().filter(|i| i.queue.as_deref() == Some(title)).map(|i| i.id).collect();
            table(ui, "files", 190.0, &[("Name", 3.0), ("Size", 1.2), ("Status", 1.0), ("Time left", 1.2)], ids.len(), &mut d.row, |r, c| {
                let speed = self.e.job(ids[r]).map_or(0, |j| j.speed.load(Ordering::Relaxed));
                let s = self.e.state();
                let Some(f) = s.get(ids[r]) else { return String::new() };
                match c {
                    0 => f.name.clone(),
                    1 => f.size.map(fmt_size).unwrap_or_default(),
                    2 => match f.status {
                        Status::Complete => "Done".into(),
                        Status::Error => "Failed".into(),
                        _ => f.percent().map(|x| format!("{:.1}%", x * 100.0)).unwrap_or_default(),
                    },
                    _ => f.size.filter(|_| speed > 0).map(|s| fmt_time(s.saturating_sub(f.done) / speed)).unwrap_or_default(),
                }
            });
            let sel = d.row.filter(|k| *k < ids.len());
            ui.horizontal(|ui| {
                for (icon, t, on, up) in [("Up", "Move up", sel.is_some_and(|k| k > 0), true), ("Lower", "Move down", sel.is_some_and(|k| k + 1 < ids.len()), false)] {
                    if let (true, Some(k)) = (crate::look::icon_button(ui, icon, t, on).clicked() && on, sel) {
                        move_in_queue(&mut self.e.state(), ids[k], up);
                        d.row = Some(if up { k - 1 } else { k + 1 });
                    }
                }
                if let (true, Some(k)) = (button_if(ui, sel.is_some(), "Remove from queue"), sel) {
                    if let Some(i) = self.e.state().item(ids[k]) {
                        i.queue = None;
                    }
                    d.row = None;
                }
            });
        });
    }
    fn apply_queues(&mut self, d: &mut SchedD) {
        for r in &d.removed {
            self.e.stop_queue(r);
        }
        {
            let mut s = self.e.state();
            for q in &mut d.qs {
                if let Some(o) = s.queues.iter().find(|o| o.name == q.name) {
                    q.running = o.running;
                    q.last_run = o.last_run;
                    q.last_minute = o.last_minute;
                }
            }
            s.queues = d.qs.clone();
            for i in &mut s.items {
                if i.queue.as_ref().is_some_and(|q| d.removed.contains(q)) {
                    i.queue = None;
                }
            }
        }
        d.removed.clear();
        self.e.save();
    }
}

fn schedule_page(ui: &mut Ui, q: &mut Queue) {
    card(ui, |ui| {
        row(ui, "Queue type", 250.0, |ui| seg(ui, &mut q.sync, &[(false, "Download once"), (true, "Sync changes")]));
        switch_row(ui, &mut q.sched, "Use a schedule");
        ui.add_enabled_ui(q.sched, |ui| {
            row(ui, "Start at", 150.0, |ui| {
                switch(ui, &mut q.start_on, "Start at");
                more::time_field(ui, "t1", &mut q.start);
            });
            row(ui, "Stop at", 150.0, |ui| {
                switch(ui, &mut q.stop_on, "Stop at");
                more::time_field(ui, "t2", &mut q.stop);
            });
            row(ui, "Days", 250.0, |ui| seg(ui, &mut q.daily, &[(true, "Every week"), (false, "One day")]));
            if q.daily {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (k, n) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate() {
                        ui.toggle_value(&mut q.days[k], *n);
                    }
                });
            } else {
                field(ui, "Date", &mut q.once).on_hover_text("Year-month-day");
            }
            row(ui, "Start again after", 190.0, |ui| {
                switch(ui, &mut q.repeat_on, "Start again");
                quiet(ui, "hours");
                num(ui, &mut q.repeat_hours, 1..=168);
            });
        });
        num_row(ui, "Tries for each file", "", &mut q.retries, 0..=1000);
    });
    card(ui, |ui| {
        caption(ui, "When done");
        file_field(ui, "Open a file", &mut q.open_file);
        switch_row(ui, &mut q.hangup, "Disconnect dial-up or VPN");
        switch_row(ui, &mut q.exit, "Exit Pelican Down");
        switch_row(ui, &mut q.shutdown, "Shut down the computer");
    });
}

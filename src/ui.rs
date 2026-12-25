//! Main window: what it does, and the download list.
use crate::chrome::{state_word, tile};
use crate::look::{self, fonts, glyph, pal, strong};
use crate::dialogs::*;
use crate::model::Options;
use crate::engine::{Engine, Ev};
use crate::{model::*, platform};
use eframe::egui::*;
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
pub enum View {
    All,
    Cat(String),
    Grabs,
    AllQueues,
    Queue(String),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Add, Resume, Stop, StopAll, Delete, DeleteDone, Options, Scheduler, Grabber, Batch, Paste,
}

pub struct App {
    pub e: Arc<Engine>,
    pub view: View,
    pub sel: BTreeSet<u64>,
    pub anchor: Option<u64>,
    pub dialogs: Vec<Dialog>,
    pub sort: Option<(usize, bool)>,
    pub find: String,
    pub filter: String,
    /// The address being typed in the box at the bottom.
    pub entry: String,
    /// 0 all, 1 not done, 2 done.
    pub part: u8,
    pub opts: Options,
    pub shot: Option<PathBuf>,
    pub embed: bool,
    pub next_dialog: u64,
    pub hide_first: bool,
    /// The theme of a screenshot run (`--screenshot`): light unless `--dark` is given.
    pub shot_theme: u8,
    frames: u32,
    quitting: bool,
    _tray: Option<platform::Tray>,
}

/// What Help, Keyboard shortcuts shows.
pub const SHORTCUTS: &str = if cfg!(target_os = "macos") {
    "Cmd+N  Add a download\nCmd+Shift+N  Add a batch\nCmd+V  Add copied addresses\nCmd+R  Start the selected downloads\nCmd+.  Stop the selected downloads\nCmd+Shift+.  Stop all\nDelete or Cmd+Backspace  Delete the selected downloads\nCmd+A  Select all\nEsc  Select none, or close a window\nCmd+F  Find, F3  Find next\nCmd+,  Settings\nCmd+W  Close the window (Pelican Down keeps running)\nCmd+M  Minimize\nCmd+Q  Quit Pelican Down\nF1 or Cmd+?  These shortcuts"
} else {
    "Ctrl+N  Add a download\nCtrl+Shift+N  Add a batch\nCtrl+V  Add copied addresses\nCtrl+R  Start the selected downloads\nCtrl+.  Stop the selected downloads\nCtrl+Shift+.  Stop all\nDelete  Delete the selected downloads\nCtrl+A  Select all\nEsc  Select none, or close a window\nCtrl+F  Find, F3  Find next\nCtrl+,  Settings\nCtrl+W  Close the window (Pelican Down keeps running)\nCtrl+M  Minimize\nCtrl+Q  Quit Pelican Down\nF1  These shortcuts"
};

impl App {
    pub fn new(cc: &eframe::CreationContext, e: Arc<Engine>, shot: Option<PathBuf>, screen: &str) -> App {
        fonts(&cc.egui_ctx, shot.is_some());
        let opts = e.opts();
        look::theme(&cc.egui_ctx, if shot.is_none() { opts.theme } else { 1 }, opts.font);
        *e.ctx.lock().unwrap() = Some(cc.egui_ctx.clone());
        if shot.is_none() {
            platform::remember_window(&cc.egui_ctx);
        }
        let tray = if shot.is_none() {
            let e2 = e.clone();
            platform::tray(move |a| match a {
                "show" => {
                    platform::show(true);
                    e2.push(Ev::Show);
                }
                "add" => {
                    platform::show(true);
                    e2.push(Ev::AddEmpty);
                }
                "pause" => e2.stop_all(),
                _ => e2.exit(),
            })
        } else {
            None
        };
        let mut a = App {
            e, view: View::All, sel: BTreeSet::new(), anchor: None, dialogs: vec![], sort: None, find: String::new(), filter: String::new(),
            entry: String::new(), part: 0, opts, embed: shot.is_some(), shot, next_dialog: 1, hide_first: false, shot_theme: 1, frames: 0, quitting: false,
            _tray: tray,
        };
        if a.shot.is_some() {
            a.sel.insert(13);
        }
        a.open_screen(screen);
        a
    }
    pub fn open(&mut self, k: Kind) {
        // one window of each kind (and download) is enough
        if let Some(d) = self.dialogs.iter_mut().find(|d| d.kind.key() == k.key()) {
            d.focus = true;
            return;
        }
        let id = self.next_dialog;
        self.next_dialog += 1;
        // macOS doesn't bring a hidden or minimized app to the front by itself, so the pop-up asks
        let focus = cfg!(target_os = "macos") && k.front();
        self.dialogs.push(Dialog { id, kind: k, open: true, focus, again: None });
    }
    fn events(&mut self) {
        loop {
            let Some(ev) = self.e.events.lock().unwrap().pop_front() else { break };
            // a request that comes while starting hidden needs the app in view: hiding it now would
            // take the pop-up along, as when the browser starts the app for a download
            self.hide_first &= matches!(ev, Ev::Complete(_) | Ev::Failed);
            match ev {
                Ev::Add(i) => self.begin_add(i.url.clone(), Some(i)),
                Ev::Links(l) => self.open(Kind::links(l)),
                Ev::Complete(id) => {
                    self.dialogs.retain(|d| !matches!(&d.kind, Kind::Progress(p) if p.id == id));
                    let queued = self.e.state().get(id).map(|i| i.queue.is_some()).unwrap_or(true);
                    if self.opts.show_complete && !queued {
                        self.open(Kind::Complete(id));
                    }
                }
                Ev::Failed | Ev::Show => {}
                Ev::AddEmpty => self.open(Kind::add_url("")),
                Ev::Note(s) => self.open(Kind::Note(s)),
            }
        }
    }
    /// Positions and ids of the listed downloads, in order. Nothing is copied.
    fn ids(&self) -> Vec<(usize, u64)> {
        let s = self.e.state();
        let fin = |i: &Item| i.status == Status::Complete;
        let f = self.filter.trim().to_lowercase();
        let mut v: Vec<(usize, &Item)> = s
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| match &self.view {
                View::All => true,
                View::Cat(c) => &i.category == c,
                View::AllQueues => i.queue.is_some(),
                View::Queue(q) => i.queue.as_ref() == Some(q),
                View::Grabs => false,
            })
            .filter(|(_, i)| self.part == 0 || fin(i) == (self.part == 2))
            .filter(|(_, i)| f.is_empty() || i.holds(&f))
            .collect();
        if let Some((c, up)) = self.sort {
            if c == 0 {
                v.sort_by_cached_key(|i| i.1.name.to_lowercase());
            } else {
                v.sort_by(|(_, a), (_, b)| match c {
                    1 => a.queue.cmp(&b.queue),
                    2 => a.size.cmp(&b.size),
                    3 => (a.status as u8, a.done).cmp(&(b.status as u8, b.done)),
                    6 => a.last_try.cmp(&b.last_try),
                    7 => a.desc.cmp(&b.desc),
                    _ => a.id.cmp(&b.id),
                });
            }
            if !up {
                v.reverse();
            }
        }
        v.iter().map(|(k, i)| (*k, i.id)).collect()
    }
    pub fn act(&mut self, a: Act) {
        let sel: Vec<u64> = self.sel.iter().copied().collect();
        match a {
            Act::Add => {
                let clip = if self.shot.is_none() { arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default() } else { String::new() };
                let c = clip.trim();
                self.open(Kind::add_url(if is_link(c) { c } else { "" }));
            }
            Act::Resume => {
                for id in sel {
                    self.resume(id);
                }
            }
            Act::Stop => sel.iter().for_each(|i| self.e.stop(*i)),
            Act::StopAll => self.e.stop_all(),
            Act::Delete if !sel.is_empty() => self.open(Kind::Delete(sel, false)),
            Act::Delete => {}
            Act::DeleteDone => {
                let v = self.e.state().items.iter().filter(|i| i.status == Status::Complete).map(|i| i.id).collect::<Vec<_>>();
                if !v.is_empty() {
                    self.open(Kind::Delete(v, false));
                }
            }
            Act::Options => self.open(Kind::options()),
            Act::Scheduler => {
                let q = self.e.state().queues.clone();
                self.open(Kind::scheduler(q));
            }
            Act::Batch => self.open(Kind::batch()),
            Act::Paste => {
                let t = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
                self.open(Kind::links(crate::grabber::find_links(&t)));
            }
            Act::Grabber => self.open(Kind::grab(GrabProject::default(), None)),
        }
    }
    pub fn resume(&mut self, id: u64) {
        let running = self.e.job(id).is_some();
        let done = self.e.state().get(id).map(|i| i.status == Status::Complete).unwrap_or(true);
        if !running && !done {
            self.e.start(id);
        }
        if !done && self.opts.show_progress {
            self.open(Kind::progress(id));
        }
    }
    pub fn save_opts(&mut self) {
        let o = self.opts.clone();
        self.set_opts(o);
    }
    pub fn set_opts(&mut self, mut o: Options) {
        o.dark = o.theme != 1;
        let relook = o.theme != self.opts.theme || o.font != self.opts.font;
        if o.run_at_startup != self.opts.run_at_startup && !self.e.demo {
            platform::set_startup(std::env::current_exe().ok().filter(|_| o.run_at_startup).as_deref());
        }
        self.e.global.set(if o.speed_on { o.speed_kb.max(1) * 1024 } else { 0 });
        self.opts = o.clone();
        self.e.state().options = o;
        self.e.save();
        if relook {
            if let Some(c) = self.e.ctx.lock().unwrap().clone() {
                self.set_look(&c);
            }
        }
    }

    /// Adds what was pasted, dropped or typed.
    pub fn add_links(&mut self, mut l: Vec<String>) {
        match l.len() {
            0 => {}
            1 => self.begin_add(l.remove(0), None),
            _ => self.open(Kind::links(l)),
        }
    }

    fn list(&mut self, ui: &mut Ui, rows: &[(usize, u64)]) {
        if self.view == View::Grabs {
            let g: Vec<(String, String, usize)> = self.e.state().grabs.iter().map(|p| (p.name.clone(), p.start.clone(), p.found.len())).collect();
            if g.is_empty() {
                empty(ui, "Site", "No projects. Select Get site files.");
            }
            ScrollArea::vertical().show(ui, |ui| {
                for (k, (n, at, files)) in g.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        tile(ui, "Globe", 32.0);
                        ui.vertical(|ui| {
                            if ui.link(strong(n, look::size(ui, look::CARD))).clicked() {
                                self.open_grab(k);
                            }
                            look::quiet(ui, format!("{at}  \u{00B7}  {files} files"));
                        });
                    });
                }
            });
            return;
        }
        if rows.is_empty() {
            empty(ui, "All", if self.filter.is_empty() { "No downloads here. Paste an address below." } else { "Nothing found." });
            return;
        }
        let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
        let mut hit = Hit::default();
        let qs: Vec<String> = self.e.state().queues.iter().map(|q| q.name.clone()).collect();
        if self.opts.simple {
            self.cards(ui, rows, &qs, &mut hit);
        } else {
            self.table(ui, rows, &qs, &mut hit);
        }
        if let Some(id) = hit.click {
            let pos = |x| rows.iter().position(|r| r.1 == x);
            if shift {
                if let (Some(a), Some(b)) = (self.anchor.and_then(pos), pos(id)) {
                    self.sel = rows[a.min(b)..=a.max(b)].iter().map(|r| r.1).collect();
                }
            } else if ctrl {
                if !self.sel.remove(&id) {
                    self.sel.insert(id);
                }
                self.anchor = Some(id);
            } else {
                self.sel = [id].into();
                self.anchor = Some(id);
            }
        }
        if let Some(id) = hit.twice {
            if self.e.job(id).is_some() {
                self.open(Kind::progress(id));
            } else {
                self.open_props(id);
            }
        }
        if let Some((id, p)) = hit.menu {
            self.menu_pick(id, p, &qs);
        }
    }
    fn line(&self, at: (usize, u64)) -> Option<Line> {
        self.e.state().items.get(at.0).filter(|x| x.id == at.1).map(Line::new)
    }
    /// How one row was used.
    fn used(&self, r: &Response, i: &Line, qs: &[String], hit: &mut Hit) {
        if r.clicked() || r.secondary_clicked() && !self.sel.contains(&i.id) {
            hit.click = Some(i.id);
        }
        if r.double_clicked() {
            hit.twice = Some(i.id);
        }
        r.context_menu(|ui| {
            let (done, run) = (i.status == Status::Complete, self.e.job(i.id).is_some());
            let mut add = |ui: &mut Ui, p, t: &str, on| {
                if ui.add_enabled(on, Button::new(t)).clicked() {
                    hit.menu = Some((i.id, p));
                    ui.close_menu();
                }
            };
            add(ui, MenuPick::Open, "Open", done);
            add(ui, MenuPick::OpenWith, "Open with...", done);
            add(ui, MenuPick::Folder, "Open folder", true);
            ui.separator();
            add(ui, MenuPick::Resume, "Start", !done && !run);
            add(ui, MenuPick::Stop, "Stop", run);
            add(ui, MenuPick::Redo, "Download again", true);
            ui.separator();
            add(ui, MenuPick::Copy, "Copy address", true);
            add(ui, MenuPick::Move, "Move or rename...", !run);
            add(ui, MenuPick::Zip, "Show ZIP contents", ext_of(&i.name) == "zip");
            ui.separator();
            ui.menu_button("Add to queue", |ui| {
                for (k, q) in qs.iter().enumerate() {
                    add(ui, MenuPick::Queue(k), q, true);
                }
            });
            add(ui, MenuPick::Up, "Move up in queue", i.queued);
            add(ui, MenuPick::Down, "Move down in queue", i.queued);
            add(ui, MenuPick::Unqueue, "Remove from queue", i.queued);
            ui.separator();
            add(ui, MenuPick::Delete, "Delete", true);
            add(ui, MenuPick::Props, "Properties", true);
        });
    }
    /// The simple list: two lines for each download.
    fn cards(&self, ui: &mut Ui, rows: &[(usize, u64)], qs: &[String], hit: &mut Hit) {
        let p = pal(ui);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical().id_salt("cards").auto_shrink(false).show_rows(ui, 52.0, rows.len(), |ui, range| {
            for k in range {
                let Some(i) = self.line(rows[k]) else { continue };
                let on = self.sel.contains(&i.id);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, &i.name));
                if on || resp.hovered() {
                    ui.painter().rect_filled(r.shrink2(vec2(5.0, 2.0)), 8.0, if on { p.bubble } else { p.hover });
                }
                let pic = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), vec2(32.0, 32.0));
                ui.painter().rect_filled(pic, 7.0, if on { p.card } else { p.bubble });
                glyph(ui.painter(), pic.center(), &i.category, p.accent);
                let (part, speed, run) = self.going(&i);
                let (word, ink) = state_word(ui, i.status);
                let g = ui.painter().layout_no_wrap(word.into(), look::bold(look::size(ui, look::CAPTION)), ink);
                let chip = Rect::from_center_size(pos2(r.right() - 18.0 - g.size().x / 2.0, r.center().y), g.size() + vec2(14.0, 5.0));
                ui.painter().rect_filled(chip, 5.0, p.side);
                ui.painter().galley(chip.center() - g.size() / 2.0, g, ink);
                let w = (chip.left() - r.left() - 66.0).max(10.0);
                let put = |t: String, f: FontId, y: f32, c: Color32| {
                    let mut lj = text::LayoutJob::simple_singleline(t, f, c);
                    lj.wrap = text::TextWrapping::truncate_at_width(w);
                    let g = ui.fonts(|f| f.layout_job(lj));
                    ui.painter().galley(pos2(r.left() + 56.0, y - g.size().y / 2.0), g, c);
                };
                put(i.name.clone(), look::bold(self.opts.font + look::CARD), r.top() + 18.0, p.ink);
                let size = i.size.map(fmt_size);
                let of = || format!("{} of {}", fmt_size(i.done), size.as_deref().unwrap_or("unknown"));
                let t = match i.status {
                    Status::Error => i.error.clone(),
                    Status::Complete => format!("{}  \u{00B7}  {}", size.as_deref().unwrap_or(""), fmt_date(i.last_try)),
                    _ if run => format!("{}  \u{00B7}  {}/s", of(), fmt_size(speed)),
                    _ => of(),
                };
                put(t, FontId::proportional(self.opts.font + look::SMALL), r.top() + 35.0, if i.status == Status::Error { p.bad } else { p.quiet });
                if let Some(x) = part.filter(|_| i.status != Status::Complete) {
                    let full = Rect::from_min_size(pos2(r.left() + 56.0, r.bottom() - 6.0), vec2(w, 2.5));
                    ui.painter().rect_filled(full, 1.0, p.sel);
                    ui.painter().rect_filled(full.with_max_x(full.left() + full.width() * x), 1.0, if run { p.accent } else { p.quiet });
                }
                self.used(&resp, &i, qs, hit);
            }
        });
    }
    /// Part received (0 to 1), speed, and whether it is active.
    fn going(&self, i: &Line) -> (Option<f32>, u64, bool) {
        let job = self.e.job(i.id);
        let hls = job.as_ref().and_then(|j| j.live.lock().unwrap().hls);
        let part = i.percent.or(hls.map(|(a, n)| a as f32 / n.max(1) as f32)).map(|x| x.clamp(0.0, 1.0));
        (part, job.as_ref().map_or(0, |j| j.speed.load(std::sync::atomic::Ordering::Relaxed)), job.is_some())
    }
    fn table(&mut self, ui: &mut Ui, rows: &[(usize, u64)], qs: &[String], hit: &mut Hit) {
        let p = pal(ui);
        let sort = self.sort;
        let mut new_sort = None;
        let cols: Vec<usize> = (0..8).filter(|c| self.opts.cols[*c]).collect();
        let mut widths = [196.0, 26.0, 78.0, 86.0, 72.0, 88.0, 128.0, 100.0];
        // a wide window shows every column: the name takes what is left
        let rest: f32 = cols.iter().filter(|c| **c != 0).map(|c| widths[*c] + 1.0).sum();
        widths[0] = (ui.available_width() - rest - 24.0).clamp(150.0, 420.0);
        let row_h = (self.opts.font + 13.0).max(26.0);
        ScrollArea::horizontal().show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.visuals_mut().widgets.noninteractive.bg_stroke.color = p.line.gamma_multiply(0.35);
            let mut tb = TableBuilder::new(ui).striped(false).resizable(true).sense(Sense::click()).auto_shrink(false);
            for c in &cols {
                let last = Some(c) == cols.last();
                tb = tb.column(if last { Column::remainder().at_least(100.0) } else { Column::initial(widths[*c]).at_least(18.0) }.clip(true));
            }
            tb.header(28.0, |mut h| {
                for k in &cols {
                    let (_, r) = h.col(|ui| {
                        let arrow = match sort { Some((c, up)) if c == *k => if up { " \u{25B2}" } else { " \u{25BC}" }, _ => "" };
                        let r = ui.max_rect();
                        let mut lj = text::LayoutJob::simple_singleline(format!("{}{arrow}", COLS[*k]), FontId::proportional(self.opts.font), p.quiet);
                        lj.wrap = text::TextWrapping::truncate_at_width((r.width() - 8.0).max(1.0));
                        let g = ui.fonts(|f| f.layout_job(lj));
                        ui.painter().galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, p.quiet);
                        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, p.line));
                    });
                    if r.clicked() {
                        new_sort = Some(match sort { Some((c, up)) if c == *k => (*k, !up), _ => (*k, true) });
                    }
                }
            })
            .body(|b| {
                b.rows(row_h, rows.len(), |mut row| {
                    let Some(i) = self.line(rows[row.index()]) else { return };
                    let i = &i;
                    row.set_selected(self.sel.contains(&i.id));
                    let (part, speed, run) = self.going(i);
                    for k in &cols {
                        row.col(|ui| {
                            let r = ui.max_rect();
                            let text = match *k {
                                0 => i.name.clone(),
                                2 => i.size.map(fmt_size).unwrap_or_default(),
                                3 => match (i.status, part) {
                                    (Status::Complete | Status::Error, _) => state_word(ui, i.status).0.into(),
                                    (_, Some(x)) => format!("{:.1}%", x * 100.0),
                                    _ if i.done > 0 => fmt_size(i.done),
                                    _ => state_word(ui, i.status).0.into(),
                                },
                                4 => match i.size {
                                    Some(s) if speed > 0 => fmt_time(s.saturating_sub(i.done) / speed),
                                    _ => String::new(),
                                },
                                5 if run => format!("{}/s", fmt_size(speed)),
                                6 => fmt_date(i.last_try),
                                7 => i.desc.clone(),
                                _ => String::new(),
                            };
                            let mut x = r.left() + 8.0;
                            if *k == 0 {
                                glyph(ui.painter(), pos2(r.left() + 17.0, r.center().y), &i.category, p.accent);
                                x = r.left() + 34.0;
                            } else if *k == 1 && i.queued {
                                glyph(ui.painter(), r.center(), "Queue", p.quiet);
                            }
                            let mut ink = if *k == 0 { p.ink } else { p.quiet };
                            if *k == 3 {
                                ink = state_word(ui, i.status).1;
                                if let Some(x) = part.filter(|x| *x > 0.0 && i.status != Status::Complete) {
                                    let full = Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 4.5), pos2(r.right() - 8.0, r.bottom() - 2.5));
                                    ui.painter().rect_filled(full, 1.0, p.sel);
                                    ui.painter().rect_filled(full.with_max_x(full.left() + full.width() * x), 1.0, if run { p.accent } else { p.quiet });
                                }
                            }
                            let font = if *k == 3 { look::bold(self.opts.font) } else { FontId::proportional(self.opts.font) };
                            let mut lj = text::LayoutJob::simple_singleline(text, font, ink);
                            lj.wrap = text::TextWrapping::truncate_at_width((r.right() - x - 2.0).max(1.0));
                            let g = ui.fonts(|f| f.layout_job(lj));
                            let cut = g.elided;
                            ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
                            let tip = match *k { 0 => i.name.clone(), 3 => i.error.clone(), 6 if cut => fmt_date(i.last_try), 7 if cut => i.desc.clone(), _ => String::new() };
                            if (cut || *k == 3) && !tip.is_empty() {
                                ui.interact(r, ui.id().with((i.id, *k)), Sense::hover()).on_hover_text(tip);
                            }
                        });
                    }
                    self.used(&row.response(), i, qs, hit);
                });
            });
        });
        if new_sort.is_some() {
            self.sort = new_sort;
        }
    }
    fn menu_pick(&mut self, id: u64, p: MenuPick, qs: &[String]) {
        let Some(i) = self.e.state().get(id).cloned() else { return };
        let many: Vec<u64> = if self.sel.contains(&id) { self.sel.iter().copied().collect() } else { vec![id] };
        match p {
            MenuPick::Open => platform::open(&i.path()),
            MenuPick::OpenWith => platform::open_with(&i.path()),
            MenuPick::Folder => {
                if i.path().exists() { platform::reveal(&i.path()) } else { platform::open(&i.dir) }
            }
            MenuPick::Move => {
                if let Some(to) = rfd::FileDialog::new().set_directory(&i.dir).set_file_name(&i.name).save_file() {
                    let ok = i.status != Status::Complete || std::fs::rename(i.path(), &to).is_ok() || (std::fs::copy(i.path(), &to).is_ok() && std::fs::remove_file(i.path()).is_ok());
                    if ok {
                        if let Some(x) = self.e.state().item(id) {
                            x.dir = to.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                            x.name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            x.auto_name = false;
                        }
                    } else {
                        self.open(Kind::Note("Pelican Down cannot move the file.".into()));
                    }
                }
            }
            MenuPick::Redo => many.iter().for_each(|i| self.e.redownload(*i)),
            MenuPick::Resume => many.iter().for_each(|i| self.resume(*i)),
            MenuPick::Stop => many.iter().for_each(|i| self.e.stop(*i)),
            MenuPick::Copy => {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(i.url));
            }
            MenuPick::Zip => {
                let r = net_req(&i, &self.opts);
                self.open(Kind::zip(r, self.opts.clone(), &self.e));
            }
            MenuPick::Queue(k) => {
                let mut s = self.e.state();
                for m in many {
                    if let Some(x) = s.item(m) {
                        x.queue = qs.get(k).cloned();
                        x.tries = 0;
                    }
                }
            }
            MenuPick::Unqueue => {
                let mut s = self.e.state();
                for m in many {
                    if let Some(x) = s.item(m) {
                        x.queue = None;
                    }
                }
            }
            MenuPick::Up | MenuPick::Down => {
                let mut s = self.e.state();
                move_in_queue(&mut s, id, p == MenuPick::Up);
                self.sort = None;
            }
            MenuPick::Delete => self.open(Kind::Delete(many, false)),
            MenuPick::Props => self.open_props(id),
        }
    }
    pub fn open_grab(&mut self, k: usize) {
        let p = self.e.state().grabs.get(k).cloned();
        if let Some(p) = p {
            self.open(Kind::grab(p, Some(k)));
        }
    }
    pub fn open_props(&mut self, id: u64) {
        let i = self.e.state().get(id).cloned();
        if let Some(i) = i {
            self.open(Kind::props(i));
        }
    }
    pub fn find_next(&mut self) {
        let f = self.find.to_lowercase();
        if f.is_empty() {
            return;
        }
        self.view = View::All;
        self.part = 0;
        self.filter.clear();
        let rows = self.ids();
        let from = self.anchor.and_then(|a| rows.iter().position(|r| r.1 == a)).map_or(0, |p| p + 1);
        let hit = {
            let s = self.e.state();
            (0..rows.len()).map(|k| rows[(from + k) % rows.len()]).find(|r| s.items.get(r.0).is_some_and(|i| i.holds(&f))).map(|r| r.1)
        };
        if let Some(id) = hit {
            self.sel = [id].into();
            self.anchor = Some(id);
        }
    }
    pub fn export(&mut self, ef2: bool) {
        let ext = if ef2 { "ef2" } else { "txt" };
        let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("downloads.{ext}")).save_file() else { return };
        let mut t = String::new();
        let ids = self.ids();
        let s = self.e.state();
        for i in ids.iter().filter(|r| self.sel.len() < 2 || self.sel.contains(&r.1)).filter_map(|r| s.items.get(r.0)) {
            if ef2 {
                t += &format!("<\r\n{}\r\n", i.url);
                if !i.referer.is_empty() {
                    t += &format!("referer: {}\r\n", i.referer);
                }
                t += ">\r\n";
            } else {
                t += &format!("{}\r\n", i.url);
            }
        }
        drop(s);
        if let Err(e) = std::fs::write(p, t) {
            self.open(Kind::Note(format!("Pelican Down cannot save the list. {e}")));
        }
    }
    pub fn import(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Lists", &["txt", "ef2"]).pick_file() else { return };
        let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).to_string();
        let mut l = vec![];
        for line in t.lines().map(str::trim) {
            if line.to_lowercase().starts_with("referer:") || line.to_lowercase().starts_with("cookie:") {
                continue;
            }
            l.extend(crate::grabber::find_links(line));
        }
        self.open(Kind::links(l));
    }
    /// The usual keys, with Cmd on a Mac and Ctrl elsewhere (`command`). Text being typed keeps
    /// its own keys (copy, paste, select all); these work everywhere else.
    fn shortcuts(&mut self, ctx: &Context) {
        if self.shot.is_some() {
            return;
        }
        let cmd = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        let cmd_shift = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, k));
        // a dialog asked to end the app
        if cmd(Key::Q) || crate::dialogs::QUIT.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.quit();
        }
        if cmd(Key::W) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if cmd(Key::M) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if cmd_shift(Key::N) {
            self.act(Act::Batch);
        } else if cmd(Key::N) {
            self.act(Act::Add);
        }
        if cmd(Key::Comma) {
            self.act(Act::Options);
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if cmd_shift(Key::Period) {
            self.act(Act::StopAll);
        } else if cmd(Key::Period) {
            self.act(Act::Stop);
        }
        if cmd(Key::R) || cmd(Key::Enter) {
            self.act(Act::Resume);
        }
        if cmd(Key::Backspace) {
            self.act(Act::Delete);
        }
        if ctx.input(|i| i.key_pressed(Key::F1)) || cmd_shift(Key::Slash) {
            self.open(Kind::Note(SHORTCUTS.into()));
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.dialogs.is_empty() {
            self.sel.clear();
        }
    }
    pub fn quit(&mut self) {
        self.quitting = true;
        self.e.exit();
    }
}

/// What the list shows of one download, so the rest isn't copied for every frame.
struct Line {
    id: u64,
    name: String,
    category: String,
    desc: String,
    error: String,
    size: Option<u64>,
    done: u64,
    percent: Option<f32>,
    status: Status,
    last_try: i64,
    queued: bool,
}
impl Line {
    fn new(i: &Item) -> Line {
        Line {
            id: i.id, name: i.name.clone(), category: i.category.clone(), desc: i.desc.clone(), error: i.error.clone(), size: i.size, done: i.done,
            percent: i.percent(), status: i.status, last_try: i.last_try, queued: i.queue.is_some(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum MenuPick { Open, OpenWith, Folder, Move, Redo, Resume, Stop, Copy, Zip, Queue(usize), Unqueue, Up, Down, Delete, Props }

pub const COLS: [&str; 8] = ["Name", "Q", "Size", "Status", "Time left", "Speed", "Last try", "Note"];

#[derive(Default)]
struct Hit {
    click: Option<u64>,
    twice: Option<u64>,
    menu: Option<(u64, MenuPick)>,
}
fn empty(ui: &mut Ui, icon: &str, t: &str) {
    ui.add_space((ui.available_height() / 2.0 - 40.0).max(4.0));
    ui.vertical_centered(|ui| {
        tile(ui, icon, 42.0);
        look::quiet(ui, t);
    });
}

pub fn move_in_queue(s: &mut State, id: u64, up: bool) {
    let Some(p) = s.items.iter().position(|i| i.id == id) else { return };
    let q = s.items[p].queue.clone();
    let other = if up { (0..p).rev().find(|k| s.items[*k].queue == q) } else { (p + 1..s.items.len()).find(|k| s.items[*k].queue == q) };
    if let Some(o) = other {
        s.items.swap(p, o);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.events();
        if self.hide_first {
            self.frames += 1;
            if self.frames > 2 {
                self.hide_first = false;
                platform::show(false);
            }
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.opts.close_to_tray && self.shot.is_none() {
                // the window goes; the app, its downloads and its tray/menu bar icon stay
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                platform::show(false);
            } else {
                self.e.stop_all();
                self.e.save();
            }
        }
        // links and text dropped on the window
        let drops: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in drops {
            self.add_links(links_in(&p));
        }
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Delete)) {
                self.act(Act::Delete);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::A)) {
                self.sel = self.ids().iter().map(|r| r.1).collect();
            }
            if ctx.input(|i| i.key_pressed(Key::F3)) {
                self.find_next();
            }
            let pasted: Option<String> = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Paste(s) = e { Some(s.clone()) } else { None }));
            if let Some(t) = pasted {
                let l = crate::grabber::find_links(&t);
                self.add_links(l);
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
            self.open(Kind::Find);
        }
        self.shortcuts(ctx);
        // a newer version found by the checks: ask once, in a window of its own
        if self.shot.is_none() {
            if let Some(r) = crate::update::to_offer(&self.opts.update_skip) {
                self.open(Kind::Update(r.version));
            }
        }
        let p = look::of(ctx.style().visuals.dark_mode);
        let wide = ctx.screen_rect().width();
        let edge = |fill, m| Frame::NONE.fill(fill).inner_margin(m);
        TopBottomPanel::top("top").frame(edge(p.side, Margin::ZERO)).exact_height(34.0).show(ctx, |ui| self.top(ui));
        let full = self.opts.show_categories && wide >= 640.0;
        SidePanel::left("side").frame(edge(p.side, Margin::symmetric(8, 6))).resizable(false).exact_width(if full { 190.0 } else { 46.0 }).show(ctx, |ui| self.side(ui, full));
        if self.opts.details && wide >= 980.0 {
            SidePanel::right("details").frame(edge(p.page, Margin::symmetric(14, 14))).resizable(false).exact_width(276.0).show(ctx, |ui| {
                ScrollArea::vertical().id_salt("details").show(ui, |ui| self.details(ui));
            });
        }
        CentralPanel::default().frame(edge(p.page, Margin::symmetric(14, 10))).show(ctx, |ui| {
            let rows = self.ids();
            let n = if self.view == View::Grabs { self.e.state().grabs.len() } else { rows.len() };
            self.head(ui, n);
            if self.view != View::Grabs {
                self.tools(ui);
            }
            let h = (ui.available_height() - 50.0).max(60.0);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
            ui.painter().rect(r, 12.0, p.card, Stroke::new(1.0_f32, p.line), StrokeKind::Inside);
            let inner = r.shrink2(vec2(2.0, 4.0));
            let mut c = ui.new_child(UiBuilder::new().id_salt("list").max_rect(inner));
            c.set_clip_rect(inner.intersect(ui.clip_rect()));
            self.list(&mut c, &rows);
            self.composer(ui);
        });
        self.show_dialogs(ctx);
        self.edges(ctx);
        if self.opts.drop_target && !self.embed {
            self.drop_window(ctx);
        }
        if let Some(p) = self.shot.clone() {
            self.frames += 1;
            if self.frames == 120 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let Some(im) = img {
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let ok = image::save_buffer(&p, im.as_raw(), im.size[0] as u32, im.size[1] as u32, image::ColorType::Rgba8).is_ok();
                std::process::exit(if ok { 0 } else { 1 });
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Incoming;
    /// The app as it starts beside the clock (`/tray`), without a window.
    fn hidden() -> App {
        let e = Engine::new(true);
        App {
            opts: e.opts(), e, view: View::All, sel: BTreeSet::new(), anchor: None, dialogs: vec![], sort: None, find: String::new(), filter: String::new(),
            entry: String::new(), part: 0, embed: false, shot: None, next_dialog: 1, hide_first: true, shot_theme: 1, frames: 0, quitting: false, _tray: None,
        }
    }
    #[test]
    fn a_browser_download_keeps_a_starting_app_in_view() {
        let known = hidden().e.state().items[0].url.clone();
        for (url, dup) in [("https://example.com/new/file.zip", false), (known.as_str(), true)] {
            let mut a = hidden();
            a.e.push(Ev::Add(Incoming { url: url.into(), front: true, ..Default::default() }));
            a.events();
            assert!(!a.hide_first, "{url}");
            assert_eq!(a.dialogs.len(), 1, "{url}");
            let d = &a.dialogs[0];
            assert!(d.kind.front() && matches!(d.kind, Kind::Dup(..)) == dup, "{url}");
            assert_eq!(d.focus, cfg!(target_os = "macos"), "{url}");
        }
    }
    #[test]
    fn other_windows_neither_stop_the_hiding_nor_take_the_keyboard() {
        let mut a = hidden();
        a.e.push(Ev::Failed);
        a.events();
        assert!(a.hide_first);
        a.open(Kind::add_url(""));
        assert!(!a.dialogs[0].focus);
    }
}

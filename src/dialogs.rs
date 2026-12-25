//! Every window other than the main one.
use crate::engine::{Engine, Incoming, Job};
use crate::model::Options;
use crate::look::{self, button, card, foot, primary, quiet, strong, switch_row};
use crate::ui::{App, COLS};
use crate::{grabber, model::*, net, platform};
use eframe::egui::{self, *};
use std::path::PathBuf;
use std::sync::{atomic::Ordering, Arc, Mutex};
use std::time::{Duration, Instant};

/// Set when Cmd/Ctrl+Q is pressed in a window of its own; the main window ends the app.
pub static QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[path = "dialogs_more.rs"]
mod more;
#[path = "options_ui.rs"]
pub(crate) mod options_ui;
pub use more::{links_in, refresh_addon};

type Slot<T> = Arc<Mutex<Option<T>>>;

pub struct Dialog {
    pub id: u64,
    pub kind: Kind,
    pub open: bool,
    pub focus: bool,
    /// macOS: until when a browser's pop-up asks for the keyboard again.
    pub again: Option<Instant>,
}
pub struct Probe {
    size: Option<u64>,
    name: Option<String>,
    resumable: bool,
}
pub struct InfoD {
    item: Item,
    probe: Slot<Result<Probe, String>>,
    state: Option<Result<Probe, String>>,
    typed_name: bool,
    remember: bool,
    later: bool,
    queue: String,
    hangup: bool,
    front: bool,
}
pub struct BatchD {
    url: String,
    letters: bool,
    from: String,
    to: String,
    width: usize,
    auth: bool,
    user: String,
    pass: String,
    /// The addresses made from what was typed, and what that was.
    made: ((String, bool, String, String, usize), Vec<String>),
}
pub struct LinksD {
    rows: Vec<(String, bool)>,
    queue: String,
    cat: String,
    start: bool,
    ext: String,
    user: String,
    pass: String,
}
pub struct ProgD {
    pub id: u64,
    tab: usize,
    details: bool,
}
pub struct OptD {
    tab: usize,
    cat: usize,
    row: Option<usize>,
    dial: Option<Vec<String>>,
    /// The Windows proxy when this window opened.
    sys: Option<Option<(String, u16)>>,
    sub: Option<options_ui::Sub>,
}
pub struct SchedD {
    qs: Vec<Queue>,
    sel: usize,
    tab: usize,
    newq: Option<String>,
    row: Option<usize>,
    removed: Vec<String>,
}
pub struct GrabD {
    p: GrabProject,
    at: Option<usize>,
    step: usize,
    crawl: Option<Arc<grabber::Crawl>>,
    queue: String,
    auth: bool,
    adv: bool,
}
pub enum Kind {
    Add { url: String, auth: bool, user: String, pass: String },
    Info(Box<InfoD>),
    Dup(u64, Box<Incoming>),
    Batch(BatchD),
    Links(LinksD),
    Progress(ProgD),
    Complete(u64),
    Props(Box<Item>),
    Options(Box<OptD>),
    Scheduler(SchedD),
    Grab(Box<GrabD>),
    Zip(Slot<Result<Vec<(String, u64)>, String>>),
    Find,
    Columns,
    Speed(u64),
    Delete(Vec<u64>, bool),
    Note(String),
    Addon,
    About,
    /// A newer version is out: install it now, later, or skip it.
    Update(String),
}
impl Kind {
    pub fn key(&self) -> String {
        match self {
            Kind::Add { .. } => "add".into(),
            Kind::Info(i) => format!("info{}", i.item.url),
            Kind::Dup(i, _) => format!("dup{i}"),
            Kind::Batch(_) => "batch".into(),
            Kind::Links(_) => "links".into(),
            Kind::Progress(p) => format!("prog{}", p.id),
            Kind::Complete(i) => format!("done{i}"),
            Kind::Props(i) => format!("props{}", i.id),
            Kind::Options(_) => "options".into(),
            Kind::Scheduler(_) => "sched".into(),
            Kind::Grab(_) => "grab".into(),
            Kind::Zip(_) => "zip".into(),
            Kind::Find => "find".into(),
            Kind::Columns => "cols".into(),
            Kind::Speed(_) => "speed".into(),
            Kind::Delete(..) => "delete".into(),
            Kind::Note(s) => format!("note{s}"),
            Kind::Addon => "addon".into(),
            Kind::About => "about".into(),
            Kind::Update(_) => "update".into(),
        }
    }
    /// Came from the browser, so another program is in front when it opens.
    pub fn front(&self) -> bool {
        match self {
            Kind::Info(d) => d.front,
            Kind::Dup(_, i) => i.front,
            _ => false,
        }
    }
    pub fn add_url(u: &str) -> Kind {
        Kind::Add { url: u.into(), auth: false, user: String::new(), pass: String::new() }
    }
    pub fn batch() -> Kind {
        Kind::Batch(BatchD { url: String::new(), letters: false, from: "0".into(), to: "100".into(), width: 2, auth: false, user: String::new(), pass: String::new(), made: Default::default() })
    }
    pub fn links(l: Vec<String>) -> Kind {
        Kind::Links(LinksD { rows: l.into_iter().map(|u| (u, true)).collect(), queue: String::new(), cat: AUTO.into(), start: true, ext: String::new(), user: String::new(), pass: String::new() })
    }
    pub fn progress(id: u64) -> Kind {
        Kind::Progress(ProgD { id, tab: 0, details: true })
    }
    pub fn props(i: Item) -> Kind {
        Kind::Props(Box::new(i))
    }
    pub fn options() -> Kind {
        Kind::Options(Box::new(OptD { tab: 0, cat: 0, row: None, dial: None, sys: None, sub: None }))
    }
    pub fn scheduler(qs: Vec<Queue>) -> Kind {
        Kind::Scheduler(SchedD { qs, sel: 0, tab: 0, newq: None, row: None, removed: vec![] })
    }
    pub fn grab(p: GrabProject, at: Option<usize>) -> Kind {
        let auth = !p.user.is_empty();
        Kind::Grab(Box::new(GrabD { p, at, step: 0, crawl: None, queue: String::new(), auth, adv: false }))
    }
    pub fn zip(r: net::Req, o: Options, e: &Arc<Engine>) -> Kind {
        let s: Slot<Result<Vec<(String, u64)>, String>> = Default::default();
        let (s2, e) = (s.clone(), e.clone());
        std::thread::spawn(move || {
            let v = net::client(&o).and_then(|c| net::zip_list(&c, &r));
            *s2.lock().unwrap() = Some(v);
            e.repaint();
        });
        Kind::Zip(s)
    }
}
pub fn net_req(i: &Item, o: &Options) -> net::Req {
    net::Req::from_item(i, o)
}

/// The name of a field, at its left.
fn lab(ui: &mut Ui, t: &str) {
    let p = look::pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(104.0, 26.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, TextStyle::Body.resolve(ui.style()), p.quiet);
}
fn edit(s: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(s).margin(Margin::symmetric(8, 5))
}
fn field(ui: &mut Ui, label: &str, s: &mut String) -> Response {
    ui.horizontal(|ui| {
        lab(ui, label);
        ui.add(edit(s).desired_width(f32::INFINITY))
    })
    .inner
}
fn secret(ui: &mut Ui, label: &str, s: &mut String) {
    ui.horizontal(|ui| {
        lab(ui, label);
        ui.add(edit(s).password(true).desired_width(f32::INFINITY));
    });
}
fn path_field(ui: &mut Ui, label: &str, p: &mut PathBuf) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        lab(ui, label);
        let mut t = p.to_string_lossy().to_string();
        if ui.add(edit(&mut t).desired_width((ui.available_width() - 96.0).max(80.0))).changed() {
            *p = t.into();
            ch = true;
        }
        if button(ui, "Browse") {
            if let Some(d) = rfd::FileDialog::new().set_directory(&*p).pick_folder() {
                *p = d;
                ch = true;
            }
        }
    });
    ch
}
fn file_field(ui: &mut Ui, label: &str, s: &mut String) {
    ui.horizontal(|ui| {
        lab(ui, label);
        ui.add(edit(s).desired_width((ui.available_width() - 96.0).max(80.0)));
        if button(ui, "Browse") {
            if let Some(d) = rfd::FileDialog::new().pick_file() {
                *s = d.to_string_lossy().to_string();
            }
        }
    });
}
fn combo(ui: &mut Ui, id: &str, label: &str, v: &mut String, all: &[String]) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        lab(ui, label);
        ComboBox::from_id_salt(id).selected_text(v.as_str()).width(190.0).show_ui(ui, |ui| {
            for a in all {
                ch |= ui.selectable_value(v, a.clone(), a).changed();
            }
        });
    });
    ch
}fn none_or(q: &str) -> Option<String> {
    (!q.is_empty() && q != NO_QUEUE).then(|| q.to_string())
}
const NO_QUEUE: &str = "No queue";
const AUTO: &str = "Automatic";

impl App {
    pub fn begin_add(&mut self, url: String, inc: Option<Incoming>) {
        let inc = inc.unwrap_or(Incoming { url: url.clone(), ..Default::default() });
        let dup = self.e.state().items.iter().find(|i| i.url == url).map(|i| i.id);
        if let Some(id) = dup {
            match self.opts.dup_link {
                1 => self.begin_info(inc, "", ""),
                2 => {
                    if self.e.state().get(id).map(|i| i.status == Status::Complete).unwrap_or(false) {
                        self.open(Kind::Complete(id));
                    } else {
                        self.resume(id);
                    }
                }
                _ => self.open(Kind::Dup(id, Box::new(inc))),
            }
            return;
        }
        self.begin_info(inc, "", "");
    }
    fn begin_info(&mut self, inc: Incoming, user: &str, pass: &str) {
        let mut i = Item {
            url: inc.url.clone(),
            referer: inc.referer,
            cookies: Secret(inc.cookies),
            user_agent: inc.ua,
            user: user.into(),
            pass: Secret(pass.into()),
            exit_after: inc.quit_after,
            ..Default::default()
        };
        let typed = !inc.filename.is_empty();
        i.name = clean_name(&if typed { inc.filename } else { name_from_url(&i.url) });
        i.category = self.opts.category_for(&i.name, &i.url);
        i.dir = if inc.dir.is_empty() { self.opts.dir_for(&i.category) } else { inc.dir.into() };
        if !self.opts.show_info {
            i.auto_name = !typed;
            let id = self.e.add(i);
            self.e.start(id);
            if self.opts.show_progress {
                self.open(Kind::progress(id));
            }
            return;
        }
        let probe: Slot<Result<Probe, String>> = Default::default();
        if let Some(p) = crate::video::parse(&i.url) {
            *probe.lock().unwrap() = Some(Ok(Probe { size: p.size, name: None, resumable: true }));
        } else if !self.e.demo {
            let (p, o, r, e) = (probe.clone(), self.opts.clone(), net_req(&i, &self.opts), self.e.clone());
            std::thread::spawn(move || {
                let v = net::client(&o).and_then(|c| net::open(&c, &r, 0, None, "").map_err(|e| e.text())).map(|o| Probe { size: o.size, name: o.name, resumable: o.ranged });
                *p.lock().unwrap() = Some(v);
                e.repaint();
            });
        }
        let queue = self.e.state().queues.first().map(|q| q.name.clone()).unwrap_or_default();
        let remember = self.opts.categories.iter().any(|c| c.name == i.category && c.remember);
        self.open(Kind::Info(Box::new(InfoD { item: i, probe, state: None, typed_name: typed, remember, later: false, queue, hangup: inc.hangup_after, front: inc.front })));
    }

    /// Opens one window for a check picture.
    pub fn open_screen(&mut self, s: &str) {
        match s {
            "simple" => self.opts.simple = true,
            "add" => self.open(Kind::add_url("https://example.com/files/photos.zip")),
            "info" => self.begin_info(Incoming { url: "https://example.com/files/photos.zip".into(), ..Default::default() }, "", ""),
            "progress" => self.open(Kind::progress(1)),
            "complete" => self.open(Kind::Complete(3)),
            "batch" => self.open(Kind::batch()),
            "scheduler" => self.act(crate::ui::Act::Scheduler),
            "schedfiles" => {
                self.act(crate::ui::Act::Scheduler);
                if let Some(Dialog { kind: Kind::Scheduler(d), .. }) = self.dialogs.last_mut() {
                    d.tab = 1;
                }
            }
            "grabber" => self.act(crate::ui::Act::Grabber),
            "props" => self.open_props(1),
            "addon" => self.open(Kind::Addon),
            x if x.starts_with("options") => {
                self.act(crate::ui::Act::Options);
                if let (Some(Dialog { kind: Kind::Options(d), .. }), Ok(n)) = (self.dialogs.last_mut(), x[7..].parse()) {
                    d.tab = n;
                }
            }
            _ => {}
        }
    }

    pub fn show_dialogs(&mut self, ctx: &Context) {
        let mut ds = std::mem::take(&mut self.dialogs);
        for d in &mut ds {
            let (title, size) = self.frame_of(&d.kind);
            let mut open = true;
            let kind = &mut d.kind;
            if self.embed {
                egui::Window::new(title).id(Id::new(("dlg", d.id))).default_size(size).default_pos(pos2(120.0, 8.0)).resizable(true).collapsible(false).open(&mut open).show(ctx, |ui| {
                    ui.set_max_width(size.x - 14.0);
                    if !self.body(ui, kind) {
                        d.open = false;
                    }
                });
            } else {
                let mut b = ViewportBuilder::default().with_title(title).with_inner_size(size).with_min_inner_size([300.0, 110.0]);
                if matches!(kind, Kind::Progress(_)) && self.opts.progress_minimized {
                    b = b.with_active(false);
                }
                let front = kind.front();
                if front {
                    b = b.with_always_on_top().with_active(true);
                }
                let vid = ViewportId::from_hash_of(("dlg", d.id));
                if std::mem::take(&mut d.focus) {
                    ctx.send_viewport_cmd_to(vid, ViewportCommand::Focus);
                    // macOS ignores this while the app is still hidden, and the main window takes
                    // the keyboard as it leaves the Dock, so a browser's pop-up asks for a second
                    d.again = (cfg!(target_os = "macos") && front).then(|| Instant::now() + Duration::from_secs(1));
                }
                d.again = d.again.filter(|t| Instant::now() < *t);
                ctx.show_viewport_immediate(vid, b, |ctx, _| {
                    // these two fill their window and scroll by themselves
                    let whole = matches!(kind, Kind::Options(_) | Kind::Scheduler(_));
                    let frame = Frame::central_panel(&ctx.style()).inner_margin(if whole { Margin::ZERO } else { Margin::symmetric(16, 14) });
                    CentralPanel::default().frame(frame).show(ctx, |ui| {
                        if whole {
                            if !self.body(ui, kind) {
                                open = false;
                            }
                            return;
                        }
                        let fit = matches!(kind, Kind::Progress(_));
                        let used = ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            ui.vertical(|ui| {
                                if !self.body(ui, kind) {
                                    open = false;
                                }
                            })
                            .response
                            .rect
                            .height()
                        });
                        // the progress window fits what it shows: hiding the details or picking a
                        // shorter tab closes the empty space below the buttons, on every system
                        if fit {
                            let want = (used.inner + 28.0).round().max(110.0);
                            let now = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size());
                            if let Some(now) = now.filter(|s| (s.y - want).abs() > 1.5) {
                                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(now.x, want)));
                            }
                        }
                    });
                    if d.again.is_some() {
                        if ctx.input(|i| i.viewport().focused) != Some(true) {
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                        }
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    // Esc or Cmd/Ctrl+W closes this window; Cmd/Ctrl+Q ends the app
                    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
                        QUIT.store(true, Ordering::SeqCst);
                        if let Some(c) = self.e.ctx.lock().unwrap().clone() {
                            c.request_repaint();
                        }
                    }
                    if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) || ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) {
                        open = false;
                    }
                });
            }
            d.open &= open;
            if !d.open {
                if let Kind::Grab(g) = &d.kind {
                    if let Some(c) = &g.crawl {
                        c.stop.store(true, Ordering::SeqCst);
                    }
                }
            }
        }
        ds.retain(|d| d.open);
        for n in std::mem::take(&mut self.dialogs) {
            match ds.iter_mut().find(|d| d.kind.key() == n.kind.key()) {
                Some(d) => d.focus = true,
                None => ds.push(n),
            }
        }
        self.dialogs = ds;
    }
    fn frame_of(&self, k: &Kind) -> (String, Vec2) {
        let name = |id: u64| self.e.state().get(id).map(|i| (i.name.clone(), i.percent())).unwrap_or_default();
        let (t, w, h) = match k {
            Kind::Add { .. } => ("Add download", 560.0, 160.0),
            Kind::Info(_) => ("Add download", 580.0, 340.0),
            Kind::Dup(..) => ("Address in the list", 440.0, 110.0),
            Kind::Batch(_) => ("Add batch", 520.0, 440.0),
            Kind::Links(_) => ("Add batch", 640.0, 500.0),
            Kind::Progress(p) => {
                let (n, f) = name(p.id);
                return (format!("{}{n}", f.map(|f| format!("{:.0}% ", f * 100.0)).unwrap_or_default()), vec2(540.0, 360.0));
            }
            Kind::Complete(_) => ("Download done", 480.0, 210.0),
            Kind::Props(_) => ("Properties", 540.0, 520.0),
            Kind::Options(_) => ("Settings", 700.0, 540.0),
            Kind::Scheduler(_) => ("Schedule", 700.0, 540.0),
            Kind::Grab(_) => ("Get site files", 620.0, 440.0),
            Kind::Zip(_) => ("ZIP contents", 460.0, 380.0),
            Kind::Columns => ("Columns", 280.0, 350.0),
            Kind::Find => ("Find", 400.0, 110.0),
            Kind::Speed(_) => ("Speed limit", 340.0, 120.0),
            Kind::Delete(..) => ("Delete", 420.0, 140.0),
            Kind::Note(_) => ("Pelican Down", 420.0, 150.0),
            Kind::Addon => ("Browser add-on", 580.0, 480.0),
            Kind::About => ("About", 400.0, 214.0),
            Kind::Update(_) => ("Update available", 420.0, 200.0),
        };
        (t.into(), vec2(w, h))
    }
    /// Draws one window's contents; false closes it.
    fn body(&mut self, ui: &mut Ui, k: &mut Kind) -> bool {
        match k {
            Kind::Add { url, auth, user, pass } => self.add_box(ui, url, auth, user, pass),
            Kind::Columns => {
                let mut ch = false;
                card(ui, |ui| {
                    for (k, n) in COLS.iter().enumerate() {
                        let n = if k == 1 { "Queue" } else { n };
                        ui.add_enabled_ui(k > 0, |ui| ch |= switch_row(ui, &mut self.opts.cols[k], n));
                    }
                });
                if ch {
                    self.save_opts();
                }
                foot(ui, |ui| !primary(ui, true, "Close"))
            }
            Kind::Info(d) => self.info(ui, d),
            Kind::Dup(id, inc) => {
                ui.label("This address is in the list.");
                let mut keep = true;
                foot(ui, |ui| {
                    let done = self.e.state().get(*id).is_some_and(|i| i.status == Status::Complete);
                    if primary(ui, true, if done { "Show file" } else { "Continue" }) {
                        if done {
                            self.open(Kind::Complete(*id));
                        } else {
                            // a fresh sign-in from the browser helps an old link continue
                            if !inc.cookies.is_empty() {
                                if let Some(i) = self.e.state().item(*id) {
                                    i.cookies = Secret(inc.cookies.clone());
                                }
                            }
                            self.resume(*id);
                        }
                        keep = false;
                    }
                    if button(ui, "Add again") {
                        self.begin_info((**inc).clone(), "", "");
                        keep = false;
                    }
                    if button(ui, "Cancel") {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Batch(d) => self.batch(ui, d),
            Kind::Links(d) => self.links(ui, d),
            Kind::Progress(d) => self.progress(ui, d),
            Kind::Complete(id) => {
                let Some(i) = self.e.state().get(*id).cloned() else { return false };
                let mut keep = true;
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::chrome::tile(ui, &i.category, 36.0);
                        ui.vertical(|ui| {
                            ui.add(Label::new(strong(&i.name, look::size(ui, look::CARD))).truncate()).on_hover_text(&i.url);
                            quiet(ui, i.size.map(fmt_size).unwrap_or_default());
                        });
                    });
                    ui.add(Label::new(i.dir.to_string_lossy()).truncate());
                });
                let mut show = self.opts.show_complete;
                if switch_row(ui, &mut show, "Show this window") {
                    self.opts.show_complete = show;
                    self.save_opts();
                }
                foot(ui, |ui| {
                    if primary(ui, true, "Open") {
                        platform::open(&i.path());
                        keep = false;
                    }
                    if button(ui, "Open with") {
                        platform::open_with(&i.path());
                        keep = false;
                    }
                    if button(ui, "Open folder") {
                        platform::reveal(&i.path());
                        keep = false;
                    }
                    if button(ui, "Close") {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Props(i) => self.props(ui, i),
            Kind::Options(d) => self.options(ui, d),
            Kind::Scheduler(d) => self.scheduler(ui, d),
            Kind::Grab(d) => self.grab(ui, d),
            Kind::Zip(s) => {
                match &*s.lock().unwrap() {
                    None => {
                        ui.label("Reading...");
                    }
                    Some(Err(e)) => {
                        ui.label(e);
                    }
                    Some(Ok(v)) => {
                        ui.label(format!("{} files", v.len()));
                        let mut none = None;
                        look::table(ui, "zip", 290.0, &[("Name", 4.0), ("Size", 1.0)], v.len(), &mut none, |k, c| if c == 0 { v[k].0.clone() } else { fmt_size(v[k].1) });
                    }
                }
                true
            }
            Kind::Find => {
                let r = field(ui, "Text", &mut self.find);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                foot(ui, |ui| {
                    if primary(ui, !self.find.is_empty(), "Find next") || enter {
                        self.find_next();
                    }
                    !button(ui, "Close")
                })
            }
            Kind::Speed(kb) => {
                look::row(ui, "Maximum", 140.0, |ui| {
                    quiet(ui, "KB/s");
                    ui.add(DragValue::new(kb).range(1..=10_000_000));
                });
                let mut keep = true;
                foot(ui, |ui| {
                    if primary(ui, true, "Use limit") {
                        self.opts.speed_kb = *kb;
                        self.opts.speed_on = true;
                        self.save_opts();
                        keep = false;
                    }
                    if button(ui, "Cancel") {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Delete(ids, files) => {
                let mut keep = true;
                ui.label(if ids.len() == 1 { "Delete this download from the list?".into() } else { format!("Delete {} downloads from the list?", ids.len()) });
                switch_row(ui, files, "Delete the files too");
                foot(ui, |ui| {
                    if primary(ui, true, "Delete") {
                        for id in ids.iter() {
                            self.e.remove(*id, *files);
                            self.sel.remove(id);
                        }
                        self.e.save();
                        keep = false;
                    }
                    if button(ui, "Cancel") {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Note(s) => {
                ui.label(s.as_str());
                foot(ui, |ui| !primary(ui, true, "OK"))
            }
            Kind::Addon => self.addon(ui),
            Kind::Update(v) => self.update_box(ui, v),
            Kind::About => {
                ui.label(strong(platform::TITLE, look::size(ui, look::SECTION)));
                quiet(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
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
                if !line.is_empty() {
                    ui.add(Label::new(line).wrap());
                }
                ui.hyperlink_to("siftullah.github.io/pelican-down", crate::update::SITE);
                if s.checking || crate::update::busy() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
                }
                let mut close = false;
                foot(ui, |ui| {
                    close = primary(ui, true, "OK");
                    if let Some(r) = s.newer.as_ref().filter(|_| !crate::update::busy()) {
                        let label = if crate::update::can_install(r) { "Update now" } else { "Open download page" };
                        if button(ui, label) {
                            crate::update::install(&self.e, ui.ctx());
                        }
                    } else if !s.checking && button(ui, "Check now") {
                        crate::update::check(&self.e, false);
                    }
                    !close
                })
            }
        }
    }
    /// Pops up by itself when a newer version is found: install and restart, later, or skip it.
    fn update_box(&mut self, ui: &mut Ui, version: &str) -> bool {
        let s = crate::update::status();
        let rel = s.newer.clone();
        ui.label(strong(format!("Pelican Down {version} is out"), look::size(ui, look::SECTION)));
        quiet(ui, format!("You have version {}.", env!("CARGO_PKG_VERSION")));
        let can = rel.as_ref().is_some_and(crate::update::can_install);
        let busy = crate::update::busy();
        if busy {
            ui.add(Label::new(if s.doing.is_empty() { "Updating..." } else { s.doing.as_str() }).wrap());
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        } else if !s.error.is_empty() {
            ui.add(Label::new(RichText::new(&s.error).color(look::pal(ui).bad)).wrap());
        } else {
            ui.add(Label::new(if can {
                "Install it now? Pelican Down downloads it, checks it, installs it and restarts. Downloads that are running stop and carry on after the restart."
            } else {
                "This copy is updated by hand: open the download page to get the new version."
            }).wrap());
        }
        if let Some(r) = &rel {
            ui.hyperlink_to("What's new", &r.page);
        }
        foot(ui, |ui| {
            if busy {
                return true;
            }
            if primary(ui, rel.is_some(), if can { "Install and restart" } else { "Open download page" }) {
                crate::update::install(&self.e, ui.ctx());
                return can;
            }
            if button(ui, "Later") {
                return false;
            }
            if button(ui, "Skip this version") {
                self.opts.update_skip = version.to_string();
                self.save_opts();
                return false;
            }
            true
        })
    }
    fn addon(&mut self, ui: &mut Ui) -> bool {
        let p = look::pal(ui);
        let dir = platform::data_dir().join("browser-addon");
        let want = crate::server::addon_version();
        let seen = crate::server::SEEN.lock().unwrap().clone();
        let (mark, ink, text) = match &seen {
            Some((b, v)) if *v == want => ("Done", p.good, format!("Connected: {b}, add-on {v}")),
            Some((b, v)) => ("Again", p.warn, format!("{b} uses add-on {v}. Press the round arrow on its card to get {want}.")),
            None => ("Wait", p.quiet, "No browser is connected.".to_string()),
        };
        let mut res = Ok(());
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                look::glyph(ui.painter(), r.center(), mark, ink);
                ui.add(Label::new(strong(text, look::size(ui, look::CARD))).wrap());
            });
            let rival = crate::server::RIVAL.lock().unwrap().clone();
            if !rival.is_empty() {
                ui.add(Label::new(RichText::new(format!("{rival} is on in that browser. It can take the same downloads. Set one of the two to off.")).color(p.warn)).wrap());
            }
            let make = |go: &dyn Fn()| more::write_addon(&dir).map(|_| go());
            ui.horizontal(|ui| {
                ui.label("1. Open the extensions page.");
                if button(ui, "Chrome") {
                    platform::extensions_page("chrome");
                }
                if button(ui, "Edge") {
                    platform::extensions_page("msedge");
                }
            });
            ui.label("2. Set Developer mode to on. Remove an old copy of this add-on.");
            ui.horizontal(|ui| {
                ui.label("3. Press Load unpacked. Paste this folder.");
                if button(ui, "Copy folder") {
                    res = make(&|| {
                        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(dir.to_string_lossy()));
                    });
                }
                if button(ui, "Show") {
                    res = make(&|| platform::open(&dir));
                }
            });
            ui.label("4. Reload your web page.");
            quiet(ui, "The add-on starts Pelican Down when Pelican Down is closed.");
        });
        let (doing, wrong) = crate::helper::note();
        let ready = crate::helper::complete();
        card(ui, |ui| {
            look::caption(ui, "Video helper");
            let state = if !doing.is_empty() {
                doing
            } else if ready {
                "Ready. The download bar shows each quality.".into()
            } else if !wrong.is_empty() {
                format!("Not installed. {wrong}")
            } else {
                "Not installed. YouTube and similar sites need it.".into()
            };
            ui.add(Label::new(state).wrap());
            if switch_row(ui, &mut self.opts.helper_auto, "Install and update automatically (yt-dlp, ffmpeg, Deno)") {
                self.save_opts();
            }
            ui.horizontal(|ui| {
                if !ready && !crate::helper::busy() && button(ui, "Install now") {
                    if !self.opts.helper_auto {
                        self.opts.helper_auto = true;
                        self.save_opts();
                    }
                    crate::helper::install(&self.e);
                }
                if button(ui, "About yt-dlp") {
                    ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/yt-dlp/yt-dlp"));
                }
            });
            quiet(ui, "Save only the videos that you have permission to save.");
        });
        if let Err(e) = res {
            self.open(Kind::Note(format!("Pelican Down cannot make the folder. {e}")));
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        foot(ui, |ui| !primary(ui, true, "Close"))
    }
    fn cat_names(&self) -> Vec<String> {
        self.opts.categories.iter().map(|c| c.name.clone()).collect()
    }
    fn queue_names(&self) -> Vec<String> {
        self.e.state().queues.iter().map(|q| q.name.clone()).collect()
    }

    fn info(&mut self, ui: &mut Ui, d: &mut InfoD) -> bool {
        if let Some(p) = d.probe.lock().unwrap().take() {
            if let Ok(p) = &p {
                if let (Some(n), false) = (&p.name, d.typed_name) {
                    d.item.name = clean_name(n);
                    d.item.category = self.opts.category_for(n, &d.item.url);
                    d.item.dir = self.opts.dir_for(&d.item.category);
                }
            }
            d.state = Some(p);
        }
        let pal = look::pal(ui);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                lab(ui, "Address");
                ui.add(Label::new(&d.item.url).truncate()).on_hover_text(&d.item.url);
            });
            if field(ui, "Name", &mut d.item.name).changed() {
                d.typed_name = true;
            }
            if combo(ui, "cat", "Type", &mut d.item.category, &self.cat_names()) {
                d.item.dir = self.opts.dir_for(&d.item.category);
            }
            if path_field(ui, "Folder", &mut d.item.dir) {
                d.typed_name = true;
            }
            switch_row(ui, &mut d.remember, &format!("Use this folder for {}", d.item.category));
            field(ui, "Note", &mut d.item.desc);
            ui.horizontal(|ui| {
                lab(ui, "Size");
                match &d.state {
                    None => quiet(ui, "Reading..."),
                    Some(Ok(p)) => ui.label(format!("{}{}", p.size.map(fmt_size).unwrap_or("Unknown".into()), if p.resumable { "" } else { ". You cannot stop and continue this download." })),
                    Some(Err(e)) => ui.add(Label::new(RichText::new(e).color(pal.bad)).wrap()),
                };
            });
        });
        let mut keep = true;
        let mut go = None;
        if d.later {
            combo(ui, "q", "Queue", &mut d.queue, &self.queue_names());
        }
        foot(ui, |ui| {
            if d.later {
                if primary(ui, true, "Add to queue") {
                    go = Some((Some(d.queue.clone()), false));
                }
                if button(ui, "Add and start queue") {
                    go = Some((Some(d.queue.clone()), true));
                }
                if button(ui, "No queue") {
                    go = Some((None, false));
                }
            } else {
                if primary(ui, true, "Start") {
                    go = Some((None, true));
                }
                if button(ui, "Later") {
                    d.later = true;
                }
            }
            if button(ui, "Cancel") {
                keep = false;
            }
        });
        if let Some((queue, start)) = go {
            if d.remember {
                let mut o = self.opts.clone();
                if let Some(c) = o.categories.iter_mut().find(|c| c.name == d.item.category) {
                    c.dir = d.item.dir.clone();
                    c.remember = true;
                }
                self.set_opts(o);
            }
            let mut i = d.item.clone();
            i.auto_name = !d.typed_name && !matches!(d.state, Some(Ok(_)));
            if let Some(Ok(p)) = &d.state {
                i.size = p.size;
            }
            i.queue = queue.clone();
            let id = self.e.add(i);
            match (queue, start) {
                (Some(q), true) => self.e.start_queue(&q),
                (None, true) => self.resume(id),
                _ => {}
            }
            if d.hangup {
                if let Some(q) = self.e.state().queues.first_mut() {
                    q.hangup = true;
                }
            }
            keep = false;
        }
        keep
    }
}

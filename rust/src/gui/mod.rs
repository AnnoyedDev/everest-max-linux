use crate::config::{Action, Binding, Config, DisplayKey, HostKey, PowerOp, DISPLAY_KEY_NAMES};
use crate::device::Device;
use crate::protocol::{self as p, Effect, MacroEvent};
use crate::setup::{self, Check};
use crate::theme::{self, Icons, ACCENT, ACCENT_RGB, BAD, DIM, GAP, GAP_L, HOST, INK, I_L, I_M, I_S, KEYBED, KEYCAP, LINE, LINE_STRONG, MUTED, OK, T_BIG, UV, WARN};
use crate::pad::{self, Kind};
use crate::{actions, apply, audio, fx, icons, images, keys, stats};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use crate::fx::mix;
use crate::i18n::t;

mod bindings;
mod dock;
mod lighting;
mod pads;
mod screens;
mod system;

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Eclairage,
    Touches,
    Ecrans,
    Dock,
    Pads,
    Systeme,
}

const PAGES: [(Page, &str, &str); 6] = [
    (Page::Eclairage, "palette", "Éclairage"),
    (Page::Touches, "keyboard", "Touches & macros"),
    (Page::Ecrans, "screens", "Touches écran"),
    (Page::Dock, "dial", "Dock média"),
    (Page::Pads, "pad", "Pads"),
    (Page::Systeme, "settings", "Système"),
];

const EFFECT_ICONS: [&str; 9] = ["fx-static", "fx-wave", "fx-tornado", "fx-breath", "fx-reactive", "fx-matrix", "brush", "fx-yeti", "power"];

const SAVER_TYPES: [(u8, &str); 13] = [
    (0, "Image"), (1, "Horloge"), (2, "Horloge (variante)"), (3, "Minuteur"), (4, "Chronomètre"), (7, "Volume"), (8, "Luminosité"),
    (9, "PC info : CPU"), (10, "PC info : GPU"), (11, "PC info : disque"), (12, "PC info : RAM"), (13, "PC info : internet"), (14, "APM"),
];
const DOCK_MENUS: [(u8, &str); 8] = [(0, "Horloge"), (1, "Profil"), (2, "Éclairage"), (3, "Volume"), (4, "Luminosité"), (5, "PC info"), (6, "APM"), (7, "Personnalisé")];

#[derive(Clone, Copy, PartialEq)]
struct DockEdit {
    menus: u8,
    color: [u8; 3],
    saver_type: u8,
    saver_on: bool,
    off_on: bool,
    saver_secs: u16,
    off_secs: u16,
}

impl DockEdit {
    fn from(i: &[u8; 29]) -> DockEdit {
        let s = i[p::EXT_SCREEN_SETUP];
        DockEdit {
            menus: i[p::EXT_SHOW_MENU],
            color: [i[p::EXT_MENU_COLOR], i[p::EXT_MENU_COLOR + 1], i[p::EXT_MENU_COLOR + 2]],
            saver_type: s >> 4,
            saver_on: s & 1 != 0,
            off_on: s & 2 != 0,
            saver_secs: u16::from_le_bytes([i[p::EXT_SAVER], i[p::EXT_SAVER + 1]]).clamp(5, 1800),
            off_secs: u16::from_le_bytes([i[p::EXT_TURNOFF], i[p::EXT_TURNOFF + 1]]).clamp(5, 1800),
        }
    }

    fn setup(&self) -> u8 {
        self.saver_type << 4 | (self.off_on as u8) << 1 | self.saver_on as u8
    }
}

#[derive(Default)]
struct Rec {
    events: Vec<MacroEvent>,
    done: Option<Result<(), String>>,
}

struct Recorder {
    key: &'static str,
    stop: Arc<std::sync::atomic::AtomicBool>,
    rec: Arc<Mutex<Rec>>,
}

fn record_macro(stop: Arc<std::sync::atomic::AtomicBool>, out: Arc<Mutex<Rec>>, ctx: egui::Context) {
    let (started, mut last) = (Instant::now(), Instant::now());
    let r = crate::input::read_keys(|ev| {
        let mut s = out.lock().unwrap();
        if let Some(k) = ev.and_then(|(code, down)| crate::input::name_of(code).and_then(keys::by_name).filter(|k| k.dll != 0).map(|k| (k.dll, down))) {
            let (key, down) = k;
            if down || s.events.iter().any(|e| e.key == key && e.action == 2) {
                if let Some(prev) = s.events.last_mut() {
                    prev.delay = last.elapsed().as_millis().min(65535) as u16;
                }
                s.events.push(MacroEvent { key, page: 0, action: if down { 2 } else { 1 }, delay: 30 });
                last = Instant::now();
                ctx.request_repaint();
            }
        }
        !stop.load(std::sync::atomic::Ordering::Relaxed) && started.elapsed() < Duration::from_secs(120) && s.events.len() < 400
    });
    out.lock().unwrap().done = Some(r);
    ctx.request_repaint();
}

type Task = Box<dyn FnOnce(&mut Device, &dyn Fn(f32)) -> Result<(), String> + Send>;

#[derive(Default)]
struct JobState {
    message: String,
    progress: Option<f32>,
    pending: usize,
    ok: Option<bool>,
    /// A device job just finished: the status bar adds a quiet "terminé".
    done: bool,
}

/// What the background thread last saw: keyboard, service, MacroPad, DisplayPad.
#[derive(Default)]
struct Status([AtomicBool; 4]);

impl Status {
    /// Forks systemctl and scans hidraw, so it stays off the UI thread. True when something changed.
    fn poll(&self) -> bool {
        let now = [crate::device::find_hidraw().is_ok(), setup::service_active(), pad::connected(Kind::MacroPad), pad::connected(Kind::DisplayPad)];
        let mut changed = false;
        for (slot, v) in self.0.iter().zip(now) {
            changed |= slot.swap(v, Relaxed) != v;
        }
        changed
    }
}

static NO_PICKER: AtomicBool = AtomicBool::new(false);

pub struct App {
    cfg: Config,
    saved: Config,
    page: Page,
    save_flash: bool,
    brush: [u8; 3],
    erase: bool,
    selected: Option<&'static str>,
    state: Arc<Mutex<JobState>>,
    tasks: mpsc::Sender<(String, Option<Kind>, Task)>,
    sinks: Vec<(String, String)>,
    previews: Vec<Option<(DisplayKey, egui::TextureHandle)>>,
    pad_tab: Kind,
    pad_sel: usize,
    pad_page: usize,
    dock_preview: Option<(String, egui::TextureHandle)>,
    logo: Option<egui::TextureHandle>,
    icons: Icons,
    connected: bool,
    service_on: bool,
    status: Arc<Status>,
    checks: Vec<Check>,
    show_setup: bool,
    setup_result: Arc<Mutex<Option<(Config, Vec<String>)>>>,
    setup_running: bool,
    gallery: Option<usize>,
    gallery_search: String,
    learning: Option<Arc<Mutex<Option<Result<(usize, u8), String>>>>>,
    learning_fn: bool,
    start: Instant,
    ext: Arc<Mutex<Option<[u8; 29]>>>,
    dock_edit: Option<DockEdit>,
    audio_list: Vec<audio::Source>,
    ifaces: Vec<(String, Option<u32>)>,
    update_info: Option<String>,
    update_confirm: bool,
    update_pending: bool,
    show_translate: bool,
    show_heat: bool,
    heat: (Instant, BTreeMap<String, u64>),
    recorder: Option<Recorder>,
}

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn scale(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * k.clamp(0.0, 1.0)) as u8)
}

fn hue(h: f32) -> [u8; 3] {
    let c: Color32 = egui::ecolor::Hsva::new(h.rem_euclid(1.0), 1.0, 1.0, 1.0).into();
    [c.r(), c.g(), c.b()]
}

fn hash(x: f32) -> f32 {
    ((x * 127.1).sin() * 43758.547).fract().abs()
}

fn preview(e: &Effect, custom: &BTreeMap<u8, [u8; 3]>, matrix: u8, nx: f32, ny: f32, t: f32) -> Color32 {
    let sp = 0.25 + e.speed as f32 / 100.0 * 2.0;
    let (x, y) = match e.direction {
        1 => (1.0 - nx, ny),
        2 => (ny, nx),
        3 => (1.0 - ny, nx),
        _ => (nx, ny),
    };
    let alt = e.color2.unwrap_or(scale(e.color, 0.12));
    let rgb = match e.effect {
        0 => e.color,
        1 if e.rainbow => hue(x - t * sp * 0.25),
        1 => mix(e.color, alt, ((x * 6.0 - t * sp * 2.0).sin() + 1.0) / 2.0),
        2 => {
            let a = ((y - 0.5).atan2((x - 0.5) * 2.4) / std::f32::consts::TAU + 0.5 + t * sp * 0.2).fract();
            if e.rainbow { hue(a) } else { mix(e.color, alt, a) }
        }
        3 => {
            let k = 0.08 + 0.92 * (((t * sp * 1.5).sin() + 1.0) / 2.0);
            scale(if e.rainbow { hue(t * 0.05) } else { e.color }, k)
        }
        4 => {
            let k = matrix as f32;
            let beat = t * sp * 0.6 + hash(k * 0.37);
            let v = if hash(k * 7.3 + beat.floor()) > 0.86 { (1.0 - beat.fract()).powi(3) } else { 0.0 };
            mix(e.background, if e.rainbow { hue(x) } else { e.color }, v)
        }
        5 => mix(e.background, e.color, (y * 1.5 - t * sp * 0.6 + hash(x)).fract().powf(4.0)),
        6 => custom.get(&matrix).copied().unwrap_or([6, 18, 32]),
        7 => mix(e.color, [235, 248, 255], ((x * 9.0 + t * sp).sin() * 0.5 + 0.5) * 0.6),
        _ => [0, 0, 0],
    };
    c32(scale(rgb, 0.15 + 0.85 * e.brightness as f32 / 100.0))
}

fn dialog(zenity: &[&str], kdialog: &[&str]) -> Option<String> {
    // shortcut: the window freezes while the dialog is open; move this to a thread with a result slot if that hurts.
    let out = std::process::Command::new("zenity").args(zenity).output().or_else(|_| std::process::Command::new("kdialog").args(kdialog).output());
    let Ok(out) = out else {
        NO_PICKER.store(true, Relaxed);
        return None;
    };
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn pick_file(title: &str, images_only: bool) -> Option<String> {
    let mut args = vec!["--file-selection", "--title", title];
    if images_only {
        args.push("--file-filter=Images | *.png *.jpg *.jpeg *.gif *.bmp *.webp");
    }
    dialog(&args, &["--getopenfilename", "."])
}

fn save_file(title: &str, name: &str) -> Option<String> {
    dialog(&["--file-selection", "--save", "--confirm-overwrite", "--title", title, "--filename", name], &["--getsavefilename", name])
}

fn binding_color(b: Option<&Binding>) -> Color32 {
    match b {
        None | Some(Binding::ParDefaut) => Color32::TRANSPARENT,
        Some(Binding::Desactivee) => Color32::from_rgb(0xD9, 0x70, 0x6B),
        Some(Binding::Touche { .. }) => Color32::from_rgb(0x6A, 0xA8, 0xF0),
        Some(Binding::Raccourci { .. }) => Color32::from_rgb(0x4F, 0xBF, 0x9A),
        Some(Binding::Fonction { .. }) => Color32::from_rgb(0xD9, 0xA0, 0x57),
        Some(Binding::Macro { .. }) => Color32::from_rgb(0xA9, 0x8B, 0xF0),
    }
}

fn group_label(g: &str) -> (&'static str, &'static str) {
    match g {
        "Media" => ("music", t("Multimédia")),
        "Mouse" => ("mouse", t("Souris")),
        "Profile" => ("layers", t("Profils")),
        "OS Commands" => ("cpu", t("Système")),
        "Keyboard Shortcuts" => ("keyboard", t("Touches F13–F24")),
        _ => ("bolt", t("Autres")),
    }
}

/// Icon, label and a constructor, one row per variant.
type Kinds<T, const N: usize> = [(&'static str, &'static str, fn() -> T); N];

/// Binding kinds in tile order.
fn binding_kinds() -> Kinds<Binding, 6> {
    [
        ("undo", t("Par défaut"), || Binding::ParDefaut),
        ("x", t("Désactivée"), || Binding::Desactivee),
        ("arrow-right", t("Autre touche"), || Binding::Touche { target: "A".into() }),
        ("keyboard", t("Raccourci"), || Binding::Raccourci { key: "C".into(), mods: p::MOD_CTRL }),
        ("playpause", t("Fonction"), || Binding::Fonction { value: 183, label: "Play/Pause".into() }),
        ("bolt", t("Macro"), || Binding::Macro { mode: 1, events: vec![] }),
    ]
}

/// Row of `binding_kinds` a binding belongs to; the test below keeps the two in step.
fn binding_kind(b: &Binding) -> usize {
    match b {
        Binding::ParDefaut => 0,
        Binding::Desactivee => 1,
        Binding::Touche { .. } => 2,
        Binding::Raccourci { .. } => 3,
        Binding::Fonction { .. } => 4,
        Binding::Macro { .. } => 5,
    }
}

const ACTION_MULTI: usize = 10;
const ACTION_PAGE: usize = 11;

/// Action kinds in menu order.
fn action_kinds() -> Kinds<Action, 14> {
    [
        ("x", t("Aucune"), || Action::Aucune),
        ("terminal", t("Lancer un programme"), || Action::Commande { cmd: String::new() }),
        ("globe", t("Ouvrir un site"), || Action::Url { url: "https://".into() }),
        ("folder", t("Ouvrir un dossier"), || Action::Dossier { path: String::new() }),
        ("music", t("Jouer un son"), || Action::Son { file: String::new(), sink: String::new(), volume: 85 }),
        ("keyboard", t("Raccourci clavier"), || Action::Raccourci { keys: "ctrl+c".into() }),
        ("power", t("Système"), || Action::Systeme { op: PowerOp::Verrouiller }),
        ("arrow-down", t("Appuyer une touche"), || Action::ToucheBas { key: "a".into() }),
        ("arrow-up", t("Relâcher une touche"), || Action::ToucheHaut { key: "a".into() }),
        ("timer", t("Attendre"), || Action::Delai { ms: 100 }),
        ("layers", t("Plusieurs actions"), || Action::Multi { actions: vec![] }),
        ("pad", t("Page du DisplayPad"), || Action::Page { page: 0 }),
        ("playpause", t("Lecteur multimédia"), || Action::Media { op: "PlayPause".into(), player: String::new() }),
        ("record", t("OBS Studio"), || Action::Obs { request: "SetCurrentProgramScene".into(), arg: String::new() }),
    ]
}

/// Row of `action_kinds` an action belongs to; the test below keeps the two in step.
fn action_kind(a: &Action) -> usize {
    match a {
        Action::Aucune => 0,
        Action::Commande { .. } => 1,
        Action::Url { .. } => 2,
        Action::Dossier { .. } => 3,
        Action::Son { .. } => 4,
        Action::Raccourci { .. } => 5,
        Action::Systeme { .. } => 6,
        Action::ToucheBas { .. } => 7,
        Action::ToucheHaut { .. } => 8,
        Action::Delai { .. } => 9,
        Action::Multi { .. } => ACTION_MULTI,
        Action::Page { .. } => ACTION_PAGE,
        Action::Media { .. } => 12,
        Action::Obs { .. } => 13,
    }
}

fn learn_key() -> Result<(usize, u8), String> {
    let mut d = Device::open()?;
    let mut prev = [0u8; 64];
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end {
        if let Some(r) = d.read(Duration::from_millis(200)) {
            if r[0] == 0x01 {
                for byte in 1..64 {
                    let newly = r[byte] & !prev[byte];
                    if newly != 0 {
                        return Ok((byte, newly.trailing_zeros() as u8));
                    }
                }
                prev = r;
            }
        }
    }
    Err(t("aucune touche détectée").into())
}

/// `glow` adds the LED halo: right for the lighting preview, wrong where the fill is a category.
fn keyboard(ui: &mut egui::Ui, layout: &str, fill: &dyn Fn(&str, f32, f32) -> Color32, badge: &dyn Fn(&str) -> bool, selected: Option<&str>, paint: bool, glow: bool) -> Option<&'static str> {
    let rows = keys::rows(layout);
    let width = rows.iter().map(|r| r.iter().map(|c| c.2).sum::<f32>()).fold(0.0, f32::max);
    let u = ((ui.available_width() - 28.0) / width).clamp(24.0, 46.0);
    let size = Vec2::new(width * u + 28.0, 6.0 * u + 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, if paint { Sense::click_and_drag() } else { Sense::click() });
    let painter = ui.painter_at(rect.expand(4.0));
    painter.rect_filled(rect, 12.0, KEYBED);
    let pointer = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
    let hit = resp.clicked() || (paint && resp.dragged());
    let mut out = None;
    for (r, row) in rows.iter().enumerate() {
        let mut x = rect.left() + 14.0;
        for &(label, name, w) in row.iter() {
            if !name.is_empty() {
                let k = Rect::from_min_size(Pos2::new(x + 2.0, rect.top() + 14.0 + r as f32 * u + 2.0), Vec2::new(w * u - 4.0, u - 4.0));
                let nx = (k.center().x - rect.left()) / rect.width();
                let ny = (k.center().y - rect.top()) / rect.height();
                let col = fill(name, nx, ny);
                // Lit keys keep a dark cap: the colour shows in the legend and the bottom edge, like a real backlight.
                let (cap, legend, edge) = if glow {
                    let lum = col.r() as f32 * 0.3 + col.g() as f32 * 0.59 + col.b() as f32 * 0.11;
                    if lum < 20.0 {
                        (KEYCAP, MUTED, None)
                    } else {
                        painter.rect_filled(k.expand(2.0), 8.0, col.gamma_multiply(0.1));
                        (KEYCAP.lerp_to_gamma(col, 0.26), col.lerp_to_gamma(Color32::WHITE, 0.4), Some((KEYCAP.lerp_to_gamma(col, 0.8), 2.0)))
                    }
                } else if col == Color32::TRANSPARENT {
                    (KEYCAP, INK.gamma_multiply(0.85), None)
                } else {
                    (KEYCAP, INK.gamma_multiply(0.85), Some((col, 3.0)))
                };
                let edge = edge.unwrap_or((Color32::from_rgb(0x2A, 0x2C, 0x31), 2.0));
                painter.rect_filled(k, 6.0, edge.0);
                painter.rect_filled(Rect::from_min_max(k.min, Pos2::new(k.right(), k.bottom() - edge.1)), 6.0, cap);
                let hovered = resp.hovered() && pointer.is_some_and(|p| k.contains(p));
                if selected == Some(name) {
                    painter.rect_stroke(k.expand(1.0), 7.0, Stroke::new(2.0_f32, ACCENT), egui::StrokeKind::Outside);
                } else if hovered {
                    painter.rect_stroke(k, 6.0, Stroke::new(1.0_f32, LINE_STRONG), egui::StrokeKind::Inside);
                }
                let text = if matches!(label, "Impr" | "Défil" | "Orig" | "Suppr" | "Fin" | "Entrée" | "Espace" | "Maj") { t(label) } else { label };
                let size = (u * 0.27).clamp(9.0, 12.0);
                // the mono face has Latin letters but no arrows or ⌫
                let font = if text.chars().all(|c| (c as u32) < 0x250) { egui::FontId::monospace(size) } else { egui::FontId::proportional(size + 1.0) };
                painter.text(k.center() - Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, text, font, legend);
                if badge(name) {
                    painter.circle_filled(Pos2::new(k.right() - 5.0, k.top() + 5.0), 3.0, HOST);
                }
                if hit && pointer.is_some_and(|p| k.contains(p)) {
                    out = Some(name);
                }
            }
            x += w * u;
        }
    }
    out
}

fn close_button(ui: &mut egui::Ui, icons: &mut Icons) -> bool {
    theme::tool_button(ui, icons, "x", t("Supprimer")).clicked()
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        theme::install(&cc.egui_ctx);
        let mut cfg = Config::load();
        crate::i18n::set(&cfg.lang);
        for i in 0..4 {
            let real = matches!(cfg.bindings.get(DISPLAY_KEY_NAMES[i]), Some(Binding::Raccourci { .. } | Binding::Fonction { .. } | Binding::Macro { .. }))
                || matches!(cfg.bindings.get(DISPLAY_KEY_NAMES[i]), Some(Binding::Touche { target }) if *target != tf!("F{}", 13 + i));
            if real {
                cfg.display_keys[i].action = Action::Aucune;
            }
        }
        let state = Arc::new(Mutex::new(JobState::default()));
        let (tx, rx) = mpsc::channel::<(String, Option<Kind>, Task)>();
        let st = state.clone();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            for (what, kind, task) in rx {
                {
                    let mut s = st.lock().unwrap();
                    s.message = format!("{what}…");
                    s.progress = None;
                    s.ok = None;
                    s.done = false;
                }
                ctx.request_repaint();
                let progress = |x: f32| {
                    st.lock().unwrap().progress = Some(x);
                    ctx.request_repaint();
                };
                let r = kind.map_or_else(Device::open, pad::open).and_then(|mut d| task(&mut d, &progress));
                let mut s = st.lock().unwrap();
                s.pending = s.pending.saturating_sub(1);
                s.progress = None;
                s.ok = Some(r.is_ok());
                s.done = r.is_ok();
                s.message = match r {
                    Ok(()) => what,
                    Err(e) => format!("{what} : {e}"),
                };
                ctx.request_repaint();
            }
        });
        let status = Arc::new(Status::default());
        status.poll();
        let (st, ctx) = (status.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            if st.poll() {
                ctx.request_repaint();
            }
        });
        let checks = setup::run(&cfg);
        let update_info = setup::update_needed();
        let show_setup = update_info.is_none() && !cfg.skip_setup && checks.iter().any(|c| !c.ok && c.item != setup::Item::Device);
        let logo = icons::rasterize_svg(icons::APP_ICON, 96, 96)
            .map(|pm| cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_premultiplied([96, 96], pm.data()), egui::TextureOptions::LINEAR));
        let app = App {
            saved: cfg.clone(),
            cfg,
            page: Page::Eclairage,
            save_flash: true,
            brush: ACCENT_RGB,
            erase: false,
            selected: None,
            state,
            tasks: tx,
            sinks: actions::sinks(),
            previews: vec![None; 4 + p::PAD_KEYS],
            pad_tab: Kind::MacroPad,
            pad_sel: 0,
            pad_page: 0,
            dock_preview: None,
            logo,
            icons: Icons::default(),
            connected: status.0[0].load(Relaxed),
            service_on: status.0[1].load(Relaxed),
            status,
            checks,
            show_setup,
            setup_result: Arc::new(Mutex::new(None)),
            setup_running: false,
            gallery: None,
            gallery_search: String::new(),
            learning: None,
            learning_fn: false,
            start: Instant::now(),
            ext: Arc::new(Mutex::new(None)),
            dock_edit: None,
            audio_list: audio::sources(),
            ifaces: stats::interfaces(),
            update_info,
            update_confirm: false,
            update_pending: false,
            show_translate: false,
            show_heat: false,
            heat: (Instant::now() - Duration::from_secs(60), BTreeMap::new()),
            recorder: None,
        };
        app.read_ext();
        app
    }

    fn read_ext(&self) {
        let ext = self.ext.clone();
        self.job(t("Lecture du clavier"), move |d, _| {
            *ext.lock().unwrap() = Some(d.extend_info()?);
            Ok(())
        });
    }

    fn profiles_enabled(&self) -> Option<[bool; 5]> {
        self.ext.lock().unwrap().map(|i| p::profiles_enabled(&i[p::EXT_PROFILES..p::EXT_PROFILES + 5]))
    }

    fn set_profile_enabled(&self, n: u8, on: bool) {
        let Some(mut en) = self.profiles_enabled() else { return };
        en[n as usize - 1] = on;
        if !en.iter().any(|&e| e) {
            self.say(t("Il faut au moins un profil actif"), false);
            return;
        }
        let ext = self.ext.clone();
        self.job(&if on { tf!("Profil {} activé", n) } else { tf!("Profil {} désactivé", n) }, move |d, _| {
            let info = apply::set_profiles(d, en)?;
            *ext.lock().unwrap() = Some(info);
            Ok(())
        });
    }

    fn job(&self, what: &str, f: impl FnOnce(&mut Device, &dyn Fn(f32)) -> Result<(), String> + Send + 'static) {
        self.job_on(None, what, f);
    }

    fn job_on(&self, kind: Option<Kind>, what: &str, f: impl FnOnce(&mut Device, &dyn Fn(f32)) -> Result<(), String> + Send + 'static) {
        self.state.lock().unwrap().pending += 1;
        let _ = self.tasks.send((what.to_string(), kind, Box::new(f)));
    }

    fn say(&self, msg: impl Into<String>, ok: bool) {
        let mut s = self.state.lock().unwrap();
        s.message = msg.into();
        s.ok = Some(ok);
        s.done = false;
    }

    fn layout(&self) -> String {
        if self.cfg.layout.is_empty() { keys::default_layout(crate::i18n::current()).to_string() } else { self.cfg.layout.clone() }
    }

    fn layout_menu(ui: &mut egui::Ui, layout: &mut String) {
        let shown = keys::LAYOUTS.iter().find(|l| l.0 == layout.as_str()).map_or(layout.as_str(), |l| l.1).to_string();
        egui::ComboBox::from_id_salt("quick-layout").selected_text(shown).width(170.0).show_ui(ui, |ui| {
            for (code, name) in keys::LAYOUTS {
                ui.selectable_value(layout, code.to_string(), name);
            }
        });
        ui.label(RichText::new(t("Disposition")).color(DIM));
    }

    fn ic(&mut self, ctx: &egui::Context, name: &str) -> egui::Image<'static> {
        self.icons.image(ctx, name, 16.0, MUTED)
    }

    fn sidebar(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("nav").exact_size(248.0).resizable(false)
            .frame(egui::Frame::default().fill(theme::PANEL).stroke(Stroke::new(1.0_f32, LINE)).inner_margin(egui::Margin::symmetric(16, 20)))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    if let Some(l) = &self.logo {
                        ui.add(egui::Image::new((l.id(), Vec2::splat(32.0))));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("Everest Max").font(theme::title_font(15.0)).color(INK));
                        ui.label(RichText::new("Base Camp").small().color(MUTED));
                    });
                });
                ui.add_space(16.0);
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (ok, on, off) in [(self.connected, t("Clavier connecté"), t("Clavier absent")), (self.service_on, t("Service actif"), t("Service arrêté"))] {
                        ui.horizontal(|ui| {
                            theme::status_dot(ui, ok);
                            ui.label(RichText::new(if ok { on } else { off }).size(13.0).color(if ok { DIM } else { BAD }));
                        });
                    }
                });
                ui.add_space(16.0);
                ui.label(RichText::new(t("Profil")).small().color(MUTED));
                let enabled = self.profiles_enabled();
                egui::Frame::default().fill(theme::WELL).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(2).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        // five equal buttons across the panel
                        let w = ((ui.available_width() - 4.0 * 2.0) / 5.0).floor();
                        for n in 1..=5u8 {
                            let sel = self.cfg.profile == n;
                            let on = enabled.is_none_or(|e| e[n as usize - 1]);
                            let col = if sel { ACCENT } else if on { DIM } else { MUTED.gamma_multiply(0.6) };
                            let b = egui::Button::new(RichText::new(n.to_string()).font(egui::FontId::monospace(13.0)).color(col))
                                .min_size(Vec2::new(w, 28.0)).corner_radius(8).stroke(Stroke::NONE)
                                .fill(if sel { theme::ACCENT_SOFT } else { Color32::TRANSPARENT });
                            let state = if on { t("Actif sur le clavier, clic droit pour désactiver") } else { t("Désactivé sur le clavier, clic droit pour activer") };
                            let name = self.cfg.profile_name(n);
                            let r = ui.scope(|ui| {
                                ui.spacing_mut().button_padding.x = 0.0;
                                ui.add(b)
                            }).inner.on_hover_text(if name.is_empty() { state.to_string() } else { format!("{name}\n{state}") });
                            if r.clicked() {
                                self.cfg.switch_profile(n);
                            }
                            r.context_menu(|ui| {
                                if ui.button(if on { t("Désactiver sur le clavier") } else { t("Activer sur le clavier") }).clicked() {
                                    self.set_profile_enabled(n, !on);
                                    ui.close();
                                }
                            });
                        }
                    });
                });
                ui.add_space(16.0);
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (page, icon, label) in PAGES {
                        let warn = page == Page::Systeme && (self.checks.iter().any(|c| !c.ok) || self.update_info.is_some());
                        let r = theme::nav_button(ui, &mut self.icons, icon, t(label), self.page == page);
                        if warn {
                            ui.painter().circle_filled(Pos2::new(r.rect.right() - 14.0, r.rect.center().y), 3.0, WARN);
                        }
                        if r.clicked() {
                            self.page = page;
                        }
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).font(egui::FontId::monospace(12.0)).color(MUTED));
                });
            });
    }

    fn language_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let img = self.ic(ctx, "globe");
        theme::card(ui, img, t("Langue"), |ui| {
            ui.horizontal(|ui| {
                let cur = crate::i18n::current();
                let langs = crate::i18n::LANGS.map(|l| ("", l.1));
                if let Some(i) = theme::seg(ui, &mut self.icons, &langs, |i| crate::i18n::LANGS[i].0 == cur) {
                    let code = crate::i18n::LANGS[i].0;
                    self.cfg.lang = code.to_string();
                    crate::i18n::set(code);
                    self.refresh();
                    if self.update_info.is_some() {
                        self.update_info = setup::update_needed();
                    }
                    *self.state.lock().unwrap() = JobState::default();
                }
                if ui.link(RichText::new(t("Autres langues")).small()).clicked() {
                    self.show_translate = true;
                }
            });
        });
    }

    fn statusbar(&mut self, root: &mut egui::Ui, ctx: &egui::Context) {
        let (msg, progress, pending, ok, done) = {
            let s = self.state.lock().unwrap();
            (s.message.clone(), s.progress, s.pending, s.ok, s.done)
        };
        egui::Panel::bottom("status").exact_size(36.0)
            .frame(egui::Frame::default().fill(theme::PANEL).stroke(Stroke::new(1.0_f32, LINE)).inner_margin(egui::Margin::symmetric(16, 6)))
            .show(root, |ui| {
                ui.horizontal_centered(|ui| {
                    let (icon, col) = match ok {
                        Some(true) => ("check", OK),
                        Some(false) => ("warn", BAD),
                        None if pending > 0 => ("send", ACCENT),
                        None => ("eye", DIM),
                    };
                    ui.add(self.icons.image(ctx, icon, I_M, col));
                    ui.label(RichText::new(if msg.is_empty() { t("Prêt").to_string() } else { msg }).color(if ok == Some(false) { BAD } else { INK }));
                    if done {
                        ui.label(RichText::new(t("terminé")).small().color(DIM));
                    }
                    if let Some(p) = progress {
                        ui.add(egui::ProgressBar::new(p).desired_width(220.0).show_percentage().fill(ACCENT));
                    } else if pending > 0 {
                        ui.add(egui::Spinner::new().color(ACCENT));
                    }
                    if pending > 1 {
                        ui.label(RichText::new(tf!("{} en attente", pending - 1)).small().color(DIM));
                    }
                });
            });
    }

    fn service_warning(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.service_on {
            ui.horizontal(|ui| {
                ui.add(self.icons.image(ctx, "warn", I_M, WARN));
                ui.label(RichText::new(t("Le service est arrêté : les actions ne se déclencheront pas.")).color(WARN));
                if theme::icon_button(ui, &mut self.icons, "play", t("Démarrer le service"), false).clicked() {
                    match setup::install_service() {
                        Ok(()) => self.say(t("Service démarré"), true),
                        Err(e) => self.say(tf!("Service : {}", e), false),
                    }
                    self.refresh();
                }
            });
            ui.add_space(GAP);
        }
    }

    fn refresh(&mut self) {
        self.checks = setup::run(&self.cfg);
        self.status.poll();
        self.connected = self.status.0[0].load(Relaxed);
        self.service_on = self.status.0[1].load(Relaxed);
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        theme::paint_background(ctx);
        self.connected = self.status.0[0].load(Relaxed);
        self.service_on = self.status.0[1].load(Relaxed);
        if NO_PICKER.swap(false, Relaxed) {
            self.say(t("Installe zenity ou kdialog pour choisir un fichier"), false);
        }
        self.poll_fix();
        self.sidebar(root);
        self.statusbar(root, ctx);
        egui::CentralPanel::default().frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(24, 16))).show(root, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                Page::Eclairage => self.page_lighting(ui, ctx),
                Page::Touches => self.page_keys(ui, ctx),
                Page::Ecrans => self.page_screens(ui, ctx),
                Page::Dock => self.page_dock(ui, ctx),
                Page::Pads => self.page_pads(ui, ctx),
                Page::Systeme => self.page_system(ui, ctx),
            });
        });
        self.gallery_window(ctx);
        self.setup_modal(ctx);
        self.update_modal(ctx);
        self.translate_modal(ctx);
        if self.cfg != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            if let Err(e) = self.cfg.save() {
                self.say(tf!("Sauvegarde : {}", e), false);
            }
            self.saved = self.cfg.clone();
        }
    }
}

pub fn run() -> eframe::Result {
    let icon = icons::rasterize_svg(icons::APP_ICON, 128, 128).map(|pm| {
        let rgba = pm.pixels().iter().flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        }).collect();
        egui::IconData { rgba, width: 128, height: 128 }
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1320.0, 860.0])
        .with_min_inner_size([1080.0, 700.0])
        .with_title("Everest Base Camp")
        .with_app_id("everest-basecamp");
    if let Some(i) = icon {
        viewport = viewport.with_icon(Arc::new(i));
    }
    eframe::run_native("Everest Base Camp", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_tables_agree_with_their_index_functions() {
        for (i, k) in action_kinds().iter().enumerate() {
            assert_eq!(action_kind(&k.2()), i, "{}", k.1);
        }
        for (i, k) in binding_kinds().iter().enumerate() {
            assert_eq!(binding_kind(&k.2()), i, "{}", k.1);
        }
    }
}


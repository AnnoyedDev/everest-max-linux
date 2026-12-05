use crate::icons;
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, TextStyle, TextureHandle, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

// Graphite neutrals: the keyboard preview carries the colour, the chrome stays quiet.
pub const BG: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const PANEL: Color32 = Color32::from_rgb(0x17, 0x18, 0x1C);
pub const CARD: Color32 = Color32::from_rgb(0x1C, 0x1D, 0x21);
pub const INK: Color32 = Color32::from_rgb(0xE9, 0xEA, 0xED);
pub const DIM: Color32 = Color32::from_rgb(0xA5, 0xA8, 0xB0);
pub const MUTED: Color32 = Color32::from_rgb(0x80, 0x84, 0x8D);
pub const ACCENT: Color32 = Color32::from_rgb(0x5F, 0xB4, 0xFF);
/// One step up from a card: selection, active rows, hovered controls.
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x24, 0x26, 0x2B);
pub const LINE: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18);
pub const LINE_STRONG: Color32 = Color32::from_rgba_premultiplied(28, 28, 28, 28);
pub const OK: Color32 = Color32::from_rgb(0x5C, 0xCF, 0x98);
pub const WARN: Color32 = Color32::from_rgb(0xE8, 0xA8, 0x5A);
pub const BAD: Color32 = Color32::from_rgb(0xE0, 0x70, 0x6B);
pub const WELL: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const KEYBED: Color32 = Color32::from_rgb(0x0C, 0x0D, 0x0F);
pub const KEYCAP: Color32 = Color32::from_rgb(0x1E, 0x20, 0x25);
pub const DARK_INK: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const HOST: Color32 = Color32::from_rgb(0xD8, 0xC4, 0x6A);
pub const ACCENT_RGB: [u8; 3] = [0x5F, 0xB4, 0xFF];

// Spacing sits on a 4 px grid: 4, 8, 12, 16, 24.
pub const GAP: f32 = 8.0;
pub const GAP_L: f32 = 16.0;
// Titles, in the medium weight.
pub const T_CARD: f32 = 15.0;
pub const T_BIG: f32 = 18.0;
pub const T_PAGE: f32 = 22.0;
// Icons.
pub const I_S: f32 = 14.0;
pub const I_M: f32 = 16.0;
pub const I_L: f32 = 18.0;
pub const UV: Rect = Rect { min: Pos2::ZERO, max: Pos2::new(1.0, 1.0) };

pub fn title_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

fn load_font(pattern: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    std::fs::read(String::from_utf8_lossy(&out.stdout).trim()).ok()
}

pub fn cjk_font(bold: bool) -> Option<(Vec<u8>, u32)> {
    let pattern = if bold { "sans:bold:lang=ja" } else { "sans:lang=ja" };
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}|%{index}", pattern]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let (file, index) = s.split_once('|')?;
    Some((std::fs::read(file.trim()).ok()?, index.trim().parse().unwrap_or(0)))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut title = vec![];
    if let Some(b) = load_font("Fira Sans").or_else(|| load_font("sans")) {
        fonts.font_data.insert("body".into(), Arc::new(egui::FontData::from_owned(b)));
        fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "body".into());
    }
    if let Some(b) = load_font("Fira Sans:medium").or_else(|| load_font("sans:medium")) {
        fonts.font_data.insert("medium".into(), Arc::new(egui::FontData::from_owned(b)));
        title.push("medium".to_string());
    }
    if let Some(b) = load_font("Fira Mono").or_else(|| load_font("monospace")) {
        fonts.font_data.insert("mono".into(), Arc::new(egui::FontData::from_owned(b)));
        fonts.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "mono".into());
    }
    if let Some((b, index)) = cjk_font(false) {
        let mut data = egui::FontData::from_owned(b);
        data.index = index;
        fonts.font_data.insert("cjk".into(), Arc::new(data));
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.get_mut(&fam).unwrap().push("cjk".into());
        }
    }
    title.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
    fonts.families.insert(FontFamily::Name("title".into()), title);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, title_font(T_PAGE)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ].into();
    style.spacing.item_spacing = Vec2::splat(GAP);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    // 72 wide so every number box lines up, 32 high like the buttons.
    style.spacing.interact_size = Vec2::new(72.0, 32.0);
    style.drag_value_text_style = TextStyle::Monospace;
    style.spacing.slider_width = 220.0;
    style.spacing.combo_width = 220.0;
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = Some(INK);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    v.window_corner_radius = CornerRadius::same(14);
    v.window_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) };
    v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(90) };
    v.extreme_bg_color = WELL;
    v.faint_bg_color = ACCENT_SOFT;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.5);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.slider_trailing_fill = true;
    // egui now defaults to a rectangular handle; keep the round one that matches the toggles
    v.handle_shape = egui::style::HandleShape::Circle;
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, Color32::TRANSPARENT, LINE),
        (&mut v.widgets.inactive, ACCENT_SOFT, LINE),
        (&mut v.widgets.hovered, Color32::from_rgb(0x2A, 0x2C, 0x31), LINE_STRONG),
        (&mut v.widgets.active, Color32::from_rgb(0x30, 0x32, 0x38), LINE_STRONG),
        (&mut v.widgets.open, Color32::from_rgb(0x2A, 0x2C, 0x31), LINE_STRONG),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.corner_radius = CornerRadius::same(8);
        w.fg_stroke = Stroke::new(1.5_f32, INK);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    ctx.set_global_style(style);
}

pub fn paint_background(ctx: &egui::Context) {
    ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.content_rect(), 0.0, BG);
}

#[derive(Default)]
pub struct Icons {
    cache: HashMap<(String, u32), TextureHandle>,
}

impl Icons {
    pub fn tex(&mut self, ctx: &egui::Context, name: &str, px: u32) -> egui::TextureId {
        let px = (px as f32 * ctx.pixels_per_point()).round() as u32;
        self.cache.entry((name.to_string(), px)).or_insert_with(|| {
            let img = icons::rasterize(name, px, [255, 255, 255])
                .map(|pm| egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pm.data()))
                .unwrap_or_else(|| egui::ColorImage::filled([1, 1], Color32::TRANSPARENT));
            ctx.load_texture(format!("icon-{name}-{px}"), img, egui::TextureOptions::LINEAR)
        }).id()
    }

    pub fn image(&mut self, ctx: &egui::Context, name: &str, size: f32, tint: Color32) -> egui::Image<'static> {
        egui::Image::new((self.tex(ctx, name, size as u32), Vec2::splat(size))).tint(tint)
    }
}

pub fn card<R>(ui: &mut egui::Ui, img: egui::Image<'static>, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_with(ui, img, title, |_| {}, add)
}

pub fn card_with<R>(ui: &mut egui::Ui, img: egui::Image<'static>, title: &str, extra: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_hint(ui, img, title, "", extra, add)
}

pub fn card_hint<R>(ui: &mut egui::Ui, img: egui::Image<'static>, title: &str, hint: &str, extra: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::default()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(img.tint(MUTED));
                ui.label(egui::RichText::new(title).font(title_font(T_CARD)).color(INK));
                if !hint.is_empty() {
                    ui.label(egui::RichText::new(hint).small().color(MUTED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), extra);
            });
            ui.add_space(8.0);
            add(ui)
        })
        .inner
}

pub fn page_header(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).font(title_font(T_PAGE)).color(INK));
    ui.add_space(GAP);
}

pub fn nav_button(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, label: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 8.0, ACCENT_SOFT);
        // hairline on the top edge, like light catching a raised surface
        p.line_segment([rect.left_top() + Vec2::new(6.0, 0.5), rect.right_top() + Vec2::new(-6.0, 0.5)], Stroke::new(1.0_f32, LINE_STRONG));
    } else if resp.hovered() {
        p.rect_filled(rect, 8.0, Color32::from_rgb(0x1F, 0x20, 0x24));
    }
    let col = if selected || resp.hovered() { INK } else { DIM };
    let tex = icons.tex(ui.ctx(), icon, I_M as u32);
    let ir = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(I_M));
    p.image(tex, ir, UV, col);
    p.text(Pos2::new(rect.left() + 36.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.0), col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn tile(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, label: &str, selected: bool, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if selected || resp.hovered() {
        p.rect_filled(rect, 10.0, ACCENT_SOFT);
    }
    let stroke = if selected { Stroke::new(1.0_f32, ACCENT) } else { Stroke::new(1.0_f32, if resp.hovered() { LINE_STRONG } else { LINE }) };
    p.rect_stroke(rect, 10.0, stroke, egui::StrokeKind::Inside);
    let ir = Rect::from_center_size(Pos2::new(rect.center().x, rect.center().y - 9.0), Vec2::splat(I_L));
    p.image(icons.tex(ui.ctx(), icon, I_L as u32), ir, UV, if selected { ACCENT } else { DIM });
    p.text(Pos2::new(rect.center().x, rect.center().y + 12.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(12.0), if selected { INK } else { DIM });
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), 12.0, Stroke::new(1.5_f32, ACCENT), egui::StrokeKind::Outside);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn icon_button(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, label: &str, primary: bool) -> egui::Response {
    styled_button(ui, icons, icon, label, primary, false)
}

pub fn danger_button(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, label: &str) -> egui::Response {
    styled_button(ui, icons, icon, label, true, true)
}

fn styled_button(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, label: &str, primary: bool, danger: bool) -> egui::Response {
    let ink = if primary { DARK_INK } else { INK };
    let galley = ui.painter().layout_no_wrap(label.to_string(), title_font(14.0), ink);
    let size = Vec2::new(galley.size().x + 48.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let fill = match (danger, primary) {
        (true, _) => if hovered { Color32::from_rgb(0xEA, 0x86, 0x82) } else { BAD },
        (_, true) => if hovered { Color32::WHITE } else { INK },
        _ => if hovered { ACCENT_SOFT } else { Color32::TRANSPARENT },
    };
    p.rect_filled(rect, 8.0, fill);
    if !primary {
        p.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, LINE_STRONG), egui::StrokeKind::Inside);
    }
    if resp.has_focus() {
        p.rect_stroke(rect.expand(2.0), 10.0, Stroke::new(1.5_f32, ACCENT), egui::StrokeKind::Outside);
    }
    let tex = icons.tex(ui.ctx(), icon, I_M as u32);
    let ir = Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), Vec2::splat(I_M));
    p.image(tex, ir, UV, if primary { ink } else { DIM });
    p.galley(Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, ink);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Legend entry for a mark drawn as a bar under the keys; transparent means a plain key.
pub fn chip(ui: &mut egui::Ui, color: Color32, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 12.0), Sense::hover());
        let bar = Rect::from_center_size(r.center(), Vec2::new(14.0, 3.0));
        ui.painter().rect_filled(bar, 1.5, if color == Color32::TRANSPARENT { Color32::from_rgb(0x3A, 0x3D, 0x44) } else { color });
        ui.label(egui::RichText::new(label).small().color(DIM));
    });
}

/// Legend entry for a mark drawn as a dot on the keys.
pub fn chip_dot(ui: &mut egui::Ui, color: Color32, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.0, color);
        ui.label(egui::RichText::new(label).small().color(DIM));
    });
}

/// One look for every either/or choice and every row of on/off pills. Returns the clicked index.
pub fn seg(ui: &mut egui::Ui, icons: &mut Icons, items: &[(&str, &str)], on: impl Fn(usize) -> bool) -> Option<usize> {
    seg_with(ui, icons, items, on, false, 0.0)
}

/// `icon_only` turns the label into a tooltip; `width > 0` spreads the items over that width.
pub fn seg_with(ui: &mut egui::Ui, icons: &mut Icons, items: &[(&str, &str)], on: impl Fn(usize) -> bool, icon_only: bool, width: f32) -> Option<usize> {
    let mut out = None;
    egui::Frame::default().fill(WELL).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(2).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().button_padding = Vec2::new(10.0, 3.0);
            let n = items.len().max(1) as f32;
            let w = if width > 0.0 { ((width - 6.0 - 2.0 * (n - 1.0)) / n).floor() } else { 0.0 };
            if w > 0.0 {
                ui.spacing_mut().button_padding.x = 2.0;
            }
            for (i, (icon, label)) in items.iter().enumerate() {
                let sel = on(i);
                let text = egui::RichText::new(*label).color(if sel { INK } else { DIM });
                let tint = if sel { INK } else { DIM };
                let b = if icon.is_empty() {
                    egui::Button::new(text)
                } else if icon_only {
                    egui::Button::image(icons.image(ui.ctx(), icon, I_M, tint))
                } else {
                    egui::Button::image_and_text(icons.image(ui.ctx(), icon, I_S, tint), text)
                };
                let b = if sel { b.fill(ACCENT_SOFT).stroke(Stroke::NONE) } else { b.frame_when_inactive(false) };
                let mut r = ui.add(b.corner_radius(8).min_size(Vec2::new(w, 28.0)));
                if icon_only {
                    r = r.on_hover_text(*label);
                }
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    out = Some(i);
                }
            }
        });
    });
    out
}

/// Dark inset box for lists and status blocks.
pub fn well<R>(ui: &mut egui::Ui, stroke: Color32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::default().fill(WELL).stroke(Stroke::new(1.0_f32, stroke)).corner_radius(10).inner_margin(8).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    }).inner
}

/// A small heading with a quieter remark after it, on one line.
pub fn two_tone(ui: &mut egui::Ui, title: &str, hint: &str) {
    let mut job = egui::text::LayoutJob::default();
    let font = FontId::proportional(13.0);
    job.append(title, 0.0, egui::TextFormat::simple(font.clone(), DIM));
    job.append(hint, 8.0, egui::TextFormat::simple(font, MUTED));
    ui.label(job);
}

pub fn warning(ui: &mut egui::Ui, icons: &mut Icons, text: &str) {
    ui.horizontal(|ui| {
        ui.add(icons.image(ui.ctx(), "warn", I_M, WARN));
        ui.label(egui::RichText::new(text).color(WARN));
    });
}

/// egui strokes its colour button with the widget fill, so a dark colour vanishes into the card.
pub fn color_button(ui: &mut egui::Ui, c: &mut [u8; 3]) -> egui::Response {
    let r = ui.scope(|ui| {
        ui.spacing_mut().interact_size = Vec2::new(40.0, 24.0);
        egui::color_picker::color_edit_button_srgb(ui, c)
    }).inner;
    ui.painter().rect_stroke(r.rect, 4.0, Stroke::new(1.0_f32, LINE_STRONG), egui::StrokeKind::Inside);
    r
}

/// Small square icon button for row tools (move, delete).
pub fn tool_button(ui: &mut egui::Ui, icons: &mut Icons, icon: &str, tip: &str) -> egui::Response {
    let b = egui::Button::image(icons.image(ui.ctx(), icon, I_S, DIM)).min_size(Vec2::splat(28.0));
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::splat(4.0);
        ui.add(b)
    }).inner.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Centred window over a dimmed, click-blocking backdrop.
pub fn modal(ctx: &egui::Context, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Area::new(egui::Id::unique(("dim", title))).order(egui::Order::Middle).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
        let r = ctx.content_rect();
        ui.allocate_rect(r, Sense::click());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(170));
    });
    egui::Window::new(window_title(title))
        .order(egui::Order::Foreground).collapsible(false).resizable(false).fixed_size([width, 0.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, add);
}

pub fn window_title(title: &str) -> egui::RichText {
    egui::RichText::new(title).font(title_font(T_CARD)).color(INK)
}

pub fn status_dot(ui: &mut egui::Ui, ok: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    let c = if ok { OK } else { BAD };
    ui.painter().circle_filled(r.center(), 4.0, c);
}

pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let resp = ui.horizontal(|ui| {
        let (r, mut resp) = ui.allocate_exact_size(Vec2::new(38.0, 20.0), Sense::click());
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
        let t = ui.ctx().animate_bool(resp.id, *on);
        let p = ui.painter();
        p.rect_filled(r, 10.0, Color32::from_rgb(0x2A, 0x2C, 0x31).lerp_to_gamma(ACCENT, t));
        p.circle_filled(Pos2::new(egui::lerp(r.left() + 10.0..=r.right() - 10.0, t), r.center().y), 7.0, if *on { INK } else { DIM });
        ui.label(label);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    });
    resp.inner
}

use super::*;

impl App {
    pub(super) fn action_editor(ui: &mut egui::Ui, icons: &mut Icons, ctx: &egui::Context, a: &mut Action, sinks: &[(String, String)], pages: &[String], depth: usize) {
        let kinds = action_kinds();
        let cur = action_kind(a);
        let mut sel = cur;
        ui.horizontal(|ui| {
            ui.add(icons.image(ctx, kinds[cur].0, I_M, ACCENT));
            egui::ComboBox::from_id_salt("action").selected_text(kinds[cur].1).width(210.0).show_ui(ui, |ui| {
                for (i, (icon, label, _)) in kinds.iter().enumerate() {
                    if (depth > 0 && i == ACTION_MULTI) || (pages.is_empty() && i == ACTION_PAGE) {
                        continue;
                    }
                    let img = icons.image(ctx, icon, I_M, ACCENT);
                    if ui.add(egui::Button::image_and_text(img, *label).selected(sel == i).frame(false)).clicked() {
                        sel = i;
                    }
                }
            });
        });
        if sel != cur {
            *a = kinds[sel].2();
        }
        let path = |ui: &mut egui::Ui, v: &mut String, title: &str| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(v).desired_width(220.0));
                if ui.button(t("Parcourir…")).clicked() {
                    if let Some(f) = pick_file(title, false) {
                        *v = f;
                    }
                }
            });
        };
        match a {
            Action::Commande { cmd } => {
                ui.add(egui::TextEdit::singleline(cmd).hint_text("firefox, obs, ~/script.sh …").desired_width(300.0));
            }
            Action::Url { url } => {
                ui.add(egui::TextEdit::singleline(url).desired_width(300.0));
            }
            Action::Dossier { path: p } => path(ui, p, t("Dossier")),
            Action::Son { file, sink, volume } => {
                path(ui, file, t("Fichier son"));
                ui.horizontal(|ui| {
                    ui.add(icons.image(ctx, "vol-up", 16.0, DIM));
                    ui.add(egui::Slider::new(volume, 0..=150).suffix(" %").text(t("Volume")));
                });
                ui.horizontal(|ui| {
                    ui.add(icons.image(ctx, "headphones", 16.0, DIM));
                    let shown = sinks.iter().find(|s| &s.0 == sink).map(|s| s.1.clone()).unwrap_or_else(|| t("Sortie par défaut").into());
                    egui::ComboBox::from_id_salt("sink").selected_text(shown).width(260.0).show_ui(ui, |ui| {
                        ui.selectable_value(sink, String::new(), t("Sortie par défaut"));
                        for (n, d) in sinks {
                            ui.selectable_value(sink, n.clone(), d);
                        }
                    });
                });
            }
            Action::Raccourci { keys } => {
                ui.add(egui::TextEdit::singleline(keys).hint_text("ctrl+shift+esc, super+l, playpause …").desired_width(260.0));
            }
            Action::ToucheBas { key } | Action::ToucheHaut { key } => {
                ui.add(egui::TextEdit::singleline(key).hint_text("a, enter, f13, mouseleft, wheelup").desired_width(200.0));
            }
            Action::Delai { ms } => {
                ui.add(egui::DragValue::new(ms).range(0..=600_000).suffix(" ms").speed(10));
            }
            Action::Systeme { op } => {
                // two groups of three so the row can wrap in a narrow card
                let ops = [PowerOp::Verrouiller, PowerOp::Veille, PowerOp::Hibernation, PowerOp::Deconnexion, PowerOp::Redemarrer, PowerOp::Eteindre];
                let items = [("lock", t("Verrouiller")), ("moon", t("Veille")), ("moon", t("Hibernation")), ("logout", t("Déconnexion")), ("reboot", t("Redémarrer")), ("power", t("Éteindre"))];
                ui.horizontal_wrapped(|ui| {
                    for g in 0..2 {
                        if let Some(i) = theme::seg(ui, icons, &items[g * 3..g * 3 + 3], |i| *op == ops[g * 3 + i]) {
                            *op = ops[g * 3 + i];
                        }
                    }
                });
            }
            Action::Multi { actions } => {
                let mut remove = None;
                for (i, x) in actions.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        egui::Frame::default().stroke(Stroke::new(1.0_f32, LINE)).corner_radius(4).inner_margin(8).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{:02}", i + 1)).font(theme::title_font(T_MICRO)).color(ACCENT));
                                ui.vertical(|ui| Self::action_editor(ui, icons, ctx, x, sinks, pages, depth + 1));
                                if close_button(ui, icons) {
                                    remove = Some(i);
                                }
                            });
                        });
                    });
                }
                if let Some(i) = remove {
                    actions.remove(i);
                }
                if theme::icon_button(ui, icons, "plus", t("Ajouter une étape"), false).clicked() {
                    actions.push(Action::Aucune);
                }
            }
            Action::Page { page } => {
                let shown = pages.get(*page).cloned().unwrap_or_default();
                egui::ComboBox::from_id_salt("page").selected_text(shown).width(220.0).show_ui(ui, |ui| {
                    for (i, n) in pages.iter().enumerate() {
                        ui.selectable_value(page, i, n);
                    }
                });
            }
            Action::Media { op, player } => {
                let ops = ["PlayPause", "Previous", "Next", "Stop"];
                if let Some(i) = theme::seg(ui, icons, &[("", t("Lecture/Pause")), ("", t("Précédent")), ("", t("Suivant")), ("", t("Stop"))], |i| op == ops[i]) {
                    *op = ops[i].to_string();
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Lecteur")).color(DIM));
                    let shown = if player.is_empty() { t("Le premier ouvert").to_string() } else { player.clone() };
                    egui::ComboBox::from_id_salt("player").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                        ui.selectable_value(player, String::new(), t("Le premier ouvert"));
                        for n in actions::players_cached() {
                            let base = n.split('.').next().unwrap_or(&n).to_string();
                            ui.selectable_value(player, base.clone(), base);
                        }
                    });
                });
            }
            Action::Obs { request, arg } => {
                let shown = crate::obs::REQUESTS.iter().find(|r| r.0 == request.as_str()).map_or("?", |r| t(r.1));
                egui::ComboBox::from_id_salt("obs").selected_text(shown).width(280.0).show_ui(ui, |ui| {
                    for (v, n, _) in crate::obs::REQUESTS {
                        ui.selectable_value(request, v.to_string(), t(n));
                    }
                });
                match request.as_str() {
                    "SetCurrentProgramScene" => {
                        ui.add(egui::TextEdit::singleline(arg).hint_text(t("Nom de la scène")).desired_width(260.0));
                    }
                    "ToggleInputMute" => {
                        ui.add(egui::TextEdit::singleline(arg).hint_text(t("Nom de la source (ex. Mic/Aux)")).desired_width(260.0));
                    }
                    _ => {}
                }
                ui.label(RichText::new(t("Connexion à régler dans Système → OBS Studio.")).small().color(DIM));
            }
            Action::Aucune => {}
        }
    }

    pub(super) fn art_mut(&mut self, slot: usize) -> &mut DisplayKey {
        if slot < 4 { &mut self.cfg.display_keys[slot] } else { &mut self.cfg.displaypad.page_mut(self.pad_page)[slot - 4] }
    }

    pub(super) fn art_preview(&mut self, ctx: &egui::Context, slot: usize) -> Option<egui::TextureId> {
        let dk = self.art_mut(slot).clone();
        let size = if slot < 4 { 72 } else { pad::ICON };
        let stale = self.previews[slot].as_ref().is_none_or(|(d, _)| d.image != dk.image || d.icon != dk.icon || d.text != dk.text || d.fg != dk.fg || d.bg != dk.bg || d.grid != dk.grid);
        if stale {
            if let Ok(img) = images::render(size, size, &apply::art(&dk)) {
                let tex = ctx.load_texture(format!("art{slot}"), egui::ColorImage::from_rgb([size as usize; 2], img.as_raw()), egui::TextureOptions::LINEAR);
                self.previews[slot] = Some((dk, tex));
            }
        }
        self.previews[slot].as_ref().map(|(_, t)| t.id())
    }

    pub(super) fn art_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, slot: usize) {
        let dk = self.art_mut(slot).clone();
        let tex = self.art_preview(ctx, slot);
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(152.0), Sense::hover());
            ui.painter().rect_filled(r, 10.0, KEYBED);
            if let Some(tex) = tex {
                ui.painter().image(tex, r.shrink(4.0), UV, Color32::WHITE);
            }
            ui.painter().rect_stroke(r, 10.0, Stroke::new(1.5_f32, ACCENT.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            theme::corner_ticks(ui.painter(), r.expand(4.0), ACCENT);
            ui.vertical(|ui| {
                let source = if !dk.image.is_empty() { 1 } else if !dk.icon.is_empty() { 0 } else { 2 };
                if let Some(s) = theme::seg(ui, &mut self.icons, &[("star", t("Icône")), ("image", t("Image")), ("text", t("Texte"))], |i| i == source) {
                    match s {
                        0 => {
                            self.gallery = Some(slot);
                            self.gallery_search.clear();
                        }
                        1 => {
                            if let Some(f) = pick_file(t("Image de la touche"), true) {
                                let dk = self.art_mut(slot);
                                dk.image = f;
                                dk.icon.clear();
                            }
                        }
                        _ => {
                            let dk = self.art_mut(slot);
                            dk.image.clear();
                            dk.icon.clear();
                        }
                    }
                }
                let dk = self.art_mut(slot);
                ui.add(egui::TextEdit::multiline(&mut dk.text).hint_text(t("Texte sous l'icône")).desired_rows(2).desired_width(240.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Encre")).color(DIM));
                    theme::color_button(ui, &mut dk.fg);
                    ui.label(RichText::new(t("Fond")).color(DIM));
                    theme::color_button(ui, &mut dk.bg);
                    theme::toggle(ui, &mut dk.grid, t("Grille"));
                });
            });
        });
        // the preview's corner ticks stick out 4 px; keep the next row clear of them
        ui.add_space(4.0);
    }

    pub(super) fn display_key_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, i: usize) {
        let img = self.ic(ctx, "screens");
        theme::card(ui, img, &tf!("Touche D{}", i + 1), |ui| {
            self.art_editor(ui, ctx, i);
            let (profile, dk) = (self.cfg.profile, self.cfg.display_keys[i].clone());
            if theme::icon_button(ui, &mut self.icons, "upload", t("Envoyer au clavier"), true).clicked() {
                self.job(&tf!("Image D{}", i + 1), move |d, prog| apply::display_key(d, profile, i as u8, &dk, &mut |x| prog(x)));
            }
            ui.add_space(GAP);
            ui.label(RichText::new(t("ACTION À L'APPUI")).font(theme::title_font(T_MICRO)).color(DIM));
            let had = self.cfg.display_keys[i].action != Action::Aucune;
            Self::action_editor(ui, &mut self.icons, ctx, &mut self.cfg.display_keys[i].action, &self.sinks, &[], 0);
            let has = self.cfg.display_keys[i].action != Action::Aucune;
            if had != has || !self.cfg.display_key_in_sync(i) {
                let b = apply::sync_display_key(&mut self.cfg, i);
                let name = DISPLAY_KEY_NAMES[i];
                let what = if has { tf!("{} : frappe d'origine coupée", name) } else { tf!("{} : F{} rétablie", name, 13 + i) };
                self.job(&what, move |d, _| apply::binding(d, name, &b));
            }
            if has && theme::icon_button(ui, &mut self.icons, "play", t("Tester l'action"), false).clicked() {
                let a = self.cfg.display_keys[i].action.clone();
                std::thread::spawn(move || actions::Runner::new().run(&a));
            }
        });
    }

    pub(super) fn page_screens(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Touches écran"), t("Les 4 écrans du pavé (72×72) : icône, image ou texte, et une action exécutée par l'ordinateur"));
        self.service_warning(ui, ctx);
        ui.columns(2, |cols| {
            for i in 0..4 {
                let ui = &mut cols[i % 2];
                ui.push_id(i, |ui| self.display_key_card(ui, ctx, i));
                ui.add_space(GAP);
            }
        });
    }

    pub(super) fn gallery_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.gallery else { return };
        let mut open = true;
        let name = if i < 4 { format!("D{}", i + 1) } else { format!("K{}", i - 3) };
        egui::Window::new(theme::window_title(&tf!("ICÔNE DE LA TOUCHE {}", name)))
            .open(&mut open).collapsible(false).resizable(false).default_width(760.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(self.icons.image(ctx, "search", 16.0, DIM));
                    ui.add(egui::TextEdit::singleline(&mut self.gallery_search).hint_text(t("Rechercher…")).desired_width(260.0));
                });
                ui.add_space(GAP);
                let q = self.gallery_search.to_lowercase();
                egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                    egui::Grid::new("gallery").spacing(Vec2::splat(GAP)).show(ui, |ui| {
                        let mut n = 0;
                        for (name, label) in icons::LIBRARY.iter().filter(|(n, l)| q.is_empty() || t(l).to_lowercase().contains(&q) || l.to_lowercase().contains(&q) || n.contains(&q)) {
                            let sel = self.art_mut(i).icon == *name;
                            if theme::tile(ui, &mut self.icons, name, t(label), sel, Vec2::new(84.0, 76.0)).clicked() {
                                let dk = self.art_mut(i);
                                dk.icon = name.to_string();
                                dk.image.clear();
                                self.gallery = None;
                            }
                            n += 1;
                            if n % 8 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        if !open {
            self.gallery = None;
        }
    }
}

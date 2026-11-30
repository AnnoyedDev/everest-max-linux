use super::*;

impl App {
    pub(super) fn page_dock(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::page_header(ui, t("Dock média"), t("Le module à gauche du clavier : écran rond, molette et touches média"));
        let loaded = self.ext.lock().unwrap().is_some();
        if self.dock_edit.is_none() {
            if let Some(info) = *self.ext.lock().unwrap() {
                self.dock_edit = Some(DockEdit::from(&info));
            }
        }
        ui.columns(2, |cols| {
            let img = self.ic(ctx, "image");
            theme::card(&mut cols[0], img, t("Écran de veille"), |ui| {
                ui.label(RichText::new(t("L'écran rond affiche ce visuel quand le dock reste inactif. Pour voir ton image, choisis le type « Image » puis applique.")).small().color(DIM));
                let path = self.cfg.dock_image.clone();
                if self.dock_preview.as_ref().is_none_or(|(p, _)| *p != path) {
                    let art = images::Art { image: &path, icon: if path.is_empty() { "dial" } else { "" }, text: "", fg: ACCENT_RGB, bg: images::BLUEPRINT, grid: true };
                    if let Ok(img) = images::render(240, 204, &art) {
                        self.dock_preview = Some((path.clone(), ctx.load_texture("dock", egui::ColorImage::from_rgb([240, 204], img.as_raw()), egui::TextureOptions::LINEAR)));
                    }
                }
                ui.horizontal_top(|ui| {
                    if let Some((_, tex)) = &self.dock_preview {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(200.0, 170.0), Sense::hover());
                        ui.painter().image(tex.id(), r, UV, Color32::WHITE);
                        theme::corner_ticks(ui.painter(), r.expand(4.0), ACCENT);
                    }
                    ui.vertical(|ui| {
                        if theme::icon_button(ui, &mut self.icons, "image", t("Choisir une image…"), false).clicked() {
                            if let Some(f) = pick_file(t("Image du dock"), true) {
                                self.cfg.dock_image = f;
                            }
                        }
                        if !self.cfg.dock_image.is_empty() && theme::icon_button(ui, &mut self.icons, "upload", t("Envoyer l'image"), true).clicked() {
                            let path = self.cfg.dock_image.clone();
                            self.job(t("Image du dock"), move |d, prog| apply::dock_image(d, &path, &mut |x| prog(x)));
                        }
                    });
                });
                ui.add_space(GAP);
                let Some(edit) = self.dock_edit.as_mut() else {
                    ui.label(RichText::new(if loaded { "…" } else { t("Lecture des réglages du dock…") }).color(DIM));
                    return;
                };
                egui::Grid::new("saver").num_columns(2).spacing(Vec2::new(GAP_L, GAP)).show(ui, |ui| {
                    ui.label(RichText::new(t("Veille")).color(DIM));
                    theme::toggle(ui, &mut edit.saver_on, "");
                    ui.end_row();
                    ui.label(RichText::new(t("Affiche")).color(DIM));
                    let shown = SAVER_TYPES.iter().find(|s| s.0 == edit.saver_type).map(|s| t(s.1)).unwrap_or("?");
                    egui::ComboBox::from_id_salt("saver-type").selected_text(shown).show_ui(ui, |ui| {
                        for (v, l) in SAVER_TYPES {
                            ui.selectable_value(&mut edit.saver_type, v, t(l));
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new(t("Après")).color(DIM));
                    ui.add(egui::Slider::new(&mut edit.saver_secs, 5..=1800).suffix(" s").logarithmic(true));
                    ui.end_row();
                    ui.label(RichText::new(t("Extinction")).color(DIM));
                    ui.horizontal(|ui| {
                        theme::toggle(ui, &mut edit.off_on, "");
                        ui.add_enabled(edit.off_on, egui::Slider::new(&mut edit.off_secs, 5..=1800).suffix(" s").logarithmic(true));
                    });
                    ui.end_row();
                });
            });
            let img = self.ic(ctx, "dial");
            theme::card(&mut cols[1], img, t("Menus de la molette"), |ui| {
                match self.dock_edit.as_mut() {
                    Some(edit) => {
                        egui::Grid::new("menus").num_columns(2).spacing(Vec2::new(GAP_L, GAP)).show(ui, |ui| {
                            for (n, (bit, label)) in DOCK_MENUS.iter().enumerate() {
                                let mut on = edit.menus & (1 << bit) != 0;
                                if theme::toggle(ui, &mut on, t(label)).changed() {
                                    edit.menus ^= 1 << bit;
                                }
                                if n % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });
                        ui.add_space(GAP);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t("Couleur des menus")).color(DIM));
                            theme::color_button(ui, &mut edit.color);
                        });
                        ui.add_space(GAP);
                        let e = *edit;
                        let ext = self.ext.clone();
                        if theme::icon_button(ui, &mut self.icons, "send", t("Appliquer au dock"), true).clicked() {
                            self.job(t("Réglages du dock"), move |d, _| {
                                let info = apply::set_dock(d, e.menus, e.color, e.setup(), e.saver_secs, e.off_secs)?;
                                *ext.lock().unwrap() = Some(info);
                                Ok(())
                            });
                        }
                    }
                    None => {
                        ui.label(RichText::new(t("Lecture des réglages du dock…")).color(DIM));
                    }
                }
            });
            cols[1].add_space(GAP);
            let img = self.ic(ctx, "clock");
            theme::card(&mut cols[1], img, t("Données envoyées par le service"), |ui| {
                theme::toggle(ui, &mut self.cfg.sync_clock, t("Heure"));
                theme::toggle(ui, &mut self.cfg.sync_volume, t("Volume du système"));
                theme::toggle(ui, &mut self.cfg.sync_pcinfo, t("PC info : CPU, GPU, disque, internet, RAM, APM"));
                ui.add_space(GAP);
                ui.label(RichText::new(t("Internet (le dock affiche 0–100 %)")).color(DIM));
                let auto = stats::default_iface().unwrap_or_default();
                let speed_of = |n: &str| self.ifaces.iter().find(|i| i.0 == n).and_then(|i| i.1);
                let label = |n: &str| match speed_of(n) { Some(s) => tf!("{}, {} Mbit/s", n, s), None => n.to_string() };
                let shown = if self.cfg.net_iface.is_empty() { tf!("Automatique ({})", label(&auto)) } else { label(&self.cfg.net_iface) };
                egui::ComboBox::from_id_salt("iface").selected_text(shown).width(280.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.cfg.net_iface, String::new(), tf!("Automatique ({})", label(&auto)));
                    for (n, _) in &self.ifaces {
                        ui.selectable_value(&mut self.cfg.net_iface, n.clone(), label(n));
                    }
                });
                if let Some(i) = theme::seg(ui, &mut self.icons, &[("", t("Réception")), ("", t("Émission")), ("", t("Le plus haut"))], |i| self.cfg.net_dir as usize == i) {
                    self.cfg.net_dir = i as u8;
                }
                let link = speed_of(if self.cfg.net_iface.is_empty() { &auto } else { &self.cfg.net_iface });
                let mut manual = self.cfg.net_max_mbps > 0;
                ui.horizontal(|ui| {
                    if theme::toggle(ui, &mut manual, t("Plafond manuel")).changed() {
                        self.cfg.net_max_mbps = if manual { link.unwrap_or(1000) } else { 0 };
                    }
                    if manual {
                        ui.add(egui::DragValue::new(&mut self.cfg.net_max_mbps).range(1..=400_000).suffix(" Mbit/s").speed(10));
                    } else {
                        ui.label(RichText::new(tf!("100 % = vitesse du lien ({})", link.map(|s| format!("{s} Mbit/s")).unwrap_or("inconnue, 1000 Mbit/s".into()))).small().color(DIM));
                    }
                });
                ui.add_space(GAP);
                if theme::icon_button(ui, &mut self.icons, "clock", t("Mettre à l'heure maintenant"), false).clicked() {
                    self.job(t("Horloge"), |d, _| apply::clock_now(d));
                }
            });
        });
        if theme::icon_button(ui, &mut self.icons, "reboot", t("Relire les réglages du clavier"), false).clicked() {
            self.dock_edit = None;
            self.read_ext();
        }
    }
}

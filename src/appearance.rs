use super::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Design {
    enabled: bool,
    dynamic: bool,
    colors: BTreeMap<String, [u8; 3]>,
}
fn fields(p: &mut ThemePalette) -> [(&'static str, &mut Color32); 17] {
    [
        ("Canvas", &mut p.bg_canvas),
        ("Sidebar", &mut p.bg_sidebar),
        ("Cards", &mut p.bg_surface),
        ("Controls", &mut p.bg_elevated),
        ("Hover", &mut p.bg_hover),
        ("Borders", &mut p.border_subtle),
        ("Dividers", &mut p.border_strong),
        ("Text", &mut p.text_primary),
        ("Secondary", &mut p.text_secondary),
        ("Muted", &mut p.text_muted),
        ("Accent", &mut p.accent),
        ("Soft accent", &mut p.accent_soft),
        ("Highlight", &mut p.accent_secondary),
        ("Success", &mut p.success),
        ("Warning", &mut p.warning),
        ("Error", &mut p.danger),
        ("Information", &mut p.info),
    ]
}
impl TaigaApp {
    pub(super) fn live_palette(&mut self, ctx: &egui::Context) {
        let design = &self.state.settings.design;
        let mut p = ThemePalette::from_preset(self.state.settings.theme);
        if design.enabled {
            for (name, c) in fields(&mut p) {
                if let Some(&[r, g, b]) = design.colors.get(name) {
                    *c = Color32::from_rgb(r, g, b);
                }
            }
        }
        if design.dynamic {
            let url = self.watch.playing_cover().or_else(|| {
                let playback = self.active_playback.as_ref()?;
                match_anime_in_library(
                    &playback.parsed,
                    &self.state.anime_list,
                    &self.state.anime_relations,
                )
                .map(|(a, ..)| a.cover_url.as_str())
            });
            if let Some([r, g, b]) = url.and_then(|u| cover_accent(ctx, u)) {
                p.accent = p.profile_ink(Color32::from_rgb(r, g, b));
                p.accent_soft = p.bg_surface.lerp_to_gamma(p.accent, 0.22);
            }
        }
        if design.enabled || design.dynamic {
            p.on_accent = contrast_text(p.accent);
        }
        if self.palette != p {
            self.palette = p;
            p.apply_to_ctx(ctx);
        }
    }
}
impl Design {
    pub(super) fn edit(&mut self, ui: &mut egui::Ui, base: ThemePreset) -> bool {
        let mut changed = ui
            .checkbox(
                &mut self.dynamic,
                "Match accent to the playing anime’s cover",
            )
            .changed();
        changed |= ui
            .checkbox(&mut self.enabled, "Custom theme colors")
            .changed();
        if self.enabled {
            let mut palette = ThemePalette::from_preset(base);
            let cols = (ui.available_width() / 160.).floor().clamp(1., 5.) as usize;
            egui::Grid::new("theme_colors")
                .num_columns(cols)
                .show(ui, |ui| {
                    for (i, (name, c)) in fields(&mut palette).into_iter().enumerate() {
                        let mut color =
                            self.colors
                                .get(name)
                                .copied()
                                .unwrap_or([c.r(), c.g(), c.b()]);
                        ui.push_id(name, |ui| {
                            ui.horizontal(|ui| {
                                if ui.color_edit_button_srgb(&mut color).changed() {
                                    self.colors.insert(name.to_owned(), color);
                                    changed = true;
                                }
                                ui.label(name);
                            });
                        });
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            if ui.button("Reset custom colors").clicked() {
                self.colors.clear();
                changed = true;
            }
        }
        changed
    }
}

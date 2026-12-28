//! Local profile artwork and layout. No artwork ships with the inventory.
use super::*;
use achievements::Progress;

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Cosmetic {
    pub art: Art,
    goal: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Studio {
    pub title: String,
    inventory: Vec<Cosmetic>,
    // Paths avoid index shifts when deleting a design.
    frame: String,
    decoration: String,
    wallpaper: Art,
    dim: u8,
    tint: u8,
    pub layout: [Vec<usize>; 2],
    pub bars: bool,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            title: String::new(),
            inventory: vec![],
            frame: String::new(),
            decoration: String::new(),
            wallpaper: Art::default(),
            dim: 55,
            tint: 0,
            layout: [vec![1, 2, 11, 5, 6, 9], vec![3, 4, 10, 12, 7, 8]],
            bars: true,
        }
    }
}

const GOALS: [(&str, &str); 7] = [
    ("", "Always available"),
    ("first-finale", "First finale"),
    ("genre-explorer", "Genre explorer"),
    ("critic", "Critic"),
    ("1000-episodes", "1,000 episodes"),
    ("century-club", "Century club"),
    ("final-boss", "Final boss"),
];

impl Cosmetic {
    fn ready(&self, progress: &Progress) -> bool {
        self.goal.is_empty() || progress.unlocked(&self.goal)
    }
}

impl Studio {
    pub fn avatar(&self, ui: &egui::Ui, av: Rect, progress: &Progress) {
        for (slot, r) in [
            (&self.frame, av.expand(av.width() * 0.10)),
            (
                &self.decoration,
                Rect::from_center_size(av.right_bottom() - av.size() * 0.11, av.size() * 0.44),
            ),
        ] {
            if slot.is_empty() {
                continue;
            }
            if let Some(item) = self
                .inventory
                .iter()
                .find(|x| x.art.path == *slot && x.ready(progress))
            {
                let size = r.size() / item.art.ratio.max(1.);
                let space = Vec2::new(size.x * item.art.ratio, size.y);
                egui::Image::new(item.art.uri())
                    .paint_at(ui, Rect::from_center_size(r.center(), space));
            }
        }
    }

    pub fn appearance(
        &self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        accent: Color32,
        art: bool,
    ) -> ThemePalette {
        let mut theme = *p;
        let mix = |bg: Color32| bg.lerp_to_gamma(accent, self.tint as f32 * 0.0028);
        theme.bg_surface = mix(p.bg_surface);
        theme.bg_elevated = mix(p.bg_elevated);
        theme.border_subtle = mix(p.border_subtle);
        if art && self.wallpaper.ratio > 0. && !self.wallpaper.path.is_empty() {
            let r = ui.clip_rect().intersect(ui.available_rect_before_wrap());
            self.wallpaper.paint(ui, r, 12);
            ui.painter()
                .rect_filled(r, 12, p.bg_canvas.gamma_multiply(self.dim as f32 / 100.));
            theme.bg_surface = theme.bg_surface.gamma_multiply(0.91);
        }
        theme
    }

    pub fn outfit(&mut self, ui: &mut egui::Ui, p: &ThemePalette, progress: &Progress) {
        section(ui, "Profile title", p, |ui| {
            ui.small("Shown with your level when Achievements is visible to visitors.");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.title, String::new(), "No title");
                let mut secret_shown = false;
                for (title, unlocked) in progress.titles() {
                    if title == "Secret achievement" && std::mem::replace(&mut secret_shown, true) {
                        continue;
                    }
                    let button = egui::Button::new(title)
                        .selected(self.title == title)
                        .wrap_mode(egui::TextWrapMode::Extend);
                    if ui
                        .add_enabled(unlocked, button)
                        .on_disabled_hover_text("Unlock this title through Progress")
                        .clicked()
                    {
                        self.title = title.into();
                    }
                }
            });
        });
        section(ui, "Artwork inventory", p, |ui| {
            ui.label("Bring your own designs. Use a square transparent image for a frame or a smaller design for the avatar corner.");
            ui.small("Keep your artwork files on this PC. You can choose an achievement to unlock each design.");
            if ui.button("Add artwork").clicked() {
                if let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "webp", "gif", "jpg", "jpeg"])
                    .pick_files()
                {
                    for path in paths {
                        let art = Art {
                            ratio: image::image_dimensions(&path)
                                .map(|(w, h)| w as f32 / h.max(1) as f32)
                                .unwrap_or(0.),
                            path: path.to_string_lossy().to_string(),
                        };
                        ui.ctx().forget_image(&art.uri());
                        if let Some(existing) =
                            self.inventory.iter_mut().find(|x| x.art.path == art.path)
                        {
                            existing.art = art;
                            continue;
                        }
                        self.inventory.push(Cosmetic {
                            art,
                            goal: String::new(),
                        });
                    }
                }
            }
            let mut remove = None;
            for (i, item) in self.inventory.iter_mut().enumerate() {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let path = &item.art.path;
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(54.), Sense::hover());
                    item.art.paint(ui, tile, 7);
                    ui.strong(truncate_str(&filename(path), 24));
                    let label = GOALS
                        .iter()
                        .find(|g| g.0 == item.goal)
                        .map_or("Choose a goal", |g| g.1);
                    egui::ComboBox::from_id_salt(("art_goal", path))
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            for (id, name) in GOALS {
                                ui.selectable_value(&mut item.goal, id.to_owned(), name);
                            }
                        });
                    let unlocked = item.ready(progress) && item.art.ratio > 0.;
                    if !unlocked {
                        ui.small(if item.art.ratio <= 0. {
                            "Unreadable image"
                        } else {
                            "Locked"
                        });
                        if self.frame == *path {
                            self.frame.clear();
                        }
                        if self.decoration == *path {
                            self.decoration.clear();
                        }
                    }
                    ui.add_enabled_ui(unlocked, |ui| {
                        for (slot, label) in
                            [(&mut self.frame, "Frame"), (&mut self.decoration, "Corner")]
                        {
                            if ui.selectable_label(*slot == *path, label).clicked() {
                                if *slot == *path {
                                    slot.clear();
                                } else {
                                    slot.clone_from(path);
                                }
                            }
                        }
                    });
                    if ui
                        .small_button("Remove")
                        .on_hover_text("Remove from inventory. Keeps the original file.")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                let path = self.inventory.remove(i).art.path;
                if self.frame == path {
                    self.frame.clear();
                }
                if self.decoration == path {
                    self.decoration.clear();
                }
            }
        });
    }

    pub fn order(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        section(ui, "Section layout", p, |ui| {
            ui.label("Drag a section within or between columns. Empty and private sections stay hidden in visitor preview.");
            if ui.small_button("Reset layout").clicked() {
                self.layout = Self::default().layout;
            }
            struct Section(usize);
            let mut change = None;
            ui.columns(2, |cols| {
                for (column, ui) in cols.iter_mut().enumerate() {
                    ui.strong(if column == 0 {
                        "Sidebar"
                    } else {
                        "Main column"
                    });
                    for (to, &id) in self.layout[column].iter().enumerate() {
                        let key = ui.make_persistent_id(("profile_section", id));
                        let width = ui.available_width();
                        let r = ui
                            .dnd_drag_source(key, Section(id), |ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::new(width, 38.), Sense::hover());
                                ui.painter().rect_filled(r, 8, p.bg_elevated);
                                for dx in [14., 19.] {
                                    for dy in [-5., 0., 5.] {
                                        ui.painter().circle_filled(
                                            r.left_center() + Vec2::new(dx, dy),
                                            1.5,
                                            p.text_secondary,
                                        );
                                    }
                                }
                                ui.painter().text(
                                    r.left_center() + Vec2::new(34., 0.),
                                    Align2::LEFT_CENTER,
                                    SECTIONS[id],
                                    FontId::proportional(14.),
                                    p.text_primary,
                                );
                            })
                            .response;
                        if let Some(payload) = r.dnd_hover_payload::<Section>() {
                            let after = self.layout[column][..to].contains(&payload.0);
                            let y = if after { r.rect.bottom() } else { r.rect.top() };
                            ui.painter()
                                .hline(r.rect.x_range(), y, Stroke::new(2_f32, p.accent));
                        }
                        if let Some(from) = r.dnd_release_payload::<Section>() {
                            change = Some((from.0, column, to));
                        }
                    }
                    let r = ui.add_sized(
                        [ui.available_width(), 34.],
                        egui::Button::new("Drop at end").sense(Sense::hover()),
                    );
                    if r.dnd_hover_payload::<Section>().is_some() {
                        ui.painter().rect_stroke(
                            r.rect,
                            8,
                            Stroke::new(2_f32, p.accent),
                            StrokeKind::Inside,
                        );
                    }
                    if let Some(from) = r.dnd_release_payload::<Section>() {
                        change = Some((from.0, column, usize::MAX));
                    }
                }
            });
            if let Some((id, column, to)) = change {
                for list in &mut self.layout {
                    list.retain(|&item| item != id);
                }
                let list = &mut self.layout[column];
                list.insert(to.min(list.len()), id);
            }
        });
    }

    pub fn normalize(&mut self) {
        let mut seen = BTreeSet::new();
        for list in &mut self.layout {
            list.retain(|&id| id > 0 && id < SECTIONS.len() && seen.insert(id));
        }
        for (column, list) in Self::default().layout.iter().enumerate() {
            self.layout[column].extend(list.iter().filter(|id| !seen.contains(*id)));
        }
    }
}

// Quantize only a small, evenly spaced sample. The dominant cluster sets the
// gradient, while a sufficiently different second color sets the highlights.
fn palette(image: &egui::ColorImage) -> Option<[[u8; 3]; 3]> {
    let mut bins = BTreeMap::new();
    for c in image
        .pixels
        .iter()
        .step_by((image.pixels.len() / 4096).max(1))
    {
        if c.a() < 230 {
            continue;
        }
        let key = [c.r() / 32, c.g() / 32, c.b() / 32];
        let weight = u32::from(key.iter().max()? - key.iter().min()?) + 1;
        *bins.entry(key).or_insert(0u32) += weight;
    }
    let dominant = *bins.iter().max_by_key(|(_, n)| **n)?.0;
    let contrast = *bins
        .iter()
        .max_by_key(|(key, n)| {
            let dist: u32 = key
                .iter()
                .zip(dominant)
                .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
                .sum();
            dist * **n
        })?
        .0;
    Some([
        dominant.map(|x| x * 12 + 8),
        contrast.map(|x| x * 25 + 16),
        contrast.map(|x| x * 16 + 140),
    ])
}

pub(super) fn design(ui: &mut egui::Ui, v: &mut Profile, s: &PersistedState) {
    ui.horizontal_wrapped(|ui| {
        v.studio.wallpaper.pick(ui, "Choose background");
        if v.studio.wallpaper.ratio > 0. {
            ui.add(
                egui::Slider::new(&mut v.studio.dim, 0..=100)
                    .text("Shade")
                    .suffix("%"),
            );
        }
        ui.add(
            egui::Slider::new(&mut v.studio.tint, 0..=100)
                .text("Card tint")
                .suffix("%"),
        );
    });
    ui.checkbox(&mut v.studio.bars, "Show live audio levels during playback");
    ui.collapsing("Colors from favorite anime", |ui| {
        if v.favorites.is_empty() {
            ui.small("Choose favorites in Showcase first.");
        }
        let index = ui.make_persistent_id("poster_palette");
        let mut chosen = ui
            .data(|d| d.get_temp::<u64>(index))
            .filter(|id| v.favorites.contains(id))
            .or_else(|| v.favorites.first().copied());
        let title = |id: u64| {
            if let Some(a) = s.anime_list.iter().find(|a| a.id == id) {
                (
                    a.display_title(s.settings.title_language),
                    a.cover_url.as_str(),
                )
            } else if let Some(a) = v.imported.get(&id) {
                (a.title.as_str(), a.cover.as_str())
            } else {
                ("Missing cover", "")
            }
        };
        if let Some(id) = chosen {
            egui::ComboBox::from_id_salt("favorite_palette")
                .selected_text(truncate_str(title(id).0, 55))
                .show_ui(ui, |ui| {
                    for id in &v.favorites {
                        ui.selectable_value(&mut chosen, Some(*id), title(*id).0);
                    }
                });
            let id = chosen.unwrap_or(id);
            ui.data_mut(|d| d.insert_temp(index, id));
            let url = title(id).1;
            if url.is_empty() {
                ui.small("No cover available.");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::Image::new(url)
                        .fit_to_exact_size(Vec2::new(48., 68.))
                        .corner_radius(6),
                );
                match ui
                    .ctx()
                    .try_load_image(url, egui::load::SizeHint::default())
                {
                    Ok(egui::load::ImagePoll::Ready { image }) => {
                        let key = index.with((url, id));
                        let picked = ui
                            .data(|d| d.get_temp::<[[u8; 3]; 3]>(key))
                            .or_else(|| palette(&image));
                        if let Some(colors) = picked {
                            ui.data_mut(|d| d.insert_temp(key, colors));
                            for color in colors {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::splat(28.), Sense::hover());
                                ui.painter().rect_filled(r, 8, rgb(color));
                            }
                            if ui.button("Apply cover theme").clicked() {
                                [v.start, v.end, v.accent] = colors;
                                v.studio.tint = 66;
                            }
                        } else {
                            ui.small("No opaque colors found.");
                        }
                    }
                    Ok(_) => {
                        ui.spinner();
                    }
                    Err(_) => {
                        ui.small("Couldn’t load cover.");
                    }
                }
            });
        }
    });
}

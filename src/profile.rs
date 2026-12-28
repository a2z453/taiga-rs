//! Local-only profile editor and visitor view.
use super::*;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use std::collections::BTreeSet;
pub(super) mod achievements;
mod editor;
mod import;
mod music;
mod studio;
mod share;
pub(crate) use share::profile_link;

pub(crate) fn write(name: &str, value: &impl Serialize) -> Result<(), String> {
    let path = data_dir_path().join(name);
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    fs::write(&tmp, data)
        .and_then(|_| fs::rename(tmp, path))
        .map_err(|e| e.to_string())
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Art {
    path: String,
    ratio: f32,
}
impl Art {
    fn pick(&mut self, ui: &mut egui::Ui, label: &str) {
        ui.horizontal(|ui| {
            if ui.button(label).clicked() {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter("Images", &["jpg", "jpeg", "png", "gif", "webp"])
                    .pick_file()
                {
                    self.path = f.to_string_lossy().into_owned();
                    self.ratio = image::image_dimensions(&f)
                        .map(|(x, y)| x as f32 / y.max(1) as f32)
                        .unwrap_or(0.);
                    ui.ctx().forget_image(&self.uri());
                }
            }
            if !self.path.is_empty() {
                if ui.small_button("×").on_hover_text("Remove image").clicked() {
                    *self = Self::default();
                } else if self.ratio <= 0. {
                    ui.colored_label(Color32::LIGHT_RED, "Unreadable image");
                } else {
                    ui.small(truncate_str(&filename(&self.path), 25));
                }
            }
        });
    }
    fn uri(&self) -> String {
        if self.path.starts_with("https://") {
            return self.path.clone();
        }
        format!("file://{}", self.path.replace('\\', "/"))
    }
    fn paint(&self, ui: &mut egui::Ui, r: Rect, radius: u8) {
        self.crop(ui, r, radius, 0.5);
    }
    fn crop(&self, ui: &mut egui::Ui, r: Rect, radius: u8, focus: f32) {
        if self.path.is_empty() || self.ratio <= 0. {
            return;
        }
        let image = egui::Image::new(self.uri());
        let ratio = match image.load_for_size(ui.ctx(), r.size()) {
            Ok(egui::load::TexturePoll::Ready { texture }) => {
                texture.size.x / texture.size.y.max(1.)
            }
            _ => self.ratio,
        };
        let scale = r.aspect_ratio() / ratio;
        let uv = Rect::from_center_size(
            Pos2::new(0.5, 0.5 + (focus - 0.5) * (1. - (1. / scale).min(1.))),
            Vec2::new(scale.min(1.), (1. / scale).min(1.)),
        );
        image.uv(uv).corner_radius(radius).paint_at(ui, r);
    }
}
fn filename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Character {
    name: String,
    art: Art,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Collection {
    name: String,
    ids: Vec<u64>,
    visible: bool,
}
const SECTIONS: [&str; 13] = [
    "Avatar & banner",
    "Bio",
    "Links",
    "Pinned anime",
    "Favorite anime",
    "Characters",
    "Achievements",
    "Taste DNA",
    "Activity and ratings",
    "Streak",
    "Collections",
    "Music",
    "Reviews",
];
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Profile {
    studio: studio::Studio,
    name: String,
    bio: String,
    links: Vec<String>,
    avatar: Art,
    banner: Art,
    focus: f32,
    imported: BTreeMap<u64, import::Favorite>,
    start: [u8; 3],
    end: [u8; 3],
    accent: [u8; 3],
    music: String,
    pin: Option<u64>,
    favorites: Vec<u64>,
    characters: Vec<Character>,
    lists: Vec<Collection>,
    showcase: Option<Vec<String>>,
    reviews: Vec<(u64, String)>,
    public: BTreeSet<String>,
    private: bool,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            studio: studio::Studio::default(),
            name: String::new(),
            bio: String::new(),
            links: vec![],
            avatar: Art::default(),
            banner: Art::default(),
            focus: 0.5,
            imported: BTreeMap::new(),
            start: [44, 35, 107],
            end: [143, 74, 152],
            accent: [197, 174, 255],
            music: String::new(),
            pin: None,
            favorites: vec![],
            characters: vec![],
            lists: vec![],
            showcase: None,
            reviews: vec![],
            public: SECTIONS[..6].iter().map(|s| s.to_string()).collect(),
            private: false,
        }
    }
}
#[derive(Default)]
pub(super) struct Page {
    progress: achievements::Progress,
    achievements: achievements::Shelf,
    saved: Profile,
    import: import::Import,
    reviewing: bool,
    draft: Option<Profile>,
    visitor: bool,
    tab: usize,
    search: String,
    notice: String,
    md: CommonMarkCache,
    music: Option<music::Player>,
    genre: String,
    compare: String,
}
fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
fn section(ui: &mut egui::Ui, title: &str, p: &ThemePalette, body: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(9.);
    Frame::new()
        .fill(p.bg_surface)
        .corner_radius(14)
        .stroke(Stroke::new(1_f32, p.border_subtle))
        .inner_margin(19)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(home::bold(ui,18.))
                    .color(p.text_primary),
            );
            ui.add_space(5.);
            body(ui);
        });
}
fn header(
    ui: &mut egui::Ui,
    v: &Profile,
    art: bool,
    p: &ThemePalette,
    s: &PersistedState,
    stats: bool,
    level_visible: bool,
    progress: &achievements::Progress,
) {
    let w = ui.available_width();
    let h = (w * 0.208).clamp(150., 300.);
    let (all, _) = ui.allocate_exact_size(Vec2::new(w, h + 84.), Sense::hover());
    let r = Rect::from_min_size(all.min, Vec2::new(w, h));
    ui.painter().rect_filled(all, 18, p.bg_surface);
    let mut mesh = egui::Mesh::default();
    for (pt, col) in [
        (r.left_top(), v.start),
        (r.right_top(), v.end),
        (r.right_bottom(), v.end),
        (r.left_bottom(), v.start),
    ] {
        mesh.colored_vertex(pt, rgb(col));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    if art && !v.banner.path.is_empty() {
        v.banner.crop(ui, r, 16, v.focus);
    } else {
        ui.painter().add(mesh);
        let paint = ui.painter().with_clip_rect(r);
        for i in 0..16 {
            paint.circle_stroke(
                r.right_center() - Vec2::new(90., -45.),
                42. + i as f32 * 20.,
                Stroke::new(1_f32, Color32::from_white_alpha(32)),
            );
        }
    }
    let side = if w > 850. { 135. } else { 108. };
    let av = Rect::from_min_size(
        r.left_bottom() + Vec2::new(26., 59. - side),
        Vec2::splat(side),
    );
    ui.painter().rect_filled(av.expand(5.), 32, p.bg_surface);
    let accent = rgb(v.accent);
    ui.painter().rect_filled(av, 27, accent);
    let name = if v.name.trim().is_empty() {
        "Anime fan"
    } else {
        v.name.trim()
    };
    ui.painter().text(
        av.center(),
        Align2::CENTER_CENTER,
        name.chars().take(1).collect::<String>().to_uppercase(),
        FontId::proportional(44.),
        contrast_text(accent),
    );
    if art {
        v.avatar.paint(ui, av, 27);
        v.studio.avatar(ui, av, progress);
    }
    let x = av.right() + 22.;
    let metrics = stats && w > 730.;
    let limit = if metrics {
        all.right() - 345.
    } else {
        all.right() - 24.
    };
    let paint = ui.painter().with_clip_rect(Rect::from_min_max(
        Pos2::new(x, r.bottom()),
        Pos2::new(limit, all.bottom()),
    ));
    paint.text(
        Pos2::new(x, r.bottom() + if level_visible { 28. } else { 40. }),
        Align2::LEFT_CENTER,
        name,
        home::bold(ui,29.),
        p.text_primary,
    );
    if level_visible {
        let mut line = format!("Lv. {}", progress.level());
        if progress.prestige() > 0 {
            line.push_str(&format!("   ·   Prestige {}", progress.prestige()));
        }
        if !v.studio.title.is_empty()
            && progress
                .titles()
                .iter()
                .any(|(title, ok)| *ok && *title == v.studio.title)
        {
            line.push_str("   /   ");
            line.push_str(&v.studio.title);
        }
        paint.text(
            Pos2::new(x, r.bottom() + 57.),
            Align2::LEFT_CENTER,
            line,
            FontId::proportional(14.),
            p.profile_ink(accent),
        );
    }
    if metrics {
        let seen: Vec<_> = s
            .anime_list
            .iter()
            .filter(|a| a.watched_episodes > 0 || a.list_status == ListStatus::Completed)
            .collect();
        let values = [
            ("WATCHED", seen.len() as u64),
            (
                "COMPLETED",
                seen.iter()
                    .filter(|a| a.list_status == ListStatus::Completed)
                    .count() as u64,
            ),
            (
                "EPISODES",
                seen.iter().map(|a| a.watched_episodes as u64).sum(),
            ),
        ];
        for (i, (label, n)) in values.iter().enumerate() {
            let cx = all.right() - 282. + i as f32 * 104.;
            ui.painter().text(
                Pos2::new(cx, r.bottom() + 30.),
                Align2::CENTER_CENTER,
                n.to_string(),
                home::bold(ui,23.),
                if p.is_dark { accent } else { p.text_primary },
            );
            ui.painter().text(
                Pos2::new(cx, r.bottom() + 56.),
                Align2::CENTER_CENTER,
                *label,
                FontId::proportional(11.),
                p.text_secondary,
            );
        }
    }
}
fn gallery(ui: &mut egui::Ui, v: &Profile, s: &PersistedState, p: &ThemePalette, characters: bool) {
    let count = if characters {
        v.characters.len()
    } else {
        v.favorites.len()
    };
    let title = if characters {
        "Characters"
    } else {
        "Favorite anime"
    };
    section(ui, &format!("{title}    {count}"), p, |ui| {
        let columns = ((ui.available_width() + 12.) / 128.).floor().max(1.) as usize;
        let width = ((ui.available_width() - 12. * (columns - 1) as f32) / columns as f32)
            .min(150.)
            .floor();
        let height = width * if characters { 1.24 } else { 1.43 };
        ScrollArea::vertical()
            .id_salt(title)
            .max_height((height + 42.) * 2.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for start in (0..count).step_by(columns) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.;
                        for i in start..(start + columns).min(count) {
                            let (tile, response) = ui.allocate_exact_size(
                                Vec2::new(width, height + 32.),
                                Sense::hover(),
                            );
                            if !ui.is_rect_visible(tile) {
                                continue;
                            }
                            let rect = Rect::from_min_size(tile.min, Vec2::new(width, height));
                            ui.painter().rect_filled(rect, 12, p.bg_elevated);
                            let name = if characters {
                                let c = &v.characters[i];
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    c.name.chars().take(1).collect::<String>(),
                                    FontId::proportional(32.),
                                    p.profile_ink(rgb(v.accent)),
                                );
                                c.art.paint(ui, rect, 12);
                                c.name.as_str()
                            } else {
                                let key = v.favorites[i];
                                let (name, url) =
                                    if let Some(a) = s.anime_list.iter().find(|a| a.id == key) {
                                        (
                                            a.display_title(s.settings.title_language),
                                            a.cover_url.as_str(),
                                        )
                                    } else if let Some(a) = v.imported.get(&key) {
                                        (a.title.as_str(), a.cover.as_str())
                                    } else {
                                        ("Unavailable", "")
                                    };
                                if !url.is_empty() {
                                    egui::Image::new(url).corner_radius(12).paint_at(ui, rect);
                                }
                                name
                            };
                            if response.hovered() {
                                ui.painter().rect_stroke(
                                    rect,
                                    12,
                                    Stroke::new(2_f32, rgb(v.accent)),
                                    StrokeKind::Inside,
                                );
                            }
                            response.on_hover_text(name);
                            ui.painter().text(
                                rect.left_bottom() + Vec2::new(0., 9.),
                                Align2::LEFT_TOP,
                                truncate_str(name, (width / 8.2) as usize),
                                FontId::proportional(14.),
                                p.text_primary,
                            );
                        }
                    });
                }
            });
    });
}

impl Page {
    pub(super) fn opening_watched(&mut self,id:u64,ep:u32){self.progress.opening(id,ep);}
    pub(super) fn tick_progress(&mut self, s: &PersistedState,tools:&workshop::Workshop) -> Option<String> {
        self.progress.tick(s,tools)
    }
    pub(super) fn load(s: &PersistedState) -> Self {
        let mut page = Self::default();
        page.saved.name = s.settings.anilist_username.clone();
        if let Ok(bytes) = fs::read(data_dir_path().join("profile.json")) {
            match serde_json::from_slice(&bytes) {
                Ok(profile) => page.saved = profile,
                Err(_) => {
                    page.notice = "Couldn't read profile.json. Check it before saving.".into()
                }
            }
        }
        page.saved.studio.normalize();
        page
    }
    pub(super) fn stop_music(&mut self) {
        self.music = None;
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui, s: &PersistedState, p: &ThemePalette) {
        if !self.visitor {
            if let Some(profile) =
                self.import
                    .show(ui.ctx(), s, self.draft.as_ref().unwrap_or(&self.saved))
            {
                self.draft = Some(profile);
                self.reviewing = true;
                self.notice = "Import preview  ·  Save changes to keep this profile.".into();
                self.stop_music();
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if self.visitor {
                    "Visitor preview"
                } else if self.reviewing {
                    "Profile preview"
                } else if self.draft.is_some() {
                    "Edit profile"
                } else {
                    "My profile"
                })
                .font(home::bold(ui,29.)).color(p.text_primary),
            );
            ui.add_space(12.);
            if self.visitor {
                if ui.button("Back to profile").clicked() {
                    self.visitor = false;
                    self.stop_music();
                }
            } else {
                if let Some(v) = &self.draft {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Save changes").color(p.on_accent).strong(),
                            )
                            .fill(p.accent),
                        )
                        .clicked()
                    {
                        match write("profile.json", v) {
                            Ok(()) => {
                                self.saved = v.clone();
                                self.draft = None;
                                self.reviewing = false;
                                self.notice.clear();
                            }
                            Err(e) => self.notice = e,
                        }
                    }
                    if ui
                        .button(if self.reviewing {
                            "Adjust profile"
                        } else {
                            "Preview changes"
                        })
                        .clicked()
                    {
                        self.reviewing = !self.reviewing;
                        self.stop_music();
                        self.notice.clear();
                    }
                    if ui.button("Cancel").clicked() {
                        self.draft = None;
                        self.reviewing = false;
                        self.notice.clear();
                        self.stop_music();
                    }
                } else {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Import from AniList")
                                    .color(p.on_accent)
                                    .strong(),
                            )
                            .fill(p.accent)
                            .corner_radius(9),
                        )
                        .clicked()
                    {
                        self.import.start(s);
                    }
                    share::controls(ui,&self.saved,s,&mut self.notice);
                    if ui.button("Edit profile").clicked() {
                        self.stop_music();
                        self.draft = Some(self.saved.clone());
                        self.reviewing = false;
                        self.notice.clear();
                    }
                }
                if ui.button("Progress").clicked() {
                    self.progress.open();
                }
                if ui.button("Preview as visitor").clicked() {
                    self.visitor = true;
                    self.stop_music();
                    self.genre.clear();
                    self.notice.clear();
                }
            }
        });
        if !self.visitor {
            self.progress.window(ui.ctx(), s, p);
        }
        if !self.notice.is_empty() && !self.visitor {
            ui.label(&self.notice);
        }
        ui.add_space(9.);
        let v = self.draft.as_ref().unwrap_or(&self.saved);
        let themed = if self.visitor && v.private {
            *p
        } else {
            v.studio.appearance(
                ui,
                p,
                rgb(v.accent),
                !self.visitor || v.public.contains(SECTIONS[0]),
            )
        };
        let p = &themed;
        let mut customize = false;
        ScrollArea::vertical()
            .id_salt(("profile", self.visitor, self.draft.is_some(), self.reviewing, if self.draft.is_some() && !self.reviewing {Some(self.tab)}else{None}))
            .show(ui, |ui| {
                if !self.visitor && !self.reviewing {
                    if let Some(v) = &mut self.draft {
                        header(ui, v, true, p, s, false, true, &self.progress);
                        editor::edit(ui, v, s, p, &mut self.tab, &mut self.search, &self.progress);
                        return;
                    }
                }
                let v = self.draft.as_ref().unwrap_or(&self.saved);
                let visitor = self.visitor;
                if visitor && v.private {
                    ui.heading("This profile is private.");
                    return;
                }
                let visible = |i: usize| !visitor || v.public.contains(SECTIONS[i]);
                header(
                    ui,
                    v,
                    visible(0),
                    p,
                    s,
                    visible(7),
                    visible(6),
                    &self.progress,
                );
                ui.add_space(6.);
                let has_content = |&id: &usize| {
                    visible(id)
                        && match id {
                            1 => !v.bio.is_empty(),
                            2 => v.links.iter().any(|u| u.starts_with("https://")),
                            3 => s.anime_list.iter().any(|a| Some(a.id) == v.pin),
                            4 => !v.favorites.is_empty(),
                            5 => !v.characters.is_empty(),
                            10 => v.lists.iter().any(|l| !visitor || l.visible),
                            11 => !v.music.is_empty(),
                            12 => v.reviews.iter().any(|(_, t)| !t.trim().is_empty()),
                            _ => true,
                        }
                };
                let has_left = v.studio.layout[0].iter().any(has_content);
                let has_right = v.studio.layout[1].iter().any(has_content);
                let mut column = |ui: &mut egui::Ui, left: bool| {
                    ui.spacing_mut().item_spacing.y = 7.;
                    for &id in &v.studio.layout[usize::from(!left)] {
                        if !has_content(&id) {
                            continue;
                        }
                        ui.push_id(("profile_panel", id), |ui| {
                            let lang = s.settings.title_language;
                            match id {
                                1 => {
                                    section(ui, "About", p, |ui| {
                                        let bio = v.bio.replace("![", "[");
                                        CommonMarkViewer::new()
                                            .explicit_image_uri_scheme(true)
                                            .show(ui, &mut self.md, &bio);
                                    });
                                }
                                2 => {
                                    ui.horizontal_wrapped(|ui| {
                                        for url in &v.links {
                                            if url.starts_with("https://") {
                                                ui.hyperlink_to(
                                                    truncate_str(
                                                        url.trim_start_matches("https://"),
                                                        42,
                                                    ),
                                                    url,
                                                );
                                            }
                                        }
                                    });
                                }
                                11 => {
                                    ui.horizontal_wrapped(|ui| {
                                        if self
                                            .music
                                            .as_ref()
                                            .is_some_and(|player| player.sink.empty())
                                        {
                                            self.music = None;
                                        }
                                        if self.music.is_some() {
                                            if ui.button("Stop music").clicked() {
                                                self.music = None;
                                            }
                                        } else if ui.button("Play profile music").clicked() {
                                            match music::Player::play(&v.music) {
                                                Ok(player) => self.music = Some(player),
                                                Err(e) => self.notice = e,
                                            }
                                        }
                                        if v.studio.bars {
                                            if let Some(player) = &self.music {
                                                player.paint(ui, p.profile_ink(rgb(v.accent)));
                                            }
                                        }
                                        if !visitor {
                                            let file=filename(&v.music);
                                            ui.add(egui::Label::new(RichText::new(&file).color(p.text_secondary).size(12.5)).truncate()).on_hover_text(file);
                                        }
                                    });
                                }

                                5 => gallery(ui, v, s, p, true),
                                3 => {
                                    if let Some(a) =
                                        s.anime_list.iter().find(|a| Some(a.id) == v.pin)
                                    {
                                        section(ui, "In the spotlight", p, |ui| {
                                            ui.horizontal(|ui| {
                                                paint_poster(
                                                    ui,
                                                    Vec2::new(108., 151.),
                                                    &a.cover_url,
                                                    a.display_title(lang),
                                                    p,
                                                );
                                                ui.vertical(|ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.label(
                                                        RichText::new(a.display_title(lang))
                                                            .size(21.)
                                                            .strong(),
                                                    );
                                                    ui.label(a.genres.join("   /   "));
                                                    ui.add_space(7.);
                                                    ui.label(
                                                        RichText::new(truncate_str(
                                                            &a.synopsis,
                                                            215,
                                                        ))
                                                        .size(14.)
                                                        .color(p.text_secondary),
                                                    );
                                                });
                                            });
                                        });
                                    }
                                }

                                4 => gallery(ui, v, s, p, false),
                                10 => {
                                    for list in &v.lists {
                                        if !visitor || list.visible {
                                            shelf(ui, &list.name, &list.ids, s, p);
                                        }
                                    }
                                }
                                12 => {
                                    section(ui, "Reviews", p, |ui| {
                                        for (id, text) in &v.reviews {
                                            if text.trim().is_empty() {
                                                continue;
                                            }
                                            if let Some(a) =
                                                s.anime_list.iter().find(|a| a.id == *id)
                                            {
                                                ui.label(
                                                    RichText::new(a.display_title(lang))
                                                        .strong()
                                                        .color(p.profile_ink(rgb(v.accent))),
                                                );
                                                ui.label(text);
                                                ui.add_space(6.);
                                            }
                                        }
                                    });
                                }
                                6 => {
                                    customize = self.achievements.show(
                                        ui,
                                        s,
                                        p,
                                        visitor,
                                        v.showcase.as_deref(),
                                        &self.progress,
                                    );
                                }
                                7..=9 => editor::details(ui, s, v, p, visitor, &mut self.genre, id),
                                _ => {}
                            }
                        });
                    }
                    if left && !visitor && has_left {
                        compatibility(ui, s, p, &mut self.compare);
                    }
                };
                let width = ui.available_width() - 18.;

                if width >= 820. && has_left && has_right {
                    let left = (width * 0.36).clamp(310., 545.);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.;
                        ui.vertical(|ui| {
                            ui.set_width(left);
                            column(ui, true);
                        });
                        ui.vertical(|ui| {
                            ui.set_width(width - left - 18.);
                            column(ui, false);
                        });
                    });
                } else {
                    ui.push_id("left", |ui| column(ui, true));
                    ui.push_id("right", |ui| column(ui, false));
                }
                if !visitor && !has_left {
                    compatibility(ui, s, p, &mut self.compare);
                }
            });
        if customize {
            self.stop_music();
            if self.draft.is_none() {
                self.draft = Some(self.saved.clone());
            }
            self.tab = editor::ACHIEVEMENTS_TAB;
            self.reviewing = false;
            self.search.clear();
            self.notice.clear();
        }
    }
}
fn shelf(ui: &mut egui::Ui, title: &str, ids: &[u64], s: &PersistedState, p: &ThemePalette) {
    section(ui, title, p, |ui| {
        ui.horizontal_wrapped(|ui| {
            for id in ids {
                if let Some(a) = s.anime_list.iter().find(|a| a.id == *id) {
                    let title = a.display_title(s.settings.title_language);
                    ui.vertical(|ui| {
                        ui.set_width(111.);
                        paint_poster(ui, Vec2::new(106., 147.), &a.cover_url, title, p);
                        ui.add(egui::Label::new(title).truncate())
                            .on_hover_text(title);
                    });
                }
            }
        });
    });
}
fn compatibility(ui: &mut egui::Ui, s: &PersistedState, p: &ThemePalette, result: &mut String) {
    section(ui, "Taste compatibility", p, |ui| {
        ui.small("Compare shared ratings locally. Exports include only rated AniList title IDs and scores.");
        ui.horizontal_wrapped(|ui| {
            let ratings: BTreeMap<u64, u32> = s
                .anime_list
                .iter()
                .filter(|a| a.user_score > 0)
                .filter_map(|a| Some((a.anilist_id?, a.user_score)))
                .collect();
            if ui.button("Export ratings").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("taiga-ratings.json")
                    .save_file()
                {
                    if path.exists() {
                        *result = "Choose a new filename to avoid overwriting a file.".into();
                    } else {
                        *result =
                            match fs::write(path, serde_json::to_vec(&ratings).unwrap_or_default())
                            {
                                Ok(()) => "Saved ratings".into(),
                                Err(e) => e.to_string(),
                            };
                    }
                }
            }
            if ui.button("Compare ratings file").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Ratings", &["json"])
                    .pick_file()
                {
                    *result = match fs::read(path)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<BTreeMap<u64, u32>>(&b).ok())
                    {
                        Some(other) => {
                            let diff: Vec<_> = ratings
                                .iter()
                                .filter_map(|(id, x)| {
                                    Some(x.abs_diff(
                                        *other.get(id).filter(|y| **y > 0 && **y <= 100)?,
                                    ))
                                })
                                .collect();
                            if diff.is_empty() {
                                "No shared ratings".into()
                            } else {
                                format!(
                                    "{:.0}% agreement across {} shared ratings",
                                    100. - diff.iter().sum::<u32>() as f32 / diff.len() as f32,
                                    diff.len()
                                )
                            }
                        }
                        None => "Choose a TaigaRS ratings export.".into(),
                    };
                }
            }
            ui.label(result.as_str());
        });
    });
}

use super::*;
use std::collections::BTreeSet;

const QUICK_TAGS: &[&str] = &[
    "Boys' Love",
    "Girls' Love",
    "Female Protagonist",
    "Male Protagonist",
];

fn tag_label(name: &str) -> &str {
    match name {
        "Boys' Love" => "BL",
        "Girls' Love" => "GL",
        _ => name,
    }
}

// Keep only meaningful, unflagged AniList tags. A missing safety flag
// must not expose a spoiler in the theme picker.
pub(super) fn themes(media: &serde_json::Value) -> Vec<String> {
    media["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| {
            t["isAdult"] == false && t["isMediaSpoiler"] == false && t["isGeneralSpoiler"] == false
        })
        .filter_map(|t| t["name"].as_str().map(str::to_owned))
        .collect()
}

struct Mood {
    name: &'static str,
    include: &'static [&'static str],
    exclude: &'static [&'static str],
    all: bool,
}

const MOODS: &[Mood] = &[
    Mood {
        name: "Wholesome",
        include: &[
            "Iyashikei",
            "Family Life",
            "Found Family",
            "Cute Girls Doing Cute Things",
        ],
        exclude: &["Horror", "Tragedy"],
        all: false,
    },
    Mood {
        name: "Dark",
        include: &["Horror", "Revenge", "Survival", "Gore", "Death Game"],
        exclude: &[],
        all: false,
    },
    Mood {
        name: "Chaotic",
        include: &["Slapstick", "Parody", "Surreal Comedy", "Satire"],
        exclude: &[],
        all: false,
    },
    Mood {
        name: "Heartbreak",
        include: &["Tragedy", "Unrequited Love", "Lost Love"],
        exclude: &[],
        all: false,
    },
    Mood {
        name: "Rom-com",
        include: &["Romance", "Comedy"],
        exclude: &[],
        all: true,
    },
    Mood {
        name: "Cozy",
        include: &["Slice of Life"],
        exclude: &["Horror", "Thriller", "Psychological"],
        all: false,
    },
    Mood {
        name: "Big feelings",
        include: &["Romance", "Drama"],
        exclude: &[],
        all: true,
    },
    Mood {
        name: "Adrenaline",
        include: &["Action", "Sports"],
        exclude: &[],
        all: false,
    },
    Mood {
        name: "Mind games",
        include: &["Mystery", "Psychological", "Thriller"],
        exclude: &[],
        all: false,
    },
    Mood {
        name: "Escapism",
        include: &["Fantasy", "Adventure", "Sci-Fi"],
        exclude: &[],
        all: false,
    },
];

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Filters {
    pub(super) dub: bool,
    min_ep: u32,
    pub(super) max_ep: u32,
    from: i32,
    through: i32,
    score: u32,
    format: Option<AnimeFormat>,
    pub(super) include: BTreeSet<String>,
    pub(super) exclude: BTreeSet<String>,
    pub(super) all: bool,

    pub(super) finished: bool,
}

impl Filters {
    fn mood(m: &Mood) -> Self {
        Self {
            include: m.include.iter().map(|g| g.to_string()).collect(),
            exclude: m.exclude.iter().map(|g| g.to_string()).collect(),
            all: m.all,
            ..Self::default()
        }
    }

    fn toggle(&mut self, genre: &str, exclude: bool) {
        let (set, opposite) = if exclude {
            (&mut self.exclude, &mut self.include)
        } else {
            (&mut self.include, &mut self.exclude)
        };
        opposite.remove(genre);
        if !set.remove(genre) {
            set.insert(genre.to_owned());
        }
    }

    fn matches_genres(&self, pick: &Pick) -> bool {
        let has = |name: &String| pick.anime.genres.contains(name) || pick.themes.contains(name);
        !self.exclude.iter().any(has)
            && (self.include.is_empty()
                || if self.all {
                    self.include.iter().all(has)
                } else {
                    self.include.iter().any(has)
                })
    }

    pub(super) fn matches(&self, pick: &Pick) -> bool {
        let a = &pick.anime;
        (!self.finished || a.airing_status == AiringStatus::Finished)
            && (self.min_ep == 0 || a.total_episodes >= self.min_ep)
            && (self.max_ep == 0 || (a.total_episodes != 0 && a.total_episodes <= self.max_ep))
            && (self.from == 0 || a.year >= self.from)
            && (self.through == 0 || (a.year > 0 && a.year <= self.through))
            && self.format.is_none_or(|f| a.format == f)
            && a.mean_score * 10.0 >= self.score as f32
            && self.matches_genres(pick)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        picks: &[Pick],
        hidden: &HashSet<u64>,
        search: &mut String,
    ) {
        let visible = || {
            picks.iter().filter(|x| {
                !hidden.contains(&x.anime.anilist_id)
                    && (!self.finished || x.anime.airing_status == AiringStatus::Finished)
            })
        };
        let mut genres = BTreeMap::<String, usize>::new();
        let mut tags = BTreeMap::<&str, usize>::new();
        for pick in visible() {
            for g in &pick.anime.genres {
                *genres.entry(g.clone()).or_default() += 1;
            }
            for tag in &pick.themes {
                *tags.entry(tag).or_default() += 1;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Mood").strong().color(p.text_secondary));
            for m in MOODS {
                let preset = Self::mood(m);
                let active = self.include == preset.include
                    && self.exclude == preset.exclude
                    && self.all == preset.all;
                let mut description = m.include.join(if m.all { " + " } else { " or " });
                if !m.exclude.is_empty() {
                    description.push_str(&format!(" without {}", m.exclude.join(", ")));
                }
                if ui
                    .selectable_label(active, m.name)
                    .on_hover_text(description)
                    .clicked()
                {
                    self.include.clear();
                    self.exclude.clear();
                    if !active {
                        self.include = preset.include;
                        self.exclude = preset.exclude;
                        self.all = preset.all;
                    }
                    search.clear();
                }
            }
            if ui.button("Clear filters").clicked() {
                *self = Self::default();
                search.clear();
            }
        });
        ui.add_space(4.0);
        for g in self.include.iter().chain(&self.exclude) {
            genres
                .entry(g.clone())
                .or_insert_with(|| tags.get(g.as_str()).copied().unwrap_or(0));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            let quick = QUICK_TAGS
                .iter()
                .map(|&tag| (tag.to_owned(), tags.get(tag).copied().unwrap_or(0)));
            for (genre, count) in quick.chain(
                genres
                    .into_iter()
                    .filter(|(name, _)| !QUICK_TAGS.contains(&name.as_str())),
            ) {
                let label = tag_label(&genre);
                let (prefix, fg, bg) = if self.exclude.contains(&genre) {
                    ("− ", p.danger, p.danger.gamma_multiply(0.13))
                } else if self.include.contains(&genre) {
                    ("+ ", p.on_accent, p.accent)
                } else {
                    ("", p.text_secondary, p.bg_elevated)
                };
                let button = egui::Button::new(
                    RichText::new(format!("{prefix}{label}  {count}"))
                        .color(fg)
                        .size(12.5),
                )
                .fill(bg)
                .stroke(Stroke::NONE)
                .corner_radius(12)
                .min_size(Vec2::new(0., 25.));
                let response = ui.add(button).on_hover_text(format!(
                    "{genre}  ·  Click to include. Right-click to exclude. Repeat to undo."
                ));
                if response.clicked() || response.secondary_clicked() {
                    self.toggle(&genre, response.secondary_clicked());
                }
            }
        });
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Match").color(p.text_secondary));
            ui.selectable_value(&mut self.all, false, "Any");
            ui.selectable_value(&mut self.all, true, "All");
            ui.separator();
            ui.menu_button(format!("Browse {} tags", tags.len()), |ui| {
                ui.set_width(320.);
                ui.add(
                    egui::TextEdit::singleline(search)
                        .hint_text("Search tags, BL, GL, isekai…")
                        .desired_width(f32::INFINITY),
                );
                ui.small("Add several tags or exclude the ones you dislike.");
                let needle = search.trim().to_lowercase();
                let rows: Vec<_> = tags
                    .iter()
                    .filter(|(t, _)| {
                        t.to_lowercase().contains(&needle)
                            || tag_label(t).to_lowercase().contains(&needle)
                    })
                    .collect();
                if rows.is_empty() {
                    ui.label("No matching tags in these recommendations.");
                }
                ScrollArea::vertical()
                    .max_height(278.)
                    .id_salt(("tags", &needle))
                    .show_rows(ui, 25., rows.len(), |ui, range| {
                        for index in range {
                            let (&tag, count) = rows[index];
                            ui.push_id(tag, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .selectable_label(self.include.contains(tag), "+")
                                        .on_hover_text("Include")
                                        .clicked()
                                    {
                                        self.toggle(tag, false);
                                    }
                                    if ui
                                        .selectable_label(self.exclude.contains(tag), "−")
                                        .on_hover_text("Exclude")
                                        .clicked()
                                    {
                                        self.toggle(tag, true);
                                    }
                                    if ui
                                        .add(
                                            egui::Label::new(format!("{tag}  ·  {count}"))
                                                .truncate()
                                                .sense(Sense::click()),
                                        )
                                        .on_hover_text(tag)
                                        .clicked()
                                    {
                                        self.toggle(tag, false);
                                    }
                                })
                            });
                        }
                    });
            });
            ui.separator();
            ui.label(
                RichText::new("Click to include  ·  Right-click to exclude")
                    .size(12.)
                    .color(p.text_muted),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Pick {
        let anime = catalog_anime(&serde_json::json!({
            "id":123, "title":{"romaji":"Example"}, "format":"TV", "status":"FINISHED",
            "genres":["Romance","Comedy","Slice of Life"]
        }))
        .unwrap();
        Pick {
            anime,
            themes: vec!["School".into()],
            from: 1,
            score: 0.,
            strongest: 0.,
            count: 1,
        }
    }

    #[test]
    fn genres_can_be_combined_or_excluded_alongside_a_theme() {
        let mut f = Filters::default();
        let mut pick = sample();
        f.toggle("Romance", false);
        f.toggle("Drama", false);
        assert!(f.matches(&pick));
        f.all = true;
        assert!(!f.matches(&pick));
        f.toggle("Drama", true);
        assert!(f.matches(&pick));
        f.toggle("Comedy", true);
        assert!(!f.matches(&pick));
        f.toggle("Comedy", false);
        f.toggle("School", false);
        f.finished = true;
        assert!(f.matches(&pick));
        pick.anime.airing_status = AiringStatus::Airing;
        assert!(!f.matches(&pick));
        f.finished = false;
        f.toggle("Isekai", false);
        assert!(!f.matches(&pick));
    }

    #[test]
    fn presets_are_editable_genre_choices() {
        let mut pick = sample();
        let cozy = Filters::mood(MOODS.iter().find(|m|m.name=="Cozy").unwrap());
        assert!(cozy.matches(&pick));
        pick.anime.genres.push("Horror".into());
        assert!(!cozy.matches(&pick));
        let mut romcom = Filters::mood(MOODS.iter().find(|m|m.name=="Rom-com").unwrap());
        assert!(romcom.matches(&pick));
        pick.anime.genres.remove(0);
        assert!(!romcom.matches(&pick));
        romcom.toggle("Romance", false);
        assert!(romcom.matches(&pick));
    }

    #[test]
    fn theme_picker_drops_spoilers_adult_and_missing_flags() {
        let good = serde_json::json!({"name":"School","rank":60,"isAdult":false,"isMediaSpoiler":false,"isGeneralSpoiler":false});
        let mut tags = vec![
            good.clone(),
            serde_json::json!({"name":"Unknown","rank":90}),
        ];
        for key in ["isAdult", "isMediaSpoiler", "isGeneralSpoiler"] {
            let mut bad = good.clone();
            bad[key] = true.into();
            tags.push(bad);
        }
        assert_eq!(themes(&serde_json::json!({"tags":tags})), ["School"]);
    }

    #[test]
    fn previous_cache_is_readable_while_themes_refresh() {
        let mut link =
            serde_json::json!({"from":1,"votes":12,"anime":sample().anime,"prequels":[]});
        let pool: Pool = serde_json::from_value(
            serde_json::json!({"seeds":[1],"fetched":0,"links":[link.take()]}),
        )
        .unwrap();
        assert!(!pool.has_themes);
        assert!(pool.links[0].themes.is_empty());
    }

    #[test]
    fn headless_filter_buttons_support_right_click_and_hidden_titles() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::from_preset(ThemePreset::ObsidianIndigo);
        let mut filters = Filters::default();
        let mut hidden_pick = sample();
        hidden_pick.anime.anilist_id = 456;
        hidden_pick.anime.genres = vec!["Hidden".into()];
        let picks = vec![sample(), hidden_pick];
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(660., 500.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        filters.show(
                            ui,
                            &palette,
                            &picks,
                            &HashSet::from([456]),
                            &mut String::new(),
                        );
                    });
                },
            )
        };
        let output = frame(vec![]);
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape {
                    Some((t.galley.text(), t.visual_bounding_rect().center()))
                } else {
                    None
                }
            })
            .collect();
        assert!(!labels.iter().any(|(text, _)| text.contains("Hidden")));
        let pos = labels
            .iter()
            .find(|(text, _)| text.starts_with("Comedy"))
            .unwrap()
            .1;
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        assert!(filters.exclude.contains("Comedy"));
    }
}

type Cast = BTreeMap<u64, bool>;
#[derive(Default)]
pub(super) struct Advanced {
    presets: BTreeMap<String, Filters>,
    loaded: bool,
    name: String,
    message: String,
    cast: Cast,
    pending: Option<Receiver<Result<Cast, String>>>,
    error: Option<String>,
}

// Check cast credits only on demand. Never send user identifiers or credentials.
fn english_cast(ids: Vec<u64>) -> Result<Cast, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let query="query($ids:[Int]) { Page(perPage:25) { media(type:ANIME,id_in:$ids) { id characters(role:MAIN,perPage:8) { edges { voiceActors(language:ENGLISH) { id } } } } } }";
    let mut result = Cast::new();
    for chunk in ids.chunks(25) {
        let json: serde_json::Value = client
            .post("https://graphql.anilist.co")
            .json(&serde_json::json!({"query":query,"variables":{"ids":chunk}}))
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| "AniList cast lookup failed")?;
        let rows = json["data"]["Page"]["media"]
            .as_array()
            .ok_or("No cast data returned")?;
        for &id in chunk {
            result.insert(id, false);
        }
        for m in rows {
            if let Some(id) = m["id"].as_u64() {
                let dub = m["characters"]["edges"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|e| e["voiceActors"].as_array().is_some_and(|v| !v.is_empty()));
                result.insert(id, dub);
            }
        }
    }
    Ok(result)
}

impl Advanced {
    pub(super) fn update(&mut self, picks: &[Pick], dub: bool, ctx: &egui::Context) {
        if !self.loaded {
            self.loaded = true;
            self.presets = fs::read(data_dir_path().join("filter-presets.json"))
                .ok()
                .and_then(|v| serde_json::from_slice(&v).ok())
                .unwrap_or_default();
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(map)) => self.cast.extend(map),
                Ok(Err(err)) => self.error = Some(err),
                Err(mpsc::TryRecvError::Empty) => return,
                _ => self.error = Some("Cast lookup interrupted".into()),
            }
            self.pending = None;
        }
        if !dub || self.error.is_some() {
            return;
        }
        let ids: Vec<_> = picks
            .iter()
            .map(|x| x.anime.anilist_id)
            .filter(|id| !self.cast.contains_key(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(english_cast(ids));
            ctx.request_repaint();
        });
    }
    pub(super) fn loading(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn dub_matches(&self, pick: &Pick, dub: bool) -> bool {
        !dub || self.cast.get(&pick.anime.anilist_id) == Some(&true)
    }
    fn save(&mut self) {
        self.message = match profile::write("filter-presets.json", &self.presets) {
            Ok(()) => "Saved on this PC".into(),
            Err(e) => e,
        };
    }
    pub(super) fn controls(&mut self, ui: &mut egui::Ui, f: &mut Filters, p: &ThemePalette) {
        ui.checkbox(&mut f.dub,"English dub").on_hover_text("AniList credits an English voice actor for a main character. Streaming availability varies.");
        if f.dub && self.loading() {
            ui.spinner();
        }
        if f.dub && self.error.is_some() && ui.button("Retry cast lookup").clicked() {
            self.error = None;
        }
        let n = [
            f.min_ep > 0,
            f.max_ep > 0,
            f.from > 0,
            f.through > 0,
            f.score > 0,
            f.format.is_some(),
        ]
        .into_iter()
        .filter(|v| *v)
        .count();
        ui.menu_button(
            if n == 0 {
                "More filters".into()
            } else {
                format!("More filters ({n})")
            },
            |ui| {
                ui.set_width(296.);
                ui.strong("Release & length");
                ui.small("Zero leaves a limit open. Drag or type a number.");
                egui::Grid::new("limits").show(ui, |ui| {
                    ui.label("Episodes");
                    ui.add(
                        egui::DragValue::new(&mut f.min_ep)
                            .range(0..=9999)
                            .prefix("Min "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut f.max_ep)
                            .range(0..=9999)
                            .prefix("Max "),
                    );
                    ui.end_row();
                    ui.label("Year");
                    ui.add(
                        egui::DragValue::new(&mut f.from)
                            .range(0..=2100)
                            .prefix("From "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut f.through)
                            .range(0..=2100)
                            .prefix("To "),
                    );
                    ui.end_row();
                });
                if f.max_ep > 0 && f.min_ep > f.max_ep || f.through > 0 && f.from > f.through {
                    ui.colored_label(p.warning, "Minimum exceeds maximum.");
                }
                ui.horizontal(|ui| {
                    for (name, l, h) in [
                        ("Short", 1, 13),
                        ("14–26", 14, 26),
                        ("Long", 27, 0),
                        ("Any length", 0, 0),
                    ] {
                        if ui
                            .selectable_label((f.min_ep, f.max_ep) == (l, h), name)
                            .clicked()
                        {
                            f.min_ep = l;
                            f.max_ep = h;
                        }
                    }
                });
                ui.add(egui::Slider::new(&mut f.score, 0..=100).text("Min AniList score"));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut f.format, None, "Any format");
                    for v in [
                        AnimeFormat::Tv,
                        AnimeFormat::Movie,
                        AnimeFormat::Ova,
                        AnimeFormat::Ona,
                        AnimeFormat::Special,
                        AnimeFormat::Music,
                    ] {
                        ui.selectable_value(&mut f.format, Some(v), v.label());
                    }
                });
                if ui.button("Reset limits").clicked() {
                    f.min_ep = 0;
                    f.max_ep = 0;
                    f.from = 0;
                    f.through = 0;
                    f.score = 0;
                    f.format = None;
                }
            },
        );
        ui.menu_button("Presets", |ui| {
            ui.set_width(280.);
            ui.strong("My filters");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .char_limit(48)
                        .hint_text("Preset name")
                        .desired_width(180.),
                );
                let name = self.name.trim().to_owned();
                if ui
                    .add_enabled(
                        !name.is_empty(),
                        egui::Button::new(if self.presets.contains_key(&name) {
                            "Replace"
                        } else {
                            "Save"
                        }),
                    )
                    .clicked()
                {
                    self.presets.insert(name, f.clone());
                    self.name.clear();
                    self.save();
                }
            });
            if !self.message.is_empty() {
                ui.small(&self.message);
            }
            let mut remove = None;
            ScrollArea::vertical().max_height(210.).show(ui, |ui| {
                for (name, preset) in &self.presets {
                    ui.horizontal(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Remove preset")
                            .clicked()
                        {
                            remove = Some(name.clone());
                        }
                        if ui.selectable_label(f == preset, name).clicked() {
                            *f = preset.clone();
                            ui.close_menu();
                        }
                    });
                }
            });
            if let Some(key) = remove {
                self.presets.remove(&key);
                self.save();
            }
        });
    }
}

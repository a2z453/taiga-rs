use super::*;

#[derive(Default)]
pub(super) struct Discover {
    cache: Vec<String>,
    key: (String, usize, u64),
    query: String,
    like: Option<u64>,
    spin: Option<(Instant, usize)>,
    winner: Option<u64>,
}
impl Discover {
    pub(super) fn controls(
        &mut self,
        ui: &mut egui::Ui,
        list: &Library,
        lang: TitleLanguage,
        picks: &[Pick],
    ) -> bool {
        let mut roll = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(290.)
                    .hint_text("Try “short romance without tragedy”"),
            );
            if !self.query.is_empty() && ui.small_button("Clear").clicked() {
                self.query.clear();
            }
            egui::ComboBox::from_id_salt("more_like")
                .selected_text(
                    self.like
                        .and_then(|id| list.get(&id))
                        .map_or("More like…".into(), |a| {
                            truncate_str(a.display_title(lang), 28)
                        }),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.like, None, "Use all favorites");
                    let mut entries: Vec<_> = list.iter().collect();
                    entries.sort_by_key(|(_, a)| a.display_title(lang));
                    for (&id, a) in entries {
                        ui.selectable_value(&mut self.like, Some(id), a.display_title(lang));
                    }
                });
            roll = ui
                .button("Roulette")
                .on_hover_text("Spin among current matches")
                .clicked();
        });
        if !self.query.is_empty() {
            self.parse(picks);
            let terms = &self.cache;
            ui.small(if terms.is_empty() {
                "No recognized filters. Try a genre, tag, dub, short or finished.".to_owned()
            } else {
                format!(
                    "{}   ·   Based on listed tags, endings aren’t verified",
                    terms.join("  ·  ")
                )
            });
        }
        roll
    }
    fn parse(&mut self, picks: &[Pick]) {
        let key = (
            self.query.clone(),
            picks.len(),
            picks.first().map_or(0, |x| x.anime.anilist_id),
        );
        if self.key != key {
            self.cache = terms(&self.query, picks);
            self.key = key;
        }
    }
    pub(super) fn apply(&mut self, filters: &mut Filters, picks: &[Pick]) {
        if self.query.is_empty() {
            return;
        }
        self.parse(picks);
        for term in self.cache.clone() {
            match term.as_str() {
                "Short" => {
                    filters.max_ep = if filters.max_ep == 0 {
                        13
                    } else {
                        filters.max_ep.min(13)
                    }
                }
                "Dub" => filters.dub = true,
                "Finished" => filters.finished = true,
                _ => {
                    if let Some(ex) = term.strip_prefix("No ") {
                        filters.exclude.insert(ex.into());
                    } else {
                        filters.include.insert(term);
                    }
                }
            }
        }
        filters.all = true;
    }
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        matches: &mut Vec<&Pick>,
        list: &Library,
        lang: TitleLanguage,
        roll: bool,
        p: &ThemePalette,
    ) {
        if let Some(seed) = self.like.and_then(|id| list.get(&id)) {
            matches.sort_by_cached_key(|x| {
                let a = &x.anime;
                let overlap = a.genres.iter().filter(|g| seed.genres.contains(g)).count();
                let union = a.genres.len() + seed.genres.len() - overlap;
                std::cmp::Reverse(
                    100 * overlap / union.max(1)
                        + 25 * usize::from(a.studios.iter().any(|s| seed.studios.contains(s)))
                        + 40 * usize::from(Some(x.from) == seed.anilist_id)
                        + 10 * usize::from(a.format == seed.format),
                )
            });
        }
        if matches.is_empty() {
            self.spin = None;
            self.winner = None;
            return;
        }
        if roll {
            self.spin = Some((
                Instant::now(),
                Utc::now().timestamp_nanos_opt().unwrap_or(0) as usize % matches.len(),
            ));
        }
        if let Some((start, idx)) = self.spin {
            let t = (start.elapsed().as_secs_f32() / 1.6).min(1.);
            let angle = (1. - t).powi(3) * std::f32::consts::TAU * 4.;
            let n = matches.len().min(10);
            let offset = (angle * n as f32 / std::f32::consts::TAU).round() as usize % n;
            let a = &matches[(idx + offset) % matches.len()].anime;
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(90.), Sense::hover());
                for i in 0..n {
                    let point = r.center()
                        + Vec2::angled(i as f32 * std::f32::consts::TAU / n as f32 - angle) * 32.;
                    ui.painter().circle_filled(
                        point,
                        7.,
                        if i == offset {
                            p.accent
                        } else {
                            p.border_strong
                        },
                    );
                }
                ui.strong(a.title_english.as_deref().unwrap_or(&a.title_romaji));
            });
            ui.ctx().request_repaint();
            if t >= 1. {
                self.winner = Some(a.anilist_id);
                self.spin = None;
            }
        } else if let Some(id) = self.winner {
            if let Some(i) = matches.iter().position(|x| x.anime.anilist_id == id) {
                let pick = matches.remove(i);
                matches.insert(0, pick);
                let a = &pick.anime;
                let title = match lang {
                    TitleLanguage::English => a.title_english.as_ref(),
                    TitleLanguage::Native => a.title_native.as_ref(),
                    _ => None,
                }
                .unwrap_or(&a.title_romaji);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(p.accent, format!("Roulette   /   {title}"));
                    if ui.small_button("Dismiss").clicked() {
                        self.winner = None;
                    }
                });
            } else {
                self.winner = None;
            }
        }
    }
}

fn terms(query: &str, picks: &[Pick]) -> Vec<String> {
    let mut dict = std::collections::BTreeMap::new();
    for x in picks {
        for tag in x.themes.iter().chain(&x.anime.genres) {
            dict.insert(tag.to_lowercase(), tag.clone());
        }
    }
    for (alias, tag) in [
        ("gl", "Girls' Love"),
        ("yuri", "Girls' Love"),
        ("bl", "Boys' Love"),
        ("yaoi", "Boys' Love"),
        ("cute", "Cute Girls Doing Cute Things"),
        ("depressing", "Tragedy"),
        ("sad", "Tragedy"),
        ("tragic", "Tragedy"),
        ("dubbed", "Dub"),
        ("dub", "Dub"),
        ("finished", "Finished"),
        ("short", "Short"),
        ("female lead", "Female Protagonist"),
        ("male lead", "Male Protagonist"),
        ("romantic", "Romance"),
        ("scary", "Horror"),
        ("funny", "Comedy"),
        ("romance", "Romance"),
        ("tragedy", "Tragedy"),
    ] {
        dict.insert(alias.into(), tag.into());
    }
    let q = query
        .to_lowercase()
        .replace([',', '.', '!', '?'], " ")
        .replace("rom-com", "romance comedy");
    let words: Vec<_> = q.split_whitespace().collect();
    let mut i = 0;
    let mut neg = false;
    let mut out = Vec::new();
    while i < words.len() {
        match words[i] {
            "no" | "without" | "avoid" | "not" | "excluding" => {
                neg = true;
                i += 1;
                continue;
            }
            "with" | "but" | "include" => {
                neg = false;
                i += 1;
                continue;
            }
            _ => {}
        }
        let mut end = (i + 6).min(words.len());
        while end > i {
            if let Some(tag) = dict.get(&words[i..end].join(" ")) {
                let v = if neg {
                    format!("No {tag}")
                } else {
                    tag.clone()
                };
                if !out.contains(&v) {
                    out.push(v);
                }
                break;
            }
            end -= 1;
        }
        i = end.max(i + 1);
    }
    out
}
#[test]
fn understands_moods() {
    assert_eq!(
        terms("short GL romance without tragedy", &[]),
        ["Short", "Girls' Love", "Romance", "No Tragedy"]
    );
}

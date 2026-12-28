use super::*;
mod filters;
mod discover;
use filters::Filters;

const QUERY: &str = r#"
query ($ids: [Int], $page: Int!) {
  Page(perPage: 20) {
    media(type: ANIME, id_in: $ids) {
      id
      recommendations(sort: RATING_DESC, page: $page, perPage: 10) {
        nodes {
          rating
          mediaRecommendation {
            id type isAdult title { romaji english native }
            format status episodes duration season seasonYear averageScore genres
            tags { name rank isMediaSpoiler isGeneralSpoiler isAdult }
            studios(isMain: true) { nodes { name } }
            description(asHtml: false) coverImage { large }
            relations { edges { relationType node { id type } } }
          }
        }
      }
    }
  }
}"#;

#[derive(Serialize, Deserialize)]
struct Link {
    from: u64,
    votes: u32,
    anime: CatalogAnime,
    prequels: Vec<u64>,
    #[serde(default)]
    themes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Pool {
    #[serde(default)]
    cursor: usize,
    seeds: Vec<u64>,
    fetched: i64,
    #[serde(default, rename = "all_safe_tags")]
    has_themes: bool,
    links: Vec<Link>,
}

fn fetch(seeds: Vec<u64>, page: usize) -> Result<Pool, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .post("https://graphql.anilist.co")
        .json(&serde_json::json!({"query": QUERY, "variables": {"ids": &seeds, "page":page}}))
        .send()
        .map_err(|e| e.to_string())?;
    if response.status().as_u16() == 429 {
        return Err("AniList rate limit reached. Try again in a minute.".into());
    }
    let data: serde_json::Value = response
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;
    let media = data["data"]["Page"]["media"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("AniList returned no titles. Try refreshing.")?;
    let mut links = Vec::new();
    for source in media {
        let Some(from) = source["id"].as_u64() else {
            continue;
        };
        for node in source["recommendations"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let m = &node["mediaRecommendation"];
            let votes = node["rating"].as_u64().unwrap_or(0);
            if votes == 0
                || m["type"] != "ANIME"
                || m["isAdult"] != false
                || !matches!(m["status"].as_str(), Some("FINISHED" | "RELEASING"))
            {
                continue;
            }
            let Some(anime) = catalog_anime(m) else {
                continue;
            };
            let prequels = m["relations"]["edges"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["relationType"] == "PREQUEL" && e["node"]["type"] == "ANIME")
                .filter_map(|e| e["node"]["id"].as_u64())
                .collect();
            links.push(Link {
                from,
                votes: votes as u32,
                anime,
                prequels,
                themes: filters::themes(m),
            });
        }
    }
    Ok(Pool {
        cursor: 0,
        seeds,
        fetched: Utc::now().timestamp(),
        has_themes: true,
        links,
    })
}

type Library<'a> = BTreeMap<u64, &'a AnimeEntry>;

fn library(list: &[AnimeEntry]) -> Library<'_> {
    list.iter()
        .rev()
        .filter_map(|a| Some((a.anilist_id?, a)))
        .collect()
}

// A missing rating is weak evidence, never a zero-star review.
fn preference(a: &AnimeEntry) -> f32 {
    match a.list_status {
        ListStatus::Dropped => -1.0,
        ListStatus::PlanToWatch => 0.0,
        _ if a.user_score > 0 => ((a.user_score as f32 - 65.0) / 30.0).clamp(-1.0, 1.0),
        ListStatus::Completed => 0.32,
        ListStatus::Watching if a.watched_episodes > 0 => 0.18,
        _ => 0.0,
    }
}

fn liked_titles(list: &Library) -> Vec<u64> {
    let mut liked: Vec<_> = list.iter().filter(|(_, a)| preference(a) > 0.0).collect();
    liked.sort_by(|(_, a), (_, b)| {
        preference(b)
            .total_cmp(&preference(a))
            .then_with(|| b.rewatch_count.cmp(&a.rewatch_count))
            .then_with(|| b.last_updated.cmp(&a.last_updated))
    });
    liked.into_iter().map(|(&id, _)| id).collect()
}

// The first 20 IDs still identify the existing cache. Manual refresh walks
// other favorites before requesting deeper recommendation pages.
fn batch(liked: &[u64], cursor: usize) -> (Vec<u64>, usize) {
    if liked.is_empty() {
        return (Vec::new(), 1);
    }
    let groups = liked.len().div_ceil(20);
    let start = cursor % groups * 20;
    let mut ids: Vec<_> = liked
        .iter()
        .cycle()
        .skip(start)
        .take(20.min(liked.len()))
        .copied()
        .collect();
    ids.sort_unstable();
    (ids, 1 + cursor / groups % 3)
}

#[cfg(test)]
fn seeds(list: &Library) -> Vec<u64> {
    let mut ids = liked_titles(list);
    ids.truncate(20);
    ids.sort_unstable();
    ids
}

// Fit a small regularized linear model by coordinate descent. The genre, studio
// and format coefficients predict preference relative to this user's baseline.
#[derive(Default)]
struct Model {
    weights: HashMap<String, f32>,
}

fn features(genres: &[String], studios: &[String], format: AnimeFormat) -> Vec<String> {
    genres
        .iter()
        .map(|g| format!("genre/{g}"))
        .chain(studios.iter().map(|s| format!("studio/{s}")))
        .chain([format!("format/{}", format.label())])
        .collect()
}

impl Model {
    fn fit(list: &Library) -> Self {
        let mut columns: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut residual = Vec::new();
        let mut confidence = Vec::new();
        for a in list.values() {
            let y = preference(a);
            if y == 0.0 {
                continue;
            }
            for key in features(&a.genres, &a.studios, a.format) {
                columns.entry(key).or_default().push(residual.len());
            }
            residual.push(y);
            confidence.push(
                if a.user_score > 0 || a.list_status == ListStatus::Dropped {
                    1.0
                } else {
                    0.3
                },
            );
        }
        let mean = residual
            .iter()
            .zip(&confidence)
            .map(|(y, w)| y * w)
            .sum::<f32>()
            / confidence.iter().sum::<f32>().max(1.0);
        for value in &mut residual {
            *value -= mean;
        }
        let mut model = Self::default();
        for _ in 0..10 {
            for (key, rows) in &columns {
                let old = model.weights.get(key).copied().unwrap_or_default();
                let mut numerator = 0.0;
                let mut denominator = 4.0;
                for &i in rows {
                    numerator += confidence[i] * (residual[i] + old);
                    denominator += confidence[i];
                }
                let new = numerator / denominator;
                for &i in rows {
                    residual[i] += old - new;
                }
                model.weights.insert(key.clone(), new);
            }
        }
        model
    }

    fn predict(&self, a: &CatalogAnime) -> f32 {
        features(&a.genres, &a.studios, a.format)
            .iter()
            .filter_map(|key| self.weights.get(key))
            .sum::<f32>()
            .clamp(-1.0, 1.0)
    }
}

struct Pick {
    themes: Vec<String>,
    anime: CatalogAnime,
    score: f32,
    strongest: f32,
    from: u64,
    count: usize,
}

fn rank(list: &Library, pool: &Pool) -> Vec<Pick> {
    let model = Model::fit(list);
    let mut picks = BTreeMap::new();
    let mut seen = HashSet::new();
    for link in &pool.links {
        let a = &link.anime;
        let Some(seed) = list.get(&link.from) else {
            continue;
        };
        if list.contains_key(&a.anilist_id)
            || preference(seed) <= 0.0
            || link.prequels.iter().any(|id| {
                !list
                    .get(id)
                    .is_some_and(|p| p.list_status == ListStatus::Completed)
            })
            || !seen.insert((link.from, a.anilist_id))
        {
            continue;
        }
        let pick = picks.entry(a.anilist_id).or_insert_with(|| Pick {
            anime: a.clone(),
            themes: link.themes.clone(),
            score: model.predict(a) * 1.8 + (a.mean_score - 7.0) * 0.22,
            strongest: 0.0,
            from: link.from,
            count: 0,
        });
        // Use log-scaled votes and count secondary matches at reduced weight.
        let strength = (0.25 + preference(seed)) * (1.0 + 0.32 * (link.votes as f32).ln_1p());
        if strength > pick.strongest {
            pick.strongest = strength;
            pick.from = link.from;
        }
        pick.count += 1;
        pick.score += strength * 0.55;
    }
    let mut out: Vec<_> = picks.into_values().collect();
    for p in &mut out {
        p.score += p.strongest * 0.45;
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

impl Pool {
    fn extend(&mut self, newer: Pool) {
        // Keep distinct votes from different sources and bound the cache to
        // three full requests. An empty page must not wipe useful matches.
        let mut pairs = HashSet::new();
        self.links = newer
            .links
            .into_iter()
            .chain(std::mem::take(&mut self.links))
            .filter(|l| pairs.insert((l.from, l.anime.anilist_id)))
            .take(600)
            .collect();
        self.cursor = self.cursor.wrapping_add(1);
        self.fetched = newer.fetched;
    }
}

#[derive(Default)]
struct Exposure {
    clock: u64,
    visited: HashMap<u64, u64>,
    // Only change the ordering when Refresh is pressed, never while scrolling.
    previous: HashMap<u64, u64>,
    visible: Vec<u64>,
}
impl Exposure {
    fn observe(&mut self, visible: Vec<u64>) {
        if self.visible == visible {
            return;
        }
        for &id in &visible {
            if !self.visible.contains(&id) {
                self.clock += 1;
                self.visited.insert(id, self.clock);
            }
        }
        self.visible = visible;
    }
    fn advance(&mut self, matches: &[&Pick]) {
        if matches.is_empty() {
            return;
        }
        // Even when every result fits on screen, rotate the leading cards.
        let head = matches.len().div_ceil(2).min(8);
        for pick in matches.iter().take(head) {
            self.clock += 1;
            self.visited.insert(pick.anime.anilist_id, self.clock);
        }
        self.previous.clone_from(&self.visited);
        self.visible.clear();
    }
}

#[derive(Default)]
pub(super) struct Recommendations {
    discovery:discover::Discover,
    pool: Option<Pool>,
    exposure: Exposure,
    extending: bool,
    refreshing: bool,
    next_picks: Option<Vec<Pick>>,
    picks: Vec<Pick>,
    pending: Option<Receiver<Result<Pool, String>>>,
    requested: Vec<u64>,
    error: Option<String>,
    dirty: bool,
    filters: Filters,
    advanced: filters::Advanced,
    theme_search: String,
    hidden: HashSet<u64>,
}

impl Recommendations {
    pub(super) fn invalidate(&mut self) {
        self.dirty = true;
    }

    fn busy(&self) -> bool {
        self.pending.is_some() || self.refreshing || (self.filters.dub && self.advanced.loading())
    }

    // Keep the current cards, counts and scroll position together until the
    // network response and any required English cast lookup are both ready.
    fn update(&mut self, list: &Library, ctx: &egui::Context, refresh: bool) -> bool {
        let liked = liked_titles(list);
        let (ids, _) = batch(&liked, 0);
        if self.requested != ids {
            self.pending = None;
            self.next_picks = None;
            self.refreshing = false;
            self.error = None;
            self.requested = ids.clone();
            self.dirty = true;
            self.exposure = Exposure::default();
            self.pool = fs::read(data_dir_path().join("recommendations-v1.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Pool>(&bytes).ok())
                .filter(|cache| cache.seeds == ids);
        }
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("Recommendation worker stopped. Try refreshing.".into())),
            };
            if let Some(result) = result {
                self.pending = None;
                match result {
                    Ok(pool) => {
                        match &mut self.pool {
                            Some(existing) if self.extending => existing.extend(pool),
                            _ => self.pool = Some(pool),
                        }
                        if let Some(pool) = &self.pool {
                            let _ = profile::write("recommendations-v1.json", pool);
                        }
                        self.dirty = true;
                    }
                    Err(err) => self.error = Some(err),
                }
            }
        }
        if self.dirty {
            let ranked = self
                .pool
                .as_ref()
                .map(|pool| rank(list, pool))
                .unwrap_or_default();
            if self.refreshing && self.pending.is_none() {
                self.next_picks = Some(ranked);
            } else {
                self.picks = ranked;
            }
            self.dirty = false;
        }
        let mut active=Filters::default();
        self.discovery.apply(&mut active,&self.picks);
        active.dub|=self.filters.dub;
        self.advanced.update(
            self.next_picks.as_deref().unwrap_or(&self.picks),
            active.dub,
            ctx,
        );
        if self.refreshing && self.pending.is_none() {
            if active.dub && self.advanced.loading() {
                return false;
            }
            // Advance using the old order so freshly fetched titles don't
            // accidentally count as already seen. Also works offline.
            let mut current: Vec<_> = self
                .picks
                .iter()
                .filter(|pick| {
                    !self.hidden.contains(&pick.anime.anilist_id)
                        && self.filters.matches(pick) && active.matches(pick)
                        && self.advanced.dub_matches(pick, active.dub)
                })
                .collect();
            current.sort_by_key(|pick| {
                self.exposure
                    .previous
                    .get(&pick.anime.anilist_id)
                    .copied()
                    .unwrap_or(0)
            });
            self.exposure.advance(&current);
            if let Some(next) = self.next_picks.take() {
                self.picks = next;
            }
            self.refreshing = false;
            return true;
        }
        let stale = self.pool.as_ref().map_or(true, |p| {
            !p.has_themes || Utc::now().timestamp() - p.fetched >= 86400
        });
        if self.pending.is_none() && !ids.is_empty() && (refresh || stale && self.error.is_none()) {
            self.refreshing = refresh;
            self.extending = refresh && self.pool.as_ref().is_some_and(|p| p.has_themes);
            let cursor = if self.extending {
                self.pool.as_ref().map_or(0, |p| p.cursor.wrapping_add(1))
            } else {
                0
            };
            let (sources, page) = batch(&liked, cursor);
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            self.error = None;
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = tx.send(fetch(sources, page));
                ctx.request_repaint();
            });
        }
        false
    }
}

impl TaigaApp {
    pub(super) fn render_recommendations(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<UiAction>,
    ) {
        let p = self.palette;
        if self.state.settings.active_service != SyncService::AniList
            || self.state.settings.anilist_username.trim().is_empty()
            || self.state.demo_library
        {
            design::heading(ui,&p,"For you");
            design::feature(ui,&p,&self.state.anime_list,NavPage::ForYou,"Recommendations from your list","Connect AniList in Settings and synchronize your list to see personalized picks.");
            if ui.button("Open Settings").clicked() {
                self.page = NavPage::Settings;
                self.settings_tab = SettingsTab::Services;
            }
            return;
        }
        let mut refresh = false;
        let mut collapsed = self.state.settings.for_you_filters_collapsed;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("For you").font(home::bold(ui,29.))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                refresh = ui
                    .add_enabled(!self.recs.busy(), egui::Button::new("Refresh"))
                    .on_hover_text("Bring unseen shows to the top and look for more on AniList.")
                    .clicked();
                let toggle = if collapsed {
                    "Show filters"
                } else {
                    "Hide filters"
                };
                if ui
                    .button(toggle)
                    .on_hover_text("Keep current filters applied while browsing")
                    .clicked()
                {
                    collapsed = !collapsed;
                }
                if self.recs.pending.is_some() || self.recs.refreshing {
                    ui.spinner();
                }
            });
        });
        if self.state.settings.for_you_filters_collapsed != collapsed {
            self.state.settings.for_you_filters_collapsed = collapsed;
            self.persist();
        }
        let mut changed = false;
        let list = library(&self.state.anime_list);
        let rec = &mut self.recs;
        let refreshed = rec.update(&list, ui.ctx(), refresh);
        if rec.requested.is_empty() {
            ui.label("Rate a favorite or track a few episodes on AniList to get started.");
            return;
        }
        let previous = rec.filters.clone();
        if !collapsed {
            ui.label(RichText::new(format!("Trained locally on your AniList library   •   {} titles   •   {} rated",
            list.len(),list.values().filter(|a|a.user_score>0).count())).color(p.text_secondary))
            .on_hover_text("A local model learns from ratings, formats, genres, studios and watch history. Refresh explores different favorites and deeper AniList results. Shows you’ve already seen here move down. Sync updates your list.");
            ui.add_space(10.0);
            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(12)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rec.filters
                        .show(ui, &p, &rec.picks, &rec.hidden, &mut rec.theme_search);
                });
        }
        let roll=rec.discovery.controls(ui,&list,self.state.settings.title_language,&rec.picks);
        let mut active=Filters::default();
        rec.discovery.apply(&mut active,&rec.picks);
        active.dub|=rec.filters.dub;
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let count = rec
                .picks
                .iter()
                .filter(|x| {
                    !rec.hidden.contains(&x.anime.anilist_id)
                        && rec.filters.matches(x) && active.matches(x)
                        && rec.advanced.dub_matches(x, active.dub)
                })
                .count();
            ui.label(
                RichText::new(format!("{count} picks"))
                    .strong()
                    .color(p.accent),
            );
            if !collapsed {
                ui.checkbox(&mut rec.filters.finished, "Finished airing");
                rec.advanced.controls(ui, &mut rec.filters, &p);
            } else {
                if rec.filters != Filters::default() {
                    ui.label(RichText::new("Filters active").color(p.text_secondary));
                    if ui.small_button("Clear filters").clicked() {
                        rec.filters = Filters::default();
                        rec.theme_search.clear();
                    }
                }
                if active.dub && rec.advanced.loading() {
                    ui.spinner();
                }
            }
            ui.separator();
            changed = self.state.settings.player.selector(ui);
            if !rec.hidden.is_empty()
                && ui
                    .button(format!("Restore hidden ({})", rec.hidden.len()))
                    .clicked()
            {
                rec.hidden.clear();
            }
        });
        ui.add_space(10.0);
        if let Some(err) = &rec.error {
            ui.colored_label(p.warning, err);
        }
        if rec.pool.is_none() && rec.pending.is_some() {
            ui.label("Finding shows related to your favorites…");
        }
        let mut matches: Vec<_> = rec
            .picks
            .iter()
            .filter(|x| {
                !rec.hidden.contains(&x.anime.anilist_id)
                    && rec.filters.matches(x) && active.matches(x)
                    && rec.advanced.dub_matches(x, active.dub)
            })
            .collect();
        let exposure = &mut rec.exposure;
        // Stable sorting preserves personalized scores among unseen titles.
        matches.sort_by_key(|x| {
            exposure
                .previous
                .get(&x.anime.anilist_id)
                .copied()
                .unwrap_or(0)
        });
        rec.discovery.show(ui,&mut matches,&list,self.state.settings.title_language,roll,&p);
        let mut visible = Vec::new();
        if matches.is_empty() && rec.pool.is_some() && !rec.advanced.loading() {
            ui.label("No new matches. Clear filters or try again after rating more shows.");
        }
        let lang = self.state.settings.title_language;
        let player = self.state.settings.player;
        let mut scroll = ScrollArea::vertical().id_salt("recommendations");
        if refreshed || previous != rec.filters || roll {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui, |ui| {
            let cols = if ui.available_width() >= 900.0 { 2 } else { 1 };
            let width = ((ui.available_width() - 12.0) / cols as f32).floor() - 12.0;
            for row in matches.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for pick in row {
                        let a = &pick.anime;
                        let title = match lang {
                            TitleLanguage::English => a.title_english.as_deref(),
                            TitleLanguage::Native => a.title_native.as_deref(),
                            TitleLanguage::Romaji => None,
                        }
                        .unwrap_or(&a.title_romaji);
                        let source = list[&pick.from].display_title(lang);
                        let reason = if pick.count > 1 {
                            format!("Similar to {source}  +{}", pick.count - 1)
                        } else {
                            format!("Similar to {source}")
                        };
                        let card = Frame::new()
                            .fill(p.bg_surface)
                            .stroke(Stroke::new(1.0_f32, p.border_subtle))
                            .corner_radius(12)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_width(width - 26.0);
                                let poster = paint_poster(
                                    ui,
                                    Vec2::new(125.0, 179.0),
                                    &a.cover_url,
                                    title,
                                    &p,
                                );
                                ui.interact(poster, ui.id().with(a.anilist_id), Sense::click())
                                    .on_hover_text(&a.synopsis)
                                    .clicked()
                                    .then(|| {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!(
                                            "https://anilist.co/anime/{}",
                                            a.anilist_id
                                        )))
                                    });
                                ui.vertical(|ui| {
                                    ui.set_width(width - 167.0);
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 6.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title).font(home::bold(ui,17.))
                                                .color(p.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(title);
                                    let total = if a.total_episodes == 0 {
                                        "Airing".into()
                                    } else {
                                        format!("{} ep", a.total_episodes)
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{}   •   {}   •   {}   •   {:.1}/10",
                                            a.format.label(),
                                            a.year,
                                            total,
                                            a.mean_score
                                        ))
                                        .size(12.0)
                                        .color(p.text_secondary),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&reason)
                                                .color(p.accent_secondary)
                                                .size(13.0),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(reason);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(a.genres.join("  /  "))
                                                .color(p.text_secondary)
                                                .size(12.0),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(
                                        a.genres
                                            .iter()
                                            .chain(&pick.themes)
                                            .cloned()
                                            .collect::<Vec<_>>()
                                            .join("  /  "),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(a.synopsis.replace('\n', " "))
                                                .size(12.0)
                                                .color(p.text_muted),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&a.synopsis);
                                    ui.add_space(5.0);
                                    ui.horizontal(|ui| {
                                        watch::Episode::first(a).button(ui, player, &p, actions);
                                        if ui
                                            .button("+ Plan")
                                            .on_hover_text(
                                                "Add to Plan to Watch and queue for sync",
                                            )
                                            .clicked()
                                        {
                                            actions.push(UiAction::AddCatalogAnime(
                                                a.clone(),
                                                ListStatus::PlanToWatch,
                                            ));
                                        }
                                        if ui
                                            .button("Hide")
                                            .on_hover_text("Hide until restored or the app closes")
                                            .clicked()
                                        {
                                            rec.hidden.insert(a.anilist_id);
                                        }
                                    });
                                });
                            });
                        if ui.is_rect_visible(card.response.rect) {
                            visible.push(a.anilist_id);
                        }
                    }
                });
                ui.add_space(12.0);
            }
        });
        exposure.observe(visible);
        if changed {
            self.persist();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn title(id: u64, genre: &str) -> CatalogAnime {
        catalog_anime(&serde_json::json!({"id":id,"genres":[genre],"averageScore":78,"format":"TV","title":{"romaji":"Sample"}})).unwrap()
    }
    fn entry(id: u64, genre: &str, score: u32) -> AnimeEntry {
        let mut a = title(id, genre).into_anime_entry(ListStatus::Completed);
        a.user_score = score;
        a
    }
    fn link(from: u64, id: u64) -> Link {
        Link {
            from,
            votes: 10,
            anime: title(id, "Comedy"),
            prequels: vec![],
            themes: vec![],
        }
    }
    #[test]
    fn old_state_compatibility() {
        let mut state = serde_json::to_value(default_starter_state()).unwrap();
        state.as_object_mut().unwrap().remove("demo_library");
        state["settings"].as_object_mut().unwrap().remove("player");
        let parsed: PersistedState = serde_json::from_value(state).unwrap();
        assert_eq!(parsed.settings.player, watch::Player::Anikoto);
    }
    #[test]
    fn identical_imports_only() {
        let a = entry(1, "Action", 90);
        let mut edited = a.clone();
        edited.notes = "Locally edited".into();
        let mut list = vec![a.clone(), a.clone(), edited.clone()];
        collapse_identical_entries(&mut list);
        assert_eq!(list, vec![a, edited]);
    }

    #[test]
    fn preference_model_learns() {
        let entries = [entry(1, "Action", 95), entry(2, "Drama", 12)];
        let model = Model::fit(&library(&entries));
        assert!(model.predict(&title(3, "Action")) > model.predict(&title(4, "Drama")));
    }
    #[test]
    fn unique_anilist_only_and_no_dropped_seeds() {
        let mut other = entry(55, "Action", 100);
        other.anilist_id = None;
        let mut drop = entry(42, "Comedy", 95);
        drop.list_status = ListStatus::Dropped;
        let entries = [other, drop, entry(2, "Music", 0), entry(2, "Music", 0)];
        assert_eq!(seeds(&library(&entries)), vec![2]);
    }
    #[test]
    fn exclusions_duplicate_votes_and_sequels() {
        let mut planned = entry(4, "Action", 0);
        planned.list_status = ListStatus::PlanToWatch;
        let entries = [entry(1, "Comedy", 94), entry(2, "Drama", 95), planned];
        let list = library(&entries);
        let pool = Pool {
            cursor: 0,
            seeds: vec![1, 2],
            fetched: 0,
            has_themes: true,
            links: vec![
                link(1, 1),
                link(2, 4),
                link(1, 10),
                link(1, 10),
                link(2, 10),
                Link {
                    prequels: vec![4],
                    ..link(2, 11)
                },
                Link {
                    prequels: vec![1],
                    ..link(2, 12)
                },
            ],
        };
        let results = rank(&list, &pool);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].anime.anilist_id, 10);
        assert_eq!(results[0].count, 2);
        assert_eq!(results[1].anime.anilist_id, 12);
    }

    #[test]
    #[ignore = "Read-only live AniList request using locally saved IDs"]
    fn live_profile() {
        let state: PersistedState =
            serde_json::from_slice(&fs::read(state_file_path()).unwrap()).unwrap();
        assert_eq!(state.settings.active_service, SyncService::AniList);
        let list = library(&state.anime_list);
        let t = Instant::now();
        let pool = fetch(seeds(&list), 1).unwrap();
        let network = t.elapsed();
        let bytes = serde_json::to_vec(&pool).unwrap();
        let t = Instant::now();
        let cached: Pool = serde_json::from_slice(&bytes).unwrap();
        let parsed = t.elapsed();
        let picks = rank(&list, &cached);
        let ranking_time = t.elapsed() - parsed;
        let tags: HashSet<_> = picks.iter().flat_map(|pick| pick.themes.iter()).collect();
        println!("{} available themes", tags.len());
        assert!(!tags.is_empty());
        println!(
            "{} titles, {} links, {} picks, fetch {:?}, parse {:?}, fit and rank {:?}",
            list.len(),
            pool.links.len(),
            picks.len(),
            network,
            parsed,
            ranking_time
        );
        assert!(!picks.is_empty());
        assert!(picks
            .iter()
            .all(|p| !list.contains_key(&p.anime.anilist_id)));
    }
}

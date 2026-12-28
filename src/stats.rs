//! Interactive statistics over the current library. All filters are session-local.
use super::*;
use chrono::NaiveDate;
mod journey;
pub(super) use journey::anilist_date;

type Rows<'a> = Vec<&'a AnimeEntry>;

fn episodes(a: &AnimeEntry, repeats: bool) -> u64 {
    let extra = if repeats {
        u64::from(a.rewatch_count) * u64::from(a.total_episodes)
    } else {
        0
    };
    u64::from(a.watched_episodes) + extra
}

fn minutes(a: &AnimeEntry, repeats: bool) -> u64 {
    let duration = match a.episode_duration_mins {
        0 => 24,
        n => n,
    };
    episodes(a, repeats).saturating_mul(u64::from(duration))
}

fn runtime(mins: u64) -> String {
    format!("{}h {:02}m", mins / 60, mins % 60)
}

fn bucket(a: &AnimeEntry) -> u32 {
    if a.user_score == 0 {
        0
    } else {
        ((a.user_score.min(100) + 5) / 10).clamp(1, 10)
    }
}

fn day(a: &AnimeEntry) -> NaiveDate {
    a.last_updated.with_timezone(&Local).date_naive()
}

#[derive(Clone, PartialEq, Debug)]
enum Filter {
    Status(ListStatus),
    Genre(String),
    Studio(String),
    Format(String),
    Year(String),
    Score(u32),
    Updated(NaiveDate),
}

impl Filter {
    fn same_axis(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    fn matches(&self, a: &AnimeEntry) -> bool {
        match self {
            Self::Status(st) => a.list_status == *st,
            Self::Genre(g) => a.genres.contains(g),
            Self::Studio(s) => a.studios.contains(s),
            Self::Format(f) => a.format.label() == f,
            Self::Year(y) => a.year.to_string() == *y,
            Self::Score(n) => bucket(a) == *n,
            Self::Updated(date) => day(a) == *date,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Status(st) => st.label().into(),
            Self::Genre(s) | Self::Studio(s) | Self::Format(s) => s.clone(),
            Self::Year(y) => format!("Released {y}"),
            Self::Score(0) => "Unrated".into(),
            Self::Score(n) => format!("Score {n}/10"),
            Self::Updated(date) => format!("Updated {}", date.format("%b %e, %Y")),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Group {
    Genres,
    Studios,
    Formats,
    Years,
}

impl Group {
    fn label(self) -> &'static str {
        match self {
            Self::Genres => "Genres",
            Self::Studios => "Studios",
            Self::Formats => "Formats",
            Self::Years => "Release year",
        }
    }
    fn filter(self, label: String) -> Filter {
        match self {
            Self::Genres => Filter::Genre(label),
            Self::Studios => Filter::Studio(label),
            Self::Formats => Filter::Format(label),
            Self::Years => Filter::Year(label),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Order {
    Recent,
    Title,
    Episodes,
    Time,
    Score,
    Files,
}

impl Order {
    fn label(self) -> &'static str {
        match self {
            Self::Recent => "Last updated",
            Self::Title => "Title A–Z",
            Self::Episodes => "Most episodes",
            Self::Time => "Watch time",
            Self::Score => "Highest rated",
            Self::Files => "Local files",
        }
    }
}

pub(super) struct Stats {
    journey: journey::Journey,
    filters: Vec<Filter>,
    group: Group,
    order: Order,
    repeats: bool,
    by_time: bool,
    expanded: bool,
    weeks_back: i64,
    search: String,
    reset_results: bool,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            journey: Default::default(),
            filters: Vec::new(),
            group: Group::Genres,
            order: Order::Recent,
            repeats: true,
            by_time: false,
            expanded: false,
            weeks_back: 0,
            search: String::new(),
            reset_results: false,
        }
    }
}

impl Stats {
    fn toggle(&mut self, filter: Filter) {
        let active = self.filters.contains(&filter);
        self.filters.retain(|f| !f.same_axis(&filter));
        if !active {
            self.filters.push(filter);
        }
        self.reset_results = true;
    }

    // Each chart ignores its own selection so every alternative stays reachable.
    fn select<'a>(&self, rows: &[&'a AnimeEntry], except: Option<&Filter>) -> Rows<'a> {
        rows.iter()
            .copied()
            .filter(|a| {
                self.filters
                    .iter()
                    .all(|f| except.is_some_and(|x| x.same_axis(f)) || f.matches(a))
            })
            .collect()
    }

    fn sort(&self, rows: &mut Rows, lang: TitleLanguage) {
        rows.sort_by(|a, b| {
            let metric = match self.order {
                Order::Recent => b.last_updated.cmp(&a.last_updated),
                Order::Title => std::cmp::Ordering::Equal,
                Order::Episodes => episodes(b, self.repeats).cmp(&episodes(a, self.repeats)),
                Order::Time => minutes(b, self.repeats).cmp(&minutes(a, self.repeats)),
                Order::Score => b.user_score.cmp(&a.user_score),
                Order::Files => b.local_episodes.len().cmp(&a.local_episodes.len()),
            };
            metric.then_with(|| {
                a.display_title(lang)
                    .to_lowercase()
                    .cmp(&b.display_title(lang).to_lowercase())
            })
        });
    }
}

#[derive(Default, Debug)]
struct Summary {
    count: usize,
    eps: u64,
    mins: u64,
    rated: usize,
    points: u64,
    files: usize,
}
impl Summary {
    fn from_rows(rows: &[&AnimeEntry], repeats: bool) -> Self {
        let mut totals = Self::default();
        for a in rows {
            totals.count += 1;
            totals.eps = totals.eps.saturating_add(episodes(a, repeats));
            totals.mins = totals.mins.saturating_add(minutes(a, repeats));
            totals.rated += usize::from(a.user_score > 0);
            totals.points += u64::from(a.user_score);
            totals.files += a.local_episodes.len();
        }
        totals
    }
    fn average(&self) -> String {
        if self.rated == 0 {
            "—".into()
        } else {
            format!("{:.2}", self.points as f64 / (10.0 * self.rated as f64))
        }
    }
}

fn panel(p: &ThemePalette) -> Frame {
    Frame::new()
        .fill(p.bg_surface)
        .corner_radius(12)
        .inner_margin(15)
        .stroke(Stroke::new(1.0_f32, p.border_subtle))
}

fn heading(ui: &mut egui::Ui, p: &ThemePalette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(home::bold(ui,17.))
            .color(p.text_primary),
    );
}

fn text(ui: &egui::Ui, at: Pos2, align: Align2, value: impl ToString, size: f32, color: Color32) {
    ui.painter().text(
        at,
        align,
        value.to_string(),
        if size>=20. {home::bold(ui,size)}else{FontId::proportional(size)},
        color,
    );
}

fn status_color(st: ListStatus, p: &ThemePalette) -> Color32 {
    match st {
        ListStatus::Watching => p.info,
        ListStatus::Completed => p.success,
        ListStatus::PlanToWatch => p.text_muted,
        _ => st.color(p),
    }
}

impl Stats {
    fn metrics(&mut self, ui: &mut egui::Ui, p: &ThemePalette, totals: &Summary) {
        let items = [
            (
                "Anime",
                totals.count.to_string(),
                "titles in view".into(),
                p.info,
                Order::Title,
            ),
            (
                "Episodes",
                totals.eps.to_string(),
                if self.repeats {
                    "incl. rewatches"
                } else {
                    "first run only"
                }
                .into(),
                p.success,
                Order::Episodes,
            ),
            (
                "Watch time",
                format!("{:.1} d", totals.mins as f64 / 1440.0),
                runtime(totals.mins),
                p.accent_secondary,
                Order::Time,
            ),
            (
                "Mean score",
                totals.average(),
                format!("{} rated", totals.rated),
                p.warning,
                Order::Score,
            ),
            (
                "Local files",
                totals.files.to_string(),
                "indexed on disk".into(),
                p.text_secondary,
                Order::Files,
            ),
        ];
        let width = ((ui.available_width() - 40.0) / 5.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (label, value, detail, color, order) in items {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(width, 102.0), Sense::click());
                let active = self.order == order;
                ui.painter().rect_filled(
                    rect,
                    11,
                    if r.hovered() {
                        p.bg_hover
                    } else {
                        p.bg_surface.lerp_to_gamma(color,0.085)
                    },
                );
                ui.painter().rect_stroke(
                    rect,
                    11,
                    Stroke::new(1.0_f32, if active { color } else { p.border_subtle }),
                    StrokeKind::Inside,
                );
                let left = rect.left() + 15.0;
                let icon=match order{Order::Title=>NavPage::AnimeList,Order::Episodes=>NavPage::NowPlaying,Order::Time=>NavPage::History,Order::Score=>NavPage::ForYou,_=>NavPage::Torrents};
                paint_nav_icon(ui.painter(),rect.right_top()+Vec2::new(-21.,21.),icon,color);
                text(
                    ui,
                    Pos2::new(left, rect.top() + 11.0),
                    Align2::LEFT_TOP,
                    label,
                    12.5,
                    p.text_secondary,
                );
                text(
                    ui,
                    Pos2::new(left, rect.top() + 30.0),
                    Align2::LEFT_TOP,
                    value,
                    28.0,
                    p.text_primary,
                );
                text(
                    ui,
                    Pos2::new(left, rect.bottom() - 10.0),
                    Align2::LEFT_BOTTOM,
                    detail,
                    11.5,
                    p.text_secondary,
                );
                let tip = if order == Order::Time {
                    "Estimated from progress and episode lengths. Missing lengths use 24 minutes.\n"
                } else {
                    ""
                };
                if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{tip}Sort titles by {}", order.label()))
                    .clicked()
                {
                    self.order = order;
                    self.reset_results = true;
                }
            }
        });
    }

    fn bar(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        key: Filter,
        ratio: f32,
        value: String,
        color: Color32,
        tip: String,
    ) {
        let (rect, r) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.0), Sense::click());
        let active = self.filters.contains(&key);
        if active || r.hovered() {
            ui.painter()
                .rect_filled(rect, 6, if active { p.accent_soft } else { p.bg_hover });
        }
        let y = rect.center().y;
        let left = rect.left() + 6.0;
        let name_width = (rect.width() * 0.33).clamp(100.0, 185.0);
        let label = key.label();
        let available = Rect::from_min_max(
            Pos2::new(left, rect.top()),
            Pos2::new(left + name_width - 6.0, rect.bottom()),
        );
        ui.painter()
            .with_clip_rect(available.intersect(ui.clip_rect()))
            .text(
                Pos2::new(left, y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                if active { color } else { p.text_primary },
            );
        let track = Rect::from_center_size(
            Pos2::new((left + name_width + rect.right() - 77.0) * 0.5, y),
            Vec2::new((rect.right() - 77.0 - left - name_width).max(1.0), 7.0),
        );
        ui.painter().rect_filled(track, 4, p.bg_elevated);
        if ratio > 0.0 {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    track.min,
                    Vec2::new((track.width() * ratio).max(3.0), track.height()),
                ),
                4,
                color,
            );
        }
        text(
            ui,
            Pos2::new(rect.right() - 6.0, y),
            Align2::RIGHT_CENTER,
            value,
            12.0,
            p.text_secondary,
        );
        if r.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tip)
            .clicked()
        {
            self.toggle(key);
        }
    }

    fn statuses(&mut self, ui: &mut egui::Ui, p: &ThemePalette, rows: &[&AnimeEntry]) {
        let base = self.select(rows, Some(&Filter::Status(ListStatus::Watching)));
        let total = base.len().max(1) as f32;
        let counts =
            ListStatus::all().map(|st| (st, base.iter().filter(|a| a.list_status == st).count()));
        panel(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                heading(ui, p, "Watch status");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} titles", base.len()))
                            .color(p.text_secondary)
                            .size(12.0),
                    );
                });
            });
            let (strip, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
            ui.painter().rect_filled(strip, 4, p.bg_elevated);
            let mut x = strip.left();
            for (st, n) in counts {
                if n == 0 {
                    continue;
                }
                let w = strip.width() * n as f32 / total;
                let part =
                    Rect::from_min_size(Pos2::new(x, strip.top()), Vec2::new(w, strip.height()));
                let r = ui.interact(part, ui.id().with(("status", st)), Sense::click());
                ui.painter()
                    .rect_filled(part.shrink2(Vec2::new(0.6, 0.0)), 3, status_color(st, p));
                if r.hovered() {
                    ui.painter().rect_stroke(
                        part,
                        3,
                        Stroke::new(1.5_f32, p.text_primary),
                        StrokeKind::Inside,
                    );
                }
                if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{}  ·  {n} titles", st.label()))
                    .clicked()
                {
                    self.toggle(Filter::Status(st));
                }
                x += w;
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            for (st, n) in counts {
                let ratio = n as f32 / total;
                self.bar(
                    ui,
                    p,
                    Filter::Status(st),
                    ratio,
                    format!("{n}   {:.0}%", ratio * 100.0),
                    status_color(st, p),
                    format!("{}  ·  {n} of {} titles", st.label(), base.len()),
                );
            }
        });
    }

    fn distribution(&mut self, ui: &mut egui::Ui, p: &ThemePalette, rows: &[&AnimeEntry]) {
        let base = self.select(rows, Some(&Filter::Score(0)));
        let mut counts = [0usize; 11];
        for a in base {
            counts[bucket(a) as usize] += 1;
        }
        let peak = counts[1..].iter().copied().max().unwrap_or(0).max(1) as f32;
        panel(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                heading(ui, p, "Your scores");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .selectable_label(
                            self.filters.contains(&Filter::Score(0)),
                            format!("{} unrated", counts[0]),
                        )
                        .clicked()
                    {
                        self.toggle(Filter::Score(0));
                    }
                });
            });
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 116.0), Sense::hover());
            let width = rect.width() / 10.0;
            for (idx, &n) in counts.iter().enumerate().skip(1) {
                let key = Filter::Score(idx as u32);
                let cell = Rect::from_min_size(
                    rect.min + Vec2::new(width * (idx - 1) as f32, 0.0),
                    Vec2::new(width, rect.height()),
                );
                let r = ui.interact(cell, ui.id().with(("score", idx)), Sense::click());
                let x = cell.center().x;
                let bottom = cell.bottom() - 22.0;
                let h = (n as f32 / peak * 73.0).max(3.0);
                let color = if self.filters.contains(&key) {
                    p.warning
                } else if r.hovered() {
                    p.info
                } else if n > 0 {
                    p.accent
                } else {
                    p.border_strong
                };
                ui.painter().rect_filled(
                    Rect::from_center_size(
                        Pos2::new(x, bottom - h / 2.0),
                        Vec2::new(width * 0.68, h),
                    ),
                    4,
                    color,
                );
                if n > 0 {
                    text(
                        ui,
                        Pos2::new(x, bottom - h - 3.0),
                        Align2::CENTER_BOTTOM,
                        n,
                        12.0,
                        p.text_primary,
                    );
                }
                text(
                    ui,
                    Pos2::new(x, cell.bottom()),
                    Align2::CENTER_BOTTOM,
                    idx,
                    12.0,
                    p.text_secondary,
                );
                let low = if idx == 1 { 0.1 } else { idx as f32 - 0.5 };
                let high = if idx == 10 { 10.0 } else { idx as f32 + 0.4 };
                if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{low:.1}–{high:.1}   ·   {n} titles"))
                    .clicked()
                {
                    self.toggle(key);
                }
            }
        });
    }

    fn breakdown(&mut self, ui: &mut egui::Ui, p: &ThemePalette, rows: &[&AnimeEntry]) {
        panel(p).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(7.0, 5.0);
                for g in [Group::Genres, Group::Studios, Group::Formats, Group::Years] {
                    if ui.selectable_value(&mut self.group, g, g.label()).clicked() {
                        self.expanded = false;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Rank by").size(12.0).color(p.text_secondary));
                ui.selectable_value(&mut self.by_time, false, "Titles");
                ui.selectable_value(&mut self.by_time, true, "Watch time");
            });
            let base = self.select(rows, Some(&self.group.filter(String::new())));
            let mut groups: BTreeMap<String, Rows> = BTreeMap::new();
            for a in base {
                let mut insert = |s: String| groups.entry(s).or_default().push(a);
                match self.group {
                    Group::Genres => a.genres.iter().cloned().for_each(insert),
                    Group::Studios => a.studios.iter().cloned().for_each(insert),
                    Group::Formats => insert(a.format.label().to_owned()),
                    Group::Years if a.year > 0 => insert(a.year.to_string()),
                    Group::Years => {}
                }
            }
            let mut data: Vec<_> = groups
                .into_iter()
                .map(|(name, entries)| {
                    let summary = Summary::from_rows(&entries, self.repeats);
                    let amount = if self.by_time {
                        summary.mins
                    } else {
                        summary.count as u64
                    };
                    (name, summary, amount)
                })
                .collect();
            data.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
            let peak = data.first().map_or(1, |t| t.2.max(1)) as f32;
            if data.is_empty() {
                ui.label("No metadata for this selection.");
            }
            ui.spacing_mut().item_spacing.y = 3.0;
            for (name, s, value) in data.iter().take(if self.expanded { data.len() } else { 6 }) {
                let label = if self.by_time {
                    format!("{:.1} h", s.mins as f64 / 60.0)
                } else {
                    s.count.to_string()
                };
                let tip = format!(
                    "{name}\n{} titles   ·   {} episodes   ·   {}\nMean score   {}   ({} rated)",
                    s.count,
                    s.eps,
                    runtime(s.mins),
                    s.average(),
                    s.rated
                );
                self.bar(
                    ui,
                    p,
                    self.group.filter(name.clone()),
                    *value as f32 / peak,
                    label,
                    p.accent_secondary,
                    tip,
                );
            }
            if data.len() > 6
                && ui
                    .small_button(if self.expanded {
                        "Show less".into()
                    } else {
                        format!("Show all {}", data.len())
                    })
                    .clicked()
            {
                self.expanded = !self.expanded;
            }
        });
    }

    fn calendar(&mut self, ui: &mut egui::Ui, p: &ThemePalette, rows: &[&AnimeEntry]) {
        let today = Local::now().date_naive();
        let base = self.select(rows, Some(&Filter::Updated(today)));
        let mut days = BTreeMap::new();
        for a in base {
            *days.entry(day(a)).or_insert(0usize) += 1;
        }
        panel(p).show(ui, |ui| {
            let weeks = ((ui.available_width() - 35.0) / 16.0)
                .floor()
                .clamp(12.0, 52.0) as i64;
            let monday =
                today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
            let start = monday - chrono::Duration::weeks(self.weeks_back + weeks - 1);
            ui.horizontal(|ui| {
                heading(ui, p, "Last update by day");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(self.weeks_back > 0, egui::Button::new(">"))
                        .on_hover_text("Newer weeks")
                        .clicked()
                    {
                        self.weeks_back = (self.weeks_back - weeks).max(0);
                    }
                    if ui
                        .add_enabled(
                            days.keys().next().is_some_and(|d| *d < start),
                            egui::Button::new("<"),
                        )
                        .on_hover_text("Older weeks")
                        .clicked()
                    {
                        self.weeks_back += weeks;
                    }
                    ui.label(
                        RichText::new(format!("{}", start.format("%b %Y")))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                });
            });
            ui.label(
                RichText::new("Each title appears on its latest list edit.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
            let (area, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 133.0), Sense::hover());
            for (i, name) in [(0, "Mon"), (2, "Wed"), (4, "Fri"), (6, "Sun")] {
                text(
                    ui,
                    area.min + Vec2::new(0.0, 26.0 + 16.0 * i as f32),
                    Align2::LEFT_CENTER,
                    name,
                    11.0,
                    p.text_secondary,
                );
            }
            let dx = (area.width() - 35.0) / weeks as f32;
            for week in 0..weeks {
                for d in 0..7 {
                    let date = start + chrono::Duration::days(week * 7 + d);
                    if date > today {
                        continue;
                    }
                    let at = area.min + Vec2::new(35.0 + dx * week as f32, 19.0 + 16.0 * d as f32);
                    if d == 0 && date.day() <= 7 && week + 1 < weeks {
                        text(
                            ui,
                            Pos2::new(at.x, area.top()),
                            Align2::LEFT_TOP,
                            date.format("%b"),
                            11.0,
                            p.text_secondary,
                        );
                    }
                    let n = days.get(&date).copied().unwrap_or_default();
                    let rect = Rect::from_min_size(at, Vec2::new(dx - 3.0, 13.0));
                    let key = Filter::Updated(date);
                    let active = self.filters.contains(&key);
                    let r = ui.interact(
                        rect,
                        ui.id().with(date),
                        if n > 0 || active {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let col = match n {
                        0 => p.bg_elevated,
                        1 => p.success.gamma_multiply(0.48),
                        2..=4 => p.success.gamma_multiply(0.74),
                        _ => p.success,
                    };
                    ui.painter().rect_filled(rect, 3, col);
                    if r.hovered() || active {
                        ui.painter().rect_stroke(
                            rect,
                            3,
                            Stroke::new(1.5_f32, p.text_primary),
                            StrokeKind::Inside,
                        );
                    }
                    if r.on_hover_text(format!(
                        "{}   ·   {n} titles updated",
                        date.format("%b %e, %Y")
                    ))
                    .clicked()
                    {
                        self.toggle(key);
                    }
                }
            }
        });
    }

    fn results(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        rows: &Rows,
        settings: &AppSettings,
        actions: &mut Vec<UiAction>,
    ) {
        let lang = settings.title_language;
        ui.horizontal(|ui| {
            heading(ui, p, &format!("{} titles", rows.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::ComboBox::from_id_salt("stats_order")
                    .width(126.0)
                    .selected_text(self.order.label())
                    .show_ui(ui, |ui| {
                        for o in [
                            Order::Recent,
                            Order::Time,
                            Order::Episodes,
                            Order::Score,
                            Order::Title,
                            Order::Files,
                        ] {
                            if ui.selectable_value(&mut self.order, o, o.label()).changed() {
                                self.reset_results = true;
                            }
                        }
                    });
            });
        });
        let mut scroll = ScrollArea::vertical()
            .id_salt("stats_titles")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.reset_results) {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui,|ui|{
            if rows.is_empty(){
                ui.label("No titles match these filters.");
                if ui.button("Clear filters").clicked(){ self.filters.clear(); self.search.clear(); }
            }
            for a in rows {
                let title=a.display_title(lang);
                let width=ui.available_width()-10.0;
                let (rect,_)=ui.allocate_exact_size(Vec2::new(width,92.0),Sense::hover());
                if !ui.is_rect_visible(rect){continue;}
                let card=ui.interact(Rect::from_min_max(rect.min,Pos2::new(rect.right()-95.0,rect.bottom())),ui.id().with(("title",a.id)),Sense::click());
                ui.painter().rect_filled(rect,10,if card.hovered(){p.bg_hover}else{p.bg_surface});
                let inset=rect.shrink(9.0);
                let poster=Rect::from_min_size(inset.min,Vec2::new(52.0,74.0));
                let mut cover=ui.new_child(egui::UiBuilder::new().max_rect(poster).layout(Layout::top_down(Align::Min)));
                paint_poster(&mut cover,poster.size(),&a.cover_url,title,p);
                let x=poster.right()+11.0;
                let content=Rect::from_min_max(Pos2::new(x,inset.top()),inset.max);
                let mut label_ui=ui.new_child(egui::UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
                let name=label_ui.add(egui::Label::new(RichText::new(title).size(14.0).strong().color(p.text_primary)).truncate().sense(Sense::click()));
                let progress=if a.total_episodes>0 {format!("{}/{}",a.watched_episodes,a.total_episodes)}else{format!("{} ep",a.watched_episodes)};
                let score=if a.user_score>0 {format!("{:.1}/10",a.user_score as f32/10.0)}else{"Unrated".into()};
                let info=format!("{}  ·  {}  ·  {}",a.list_status.label(),progress,score);
                text(ui,Pos2::new(x,inset.top()+26.0),Align2::LEFT_TOP,info,11.5,status_color(a.list_status,p));
                let stat=match self.order {
                    Order::Files=>format!("{} local files",a.local_episodes.len()),
                    Order::Recent=>format!("Updated {}",day(a).format("%b %e, %Y")),
                    _=>format!("{} ep  ·  {}",episodes(a,self.repeats),runtime(minutes(a,self.repeats)))
                };
                text(ui,Pos2::new(x,inset.bottom()-11.0),Align2::LEFT_CENTER,stat,11.5,p.text_secondary);
                let tip=format!("{title}\n{}   ·   {} episodes   ·   {}\n{} rewatches   ·   {} local files\nOpen details",a.format.label(),episodes(a,self.repeats),runtime(minutes(a,self.repeats)),a.rewatch_count,a.local_episodes.len());
                if name.on_hover_text(&tip).clicked() || card.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked(){actions.push(UiAction::OpenInspector(a.id));}
                if a.airing_status!=AiringStatus::NotYetAired {
                    let area=Rect::from_min_max(inset.max-Vec2::new(91.0,27.0),inset.max);
                    let mut button=ui.new_child(egui::UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
                    button.spacing_mut().button_padding.x=7.0;
                    watch::Episode::next(a).button(&mut button,settings.player,p,actions);
                }
            }
        });
    }
}

impl TaigaApp {
    pub(super) fn render_statistics(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = &self.palette;
        let s = &mut self.stats;
        let settings = &self.state.settings;
        design::heading(ui,p,"Statistics");
        ui.horizontal_wrapped(|ui| {
            for (i, title) in ["Overview", "Anime Wrapped", "Taste evolution", "Timeline"]
                .iter()
                .enumerate()
            {
                if design::tab(ui,p,title,s.journey.tab==i){s.journey.tab=i;}
            }
            if self.state.demo_library && s.journey.tab != 0 {
                ui.small("Sample library");
            }
        });
        if s.journey.tab != 0 {
            s.journey.show(ui, &self.state, p, actions);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(
                    if self.state.demo_library && settings.active_service == SyncService::AniList {
                        "Sample library"
                    } else {
                        settings.active_service.label()
                    },
                )
                .color(p.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Reset").clicked() {
                    *s = Stats {
                        reset_results: true,
                        ..Default::default()
                    };
                }
                if ui.checkbox(&mut s.repeats, "Include rewatches").changed() {
                    s.reset_results = true;
                }
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut s.search)
                            .hint_text("Search titles…")
                            .desired_width(170.0),
                    )
                    .changed()
                {
                    s.reset_results = true;
                }
            });
        });
        let query = s.search.to_lowercase();
        let rows: Rows = self
            .state
            .anime_list
            .iter()
            .filter(|a| {
                query.trim().is_empty()
                    || a.all_searchable_titles()
                        .iter()
                        .any(|name| name.to_lowercase().contains(query.trim()))
            })
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(26.0);
            if s.filters.is_empty() {
                ui.label(
                    RichText::new("Select a chart to filter titles. Select a total to sort them.")
                        .size(12.5)
                        .color(p.text_secondary),
                );
            } else {
                for f in s.filters.clone() {
                    if ui.button(format!("{}   ×", f.label())).clicked() {
                        s.toggle(f);
                    }
                }
            }
        });
        let selected = s.select(&rows, None);
        s.metrics(ui, p, &Summary::from_rows(&selected, s.repeats));
        ui.add_space(5.0);
        let width = ui.available_width();
        let right_width = (width * 0.39).clamp(305.0, 520.0);
        let left_width = width - right_width - 16.0;
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(
                Vec2::new(left_width, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_width);
                    ui.spacing_mut().item_spacing.x = 7.0;
                    ScrollArea::vertical()
                        .id_salt("stats_charts")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(left_width - 10.0);
                            s.statuses(ui, p, &rows);
                            ui.add_space(4.0);
                            s.distribution(ui, p, &rows);
                            ui.add_space(4.0);
                            s.breakdown(ui, p, &rows);
                            ui.add_space(4.0);
                            s.calendar(ui, p, &rows);
                        });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(right_width, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_width);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let mut matching = s.select(&rows, None);
                    s.sort(&mut matching, settings.title_language);
                    s.results(ui, p, &matching, settings, actions);
                },
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_intersect_and_can_be_switched_or_cleared() {
        let mut items = default_starter_state().anime_list;
        items.truncate(3);
        for (idx, a) in items.iter_mut().enumerate() {
            a.genres = if idx < 2 {
                vec!["Drama".into()]
            } else {
                vec!["Mystery".into()]
            };
            a.list_status = if idx == 0 {
                ListStatus::Watching
            } else {
                ListStatus::Completed
            };
        }
        let all: Rows = items.iter().collect();
        let mut s = Stats::default();
        let status = Filter::Status(ListStatus::Completed);
        let drama = Filter::Genre("Drama".into());
        s.toggle(status.clone());
        s.toggle(drama.clone());
        assert_eq!(s.select(&all, None), vec![&items[1]]);
        assert_eq!(s.select(&all, Some(&status)).len(), 2);
        assert_eq!(s.select(&all, Some(&drama)).len(), 2);
        s.toggle(Filter::Status(ListStatus::Watching));
        assert_eq!(s.select(&all, None), vec![&items[0]]);
        s.toggle(drama);
        s.toggle(Filter::Status(ListStatus::Watching));
        assert_eq!(s.select(&all, None), all);
    }

    #[test]
    fn short_episodes_rewatches_and_unknowns() {
        let mut a = default_starter_state().anime_list.remove(0);
        a.episode_duration_mins = 3;
        a.watched_episodes = 5;
        a.total_episodes = 12;
        a.rewatch_count = 2;
        assert_eq!(minutes(&a, false), 15);
        assert_eq!(minutes(&a, true), 87);
        a.episode_duration_mins = 0;
        assert_eq!(minutes(&a, true), 29 * 24);
        a.total_episodes = 0;
        assert_eq!(episodes(&a, true), 5);
    }

    #[test]
    fn empty_unrated_and_bucket_boundaries() {
        assert_eq!(Summary::from_rows(&[], false).average(), "—");
        let mut a = default_starter_state().anime_list.remove(0);
        for (raw, b) in [
            (0, 0),
            (1, 1),
            (14, 1),
            (15, 2),
            (94, 9),
            (95, 10),
            (100, 10),
        ] {
            a.user_score = raw;
            assert_eq!(bucket(&a), b);
        }
        let mut b = a.clone();
        b.user_score = 0;
        let stats = Summary::from_rows(&[&a, &b], false);
        assert_eq!(stats.average(), "10.00");
        assert_eq!(stats.rated, 1);
    }

    #[test]
    fn sorting_uses_current_rewatch_setting_and_calendar_uses_local_day() {
        let mut a = default_starter_state().anime_list.remove(0);
        a.episode_duration_mins = 20;
        a.watched_episodes = 3;
        a.rewatch_count = 1;
        a.total_episodes = 5;
        let mut b = a.clone();
        b.rewatch_count = 0;
        b.watched_episodes = 4;
        b.last_updated = a.last_updated - chrono::Duration::days(2);
        let mut rows = vec![&b, &a];
        let mut s = Stats {
            order: Order::Time,
            ..Default::default()
        };
        s.sort(&mut rows, TitleLanguage::English);
        assert_eq!(rows[0], &a);
        s.repeats = false;
        s.sort(&mut rows, TitleLanguage::English);
        assert_eq!(rows[0], &b);
        s.toggle(Filter::Updated(day(&a)));
        assert_eq!(s.select(&rows, None), vec![&a]);
    }
}

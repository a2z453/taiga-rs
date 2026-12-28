//! Dated milestones and current library snapshots are deliberately distinct.
use super::*;
use std::collections::{BTreeSet, HashMap};

pub(crate) fn anilist_date(v: &serde_json::Value) -> String {
    let complete = || {
        NaiveDate::from_ymd_opt(
            v["year"]
                .as_i64()
                .filter(|y| (1..=9999).contains(y))?
                .try_into()
                .ok()?,
            v["month"].as_u64()?.try_into().ok()?,
            v["day"].as_u64()?.try_into().ok()?,
        )
    };
    complete().map_or_else(String::new, |d| d.to_string())
}

#[derive(Default)]
pub(super) struct Journey {
    pub tab: usize,
    year: Option<i32>,
    month: Option<u32>,
    strict: bool,
    genre: Option<String>,
    search: String,
    newest: bool,
    monthly: Option<bool>,
}

struct Moment<'a> {
    day: NaiveDate,
    entry: &'a AnimeEntry,
    label: &'a str,
    estimated: bool,
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn milestones(s: &PersistedState) -> Vec<Moment<'_>> {
    let mut moments = Vec::new();
    let mut library = HashMap::new();
    for a in &s.anime_list {
        library.insert(a.id, a);
        if a.list_status == ListStatus::PlanToWatch && a.watched_episodes == 0 {
            continue;
        }
        let start = date(&a.start_date);
        let end = date(&a.finish_date);
        if let Some(day) = start {
            moments.push(Moment {
                day,
                entry: a,
                label: "Started",
                estimated: false,
            });
        }
        if let Some(day) = end {
            moments.push(Moment {
                day,
                entry: a,
                label: "Finished",
                estimated: false,
            });
        }
        if start.is_none()
            && end.is_none()
            && (a.watched_episodes > 0 || a.list_status == ListStatus::Completed)
        {
            moments.push(Moment {
                day: day(a),
                entry: a,
                label: "Last list update",
                estimated: true,
            });
        }
    }
    let n = s.history.len();
    let events = if n >= 2 && history::demo_pair(&s.history[n - 2..]) {
        &s.history[..n - 2]
    } else {
        &s.history
    };
    for e in events {
        if let Some(&entry) = library.get(&e.anime_id) {
            let label = if e.detail.is_empty() {
                e.action.as_str()
            } else {
                e.detail.as_str()
            };
            moments.push(Moment {
                day: e.timestamp.with_timezone(&Local).date_naive(),
                entry,
                label,
                estimated: false,
            });
        }
    }
    moments.sort_by_key(|m| m.day);
    moments
}

fn watch_date(a:&AnimeEntry,strict:bool)->Option<NaiveDate>{
 date(&a.finish_date).or_else(||date(&a.start_date)).or_else(||(!strict).then(||day(a)))
}

fn yearly(s: &PersistedState, strict: bool) -> BTreeMap<i32, Rows<'_>> {
    let mut years = BTreeMap::<i32, Rows>::new();
    for a in &s.anime_list {
        if a.watched_episodes == 0 && a.list_status != ListStatus::Completed {
            continue;
        }
        let stamp=watch_date(a,strict);
        if let Some(d) = stamp {
            years.entry(d.year()).or_default().push(a);
        }
    }
    years
}
fn genres<'a>(rows: &[&'a AnimeEntry]) -> Vec<(&'a str, usize)> {
    let mut counts = BTreeMap::new();
    for a in rows {
        for name in &a.genres {
            *counts.entry(name.as_str()).or_default() += 1usize;
        }
    }
    let mut sorted: Vec<_> = counts.into_iter().collect();
    sorted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    sorted
}

impl Journey {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        s: &PersistedState,
        p: &ThemePalette,
        actions: &mut Vec<UiAction>,
    ) {
        let lang = s.settings.title_language;
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.strict, "Hide last-update estimates")
                .changed()
            {
                self.month = None;
            }
            if self.tab == 3 {
                ui.checkbox(&mut self.newest, "Newest first");
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search timeline…")
                        .desired_width(190.),
                );
            }
        });
        if self.tab == 3 {
            self.timeline(ui, s, p, actions);
            return;
        }
        ui.small("Titles are grouped by finish date, then start date, then last update. Ratings and episode totals reflect your library today.");
        let years = yearly(s, self.strict);
        let Some(&latest) = years.keys().next_back() else {
            ui.label("No watched titles with matching dates.");
            return;
        };
        let year = self
            .year
            .filter(|y| years.contains_key(y))
            .unwrap_or(latest);
        if self.tab == 1 {
            ui.horizontal_wrapped(|ui| {
                for &y in years.keys().rev() {
                    if ui.selectable_label(y == year, y.to_string()).clicked() {
                        self.year = Some(y);
                    }
                }
            });
            let rows = &years[&year];
            let sorted = genres(rows);
            let mut best = rows.clone();
            best.sort_by_key(|a| std::cmp::Reverse((a.user_score, a.watched_episodes)));
            let estimates = rows
                .iter()
                .filter(|a| date(&a.start_date).is_none() && date(&a.finish_date).is_none())
                .count();
            let eps: u64 = rows.iter().map(|a| episodes(a, false)).sum();
            let mins: u64 = rows.iter().map(|a| minutes(a, false)).sum();
            let completed = rows
                .iter()
                .filter(|a| a.list_status == ListStatus::Completed)
                .count();
            ScrollArea::vertical().id_salt(("wrapped",year)).show(ui,|ui|{
                ui.set_width(ui.available_width());
                panel(p).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("{year}    /    ANIME WRAPPED")).strong().size(16.).color(p.accent));
                    ui.add_space(6.);
                    let cell=((ui.available_width()-ui.spacing().item_spacing.x*3.)/4.).floor().min(200.);
                    ui.horizontal(|ui|{
                        for (label,value) in [("Titles",rows.len().to_string()),("Completed",completed.to_string()),("Episodes",eps.to_string()),("Estimated runtime",runtime(mins))]{
                            ui.vertical(|ui|{
                                ui.set_width(cell);
                                ui.label(RichText::new(value).strong().size(27.));
                                ui.label(RichText::new(label).color(p.text_secondary));
                            });
                        }
                    });
                    ui.small(format!("{estimates} estimated dates   ·   Runtime excludes rewatches and assumes 24 min for unknown durations."));
                });
                ui.add_space(8.);
                heading(ui,p,"Your highest ratings");
                let width=((ui.available_width()-ui.spacing().item_spacing.x*4.)/5.).floor().min(160.);
                ui.horizontal_top(|ui|{
                    for (rank,a) in best.iter().filter(|a|a.user_score>0).take(5).enumerate(){
                        let title=a.display_title(lang);
                        
                        ui.vertical(|ui|{
                            ui.set_width(width);
                            let poster=paint_poster(ui,Vec2::new(width,(width*1.38).round()),&a.cover_url,title,p);
                            if ui.interact(poster,ui.id().with(("wrapped",a.id)),Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(title).clicked(){actions.push(UiAction::OpenInspector(a.id));}
                            ui.strong(format!("#{}   ·   {:.1}/10",rank+1,a.user_score as f32/10.));
                            if ui.add(egui::Label::new(title).sense(Sense::click()).truncate()).on_hover_text(title).clicked(){actions.push(UiAction::OpenInspector(a.id));}
                        });
                    }
                    if best[0].user_score==0{ui.small("Rate a title to see your favorites here.");}
                });
                ui.add_space(10.);
                heading(ui,p,"Top genres");
                for (g,n) in sorted.iter().take(6){
                    if ui.add(egui::ProgressBar::new(*n as f32/rows.len() as f32).text(format!("{g}    ·    {n} titles")).desired_height(24.)).interact(Sense::click()).on_hover_text("Compare across years").clicked(){
                        self.genre=Some(g.to_string());self.tab=2;
                    }
                }
            });
        } else {
            let all: BTreeSet<&str> = years
                .values()
                .flatten()
                .flat_map(|a| a.genres.iter().map(String::as_str))
                .collect();
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.genre, None, "Top genre");
                for name in all {
                    ui.selectable_value(&mut self.genre, Some(name.to_owned()), name);
                }
            });
            let mut monthly=self.monthly.unwrap_or(years.len()==1);
            ui.horizontal_wrapped(|ui|{
                heading(ui,p,"Share of titles");
                if ui.selectable_value(&mut monthly,true,"Monthly").changed() | ui.selectable_value(&mut monthly,false,"Yearly").changed(){self.monthly=Some(monthly);}
            });
            ui.small("Choose a genre to compare periods. Select a date to open that year’s Wrapped.");
            let mut periods=BTreeMap::<(i32,u32),Rows>::new();
            for (&yr,rows) in &years{
                for a in rows{
                    let month=if monthly {watch_date(a,self.strict).map_or(0,|d|d.month())}else{0};
                    periods.entry((yr,month)).or_default().push(*a);
                }
            }
            ScrollArea::vertical()
                .id_salt("taste_evolution")
                .show(ui, |ui| {
                    for (&(yr,month), rows) in &periods {
                        let ranked = genres(rows);
                        let (g, n) = if let Some(g) = self.genre.as_deref() {
                            (
                                g,
                                ranked
                                    .iter()
                                    .find(|(name, _)| *name == g)
                                    .map_or(0, |x| x.1),
                            )
                        } else {
                            ranked.first().copied().unwrap_or(("Unknown", 0))
                        };
                        let fraction = n as f32 / rows.len() as f32;
                        ui.horizontal(|ui| {
                            let label=NaiveDate::from_ymd_opt(yr,month,1).map_or_else(||yr.to_string(),|d|d.format("%b %Y").to_string());
                            if ui.add_sized([94.,26.],egui::Button::new(label)).clicked() {
                                self.year = Some(yr);
                                self.tab = 1;
                            }
                            ui.add(egui::ProgressBar::new(fraction).desired_height(26.).text(
                                format!("{g}     {n} / {}     {:.0}%", rows.len(), fraction * 100.),
                            ))
                            .on_hover_text(
                                rows.iter()
                                    .filter(|a| a.genres.iter().any(|name| name == g))
                                    .take(10)
                                    .map(|a| a.display_title(lang))
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                        });
                    }
                });
        }
    }

    fn timeline(
        &mut self,
        ui: &mut egui::Ui,
        s: &PersistedState,
        p: &ThemePalette,
        actions: &mut Vec<UiAction>,
    ) {
        let lang = s.settings.title_language;
        let query = self.search.trim().to_lowercase();
        let mut rows = milestones(s);
        rows.retain(|m| {
            (!self.strict || !m.estimated)
                && (query.is_empty()
                    || m.entry
                        .all_searchable_titles()
                        .iter()
                        .any(|t| t.to_lowercase().contains(&query))
                    || m.label.to_lowercase().contains(&query))
        });
        ui.small("Start and finish dates plus retained local history for library titles. Estimated entries only indicate a list update.");
        let years: BTreeSet<_> = rows.iter().map(|m| m.day.year()).collect();
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_value(&mut self.year, None, "All years")
                .changed()
            {
                self.month = None;
            }
            for yr in years.into_iter().rev() {
                if ui
                    .selectable_value(&mut self.year, Some(yr), yr.to_string())
                    .changed()
                {
                    self.month = None;
                }
            }
        });
        if self.year.is_some_and(|y| !rows.iter().any(|m|m.day.year()==y)){self.year=None;self.month=None;}
        rows.retain(|m| self.year.is_none_or(|y| y == m.day.year()));
        if self.month.is_some_and(|i| !rows.iter().any(|m|m.day.month()==i)){self.month=None;}
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.month, None, "All months");
            for i in 1..=12 {
                let n = rows.iter().filter(|m| m.day.month() == i).count();
                if n > 0 {
                    let name = NaiveDate::from_ymd_opt(2000, i, 1)
                        .unwrap()
                        .format("%b")
                        .to_string();
                    ui.selectable_value(&mut self.month, Some(i), format!("{name}  {n}"));
                }
            }
        });
        rows.retain(|m| self.month.is_none_or(|x| x == m.day.month()));
        if self.newest {
            rows.reverse();
        }
        if rows.is_empty() {
            ui.label("No events match this selection.");
        }
        ScrollArea::vertical()
            .id_salt(("journey", self.year, self.month, self.newest))
            .show_rows(ui, 54., rows.len(), |ui, range| {
                for i in range {
                    let m = &rows[i];
                    let (r, hit) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 54.), Sense::click());
                    let center = r.left_center() + Vec2::new(115., 0.);
                    let ink = if m.estimated { p.text_muted } else { p.accent };
                    let paint = ui.painter().with_clip_rect(r);
                    if hit.hovered() {
                        paint.rect_filled(r, 9, p.bg_hover);
                    }
                    paint.circle_filled(center, 4., ink);
                    paint.text(
                        r.left_center() + Vec2::new(5., 0.),
                        Align2::LEFT_CENTER,
                        m.day.format("%d %b %Y").to_string(),
                        FontId::proportional(13.),
                        p.text_secondary,
                    );
                    let title = m.entry.display_title(lang);
                    paint.text(
                        center + Vec2::new(16., -11.),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(15.),
                        p.text_primary,
                    );
                    paint.text(
                        center + Vec2::new(16., 11.),
                        Align2::LEFT_CENTER,
                        if m.estimated {
                            "Last list update   ·   Estimated"
                        } else {
                            m.label
                        },
                        FontId::proportional(13.),
                        p.text_secondary,
                    );
                    if hit
                        .on_hover_text(format!("{title}\n{}", m.label))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        actions.push(UiAction::OpenInspector(m.entry.id));
                    }
                }
            });
    }
}

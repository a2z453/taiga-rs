//! Profile milestones are calculated from the current library, never from simulated playback.
use super::*;

const GROUPS: [&str; 8] = [
    "Finishes",
    "Episodes",
    "Formats",
    "Discovery",
    "Ratings & rewatches",
    "Genres",
    "History",
    "Secret",
];
const LICENSE: &str = include_str!("../../assets/lucide/LICENSE");

#[derive(Clone, Copy)]
struct Icon(&'static str, &'static [u8]);
macro_rules! icon {
    ($name:literal) => {
        Icon(
            concat!("bytes://achievements/", $name, ".svg"),
            include_bytes!(concat!("../../assets/lucide/", $name, ".svg")),
        )
    };
}

include!("progression.rs");
impl Icon {
    fn draw(self, ui: &egui::Ui, center: Pos2, size: f32, color: Color32) {
        let rect = Rect::from_center_size(center, Vec2::splat(size));
        if ui.is_rect_visible(rect) {
            egui::Image::from_bytes(self.0, self.1)
                .fit_to_exact_size(rect.size())
                .tint(color)
                .paint_at(ui, rect);
        }
    }
}

struct Award {
    id: &'static str,
    group: usize,
    name: &'static str,
    icon: Icon,
    count: u64,
    goal: u64,
    description: &'static str,
}
impl Award {
    fn earned(&self) -> bool {
        self.count >= self.goal
    }
    fn fraction(&self) -> f32 {
        (self.count as f32 / self.goal as f32).min(1.)
    }
    fn color(&self, p: &ThemePalette) -> Color32 {
        let colors = if p.is_dark {
            [
                [255, 198, 98],
                [102, 197, 255],
                [198, 156, 255],
                [81, 221, 183],
                [255, 147, 166],
                [255, 157, 99],
                [98, 213, 212],
                [243, 145, 253],
            ]
        } else {
            [
                [145, 82, 0],
                [0, 91, 158],
                [104, 53, 177],
                [0, 106, 81],
                [172, 39, 86],
                [163, 58, 12],
                [0, 98, 105],
                [126, 39, 144],
            ]
        };
        rgb(colors[self.group])
    }
}

fn catalog(list: &[AnimeEntry], log: &Log) -> Vec<Award> {
    let watched: Vec<_> = list
        .iter()
        .filter(|a| a.watched_episodes > 0 || a.list_status == ListStatus::Completed)
        .collect();
    let finished: Vec<_> = watched
        .iter()
        .copied()
        .filter(|a| a.list_status == ListStatus::Completed)
        .collect();
    let count = finished.len();
    let episodes: u64 = watched.iter().map(|a| u64::from(a.watched_episodes)).sum();
    let formats = |fmt| finished.iter().filter(|a| a.format == fmt).count();
    let genres = watched
        .iter()
        .flat_map(|a| a.genres.iter())
        .filter(|g| !g.trim().is_empty())
        .collect::<HashSet<_>>()
        .len();
    let studios = watched
        .iter()
        .flat_map(|a| a.studios.iter())
        .filter(|g| !g.trim().is_empty())
        .collect::<HashSet<_>>()
        .len();
    let years = watched
        .iter()
        .map(|a| a.year)
        .filter(|&y| y > 0)
        .collect::<HashSet<_>>();
    let decades = years.iter().map(|y| y / 10).collect::<HashSet<_>>().len();
    let rated = watched.iter().filter(|a| a.user_score > 0).count();
    let perfect = watched.iter().filter(|a| a.user_score == 100).count();
    let rewatches = watched.iter().filter(|a| a.rewatch_count > 0).count();
    let genre = |g: &str| {
        finished
            .iter()
            .filter(|a| a.genres.iter().any(|v| v.eq_ignore_ascii_case(g)))
            .count()
    };
    let mut awards = Vec::new();
    macro_rules! award {
        ($id:literal,$group:expr,$name:literal,$icon:literal,$count:expr,$goal:expr,$description:literal) => {
            awards.push(Award {
                id: $id,
                group: $group,
                name: $name,
                icon: icon!($icon),
                count: $count as u64,
                goal: $goal,
                description: $description,
            })
        };
    }
    award!(
        "first-finale",
        0,
        "First finale",
        "flag",
        count,
        1,
        "Finish your first anime."
    );
    award!(
        "ten-seasons",
        0,
        "Ten seasons",
        "medal",
        count,
        10,
        "Complete 10 anime."
    );
    award!(
        "quarter-club",
        0,
        "Quarter club",
        "award",
        count,
        25,
        "Complete 25 anime."
    );
    award!(
        "fifty-finishes",
        0,
        "Fifty finishes",
        "trophy",
        count,
        50,
        "Complete 50 anime."
    );
    award!(
        "century-club",
        0,
        "Century club",
        "crown",
        count,
        100,
        "Complete 100 anime."
    );
    award!(
        "hall-of-fame",
        0,
        "Hall of fame",
        "landmark",
        count,
        250,
        "Complete 250 anime."
    );
    award!(
        "final-boss",
        0,
        "Final boss",
        "castle",
        count,
        500,
        "Complete 500 anime."
    );

    award!(
        "press-play",
        1,
        "Press play",
        "circle-play",
        episodes,
        1,
        "Log your first episode."
    );
    award!(
        "up-next",
        1,
        "Up next",
        "list-video",
        episodes,
        25,
        "Log 25 episodes."
    );
    award!(
        "triple-digits",
        1,
        "Triple digits",
        "zap",
        episodes,
        100,
        "Log 100 episodes."
    );
    award!(
        "on-a-roll",
        1,
        "On a roll",
        "fast-forward",
        episodes,
        500,
        "Log 500 episodes."
    );
    award!(
        "1000-episodes",
        1,
        "1,000 episodes",
        "flame",
        episodes,
        1000,
        "Log 1,000 episodes."
    );
    award!(
        "hyperdrive",
        1,
        "Hyperdrive",
        "rocket",
        episodes,
        2500,
        "Log 2,500 episodes."
    );
    award!(
        "supernova",
        1,
        "Supernova",
        "orbit",
        episodes,
        5000,
        "Log 5,000 episodes."
    );

    award!(
        "big-screen",
        2,
        "Big screen",
        "popcorn",
        formats(AnimeFormat::Movie),
        1,
        "Finish an anime movie."
    );
    award!(
        "film-festival",
        2,
        "Film festival",
        "clapperboard",
        formats(AnimeFormat::Movie),
        10,
        "Finish 10 anime movies."
    );
    award!(
        "box-set",
        2,
        "Box set",
        "disc-3",
        formats(AnimeFormat::Ova),
        3,
        "Finish 3 OVAs."
    );
    award!(
        "web-premiere",
        2,
        "Web premiere",
        "monitor-play",
        formats(AnimeFormat::Ona),
        3,
        "Finish 3 ONAs."
    );
    award!(
        "bonus-round",
        2,
        "Bonus round",
        "gift",
        formats(AnimeFormat::Special),
        3,
        "Finish 3 anime specials."
    );
    award!(
        "long-haul",
        2,
        "Long haul",
        "mountain",
        finished.iter().filter(|a| a.watched_episodes >= 50).count(),
        1,
        "Finish a title with at least 50 episodes watched."
    );
    award!(
        "short-sweet",
        2,
        "Short & sweet",
        "timer",
        finished
            .iter()
            .filter(|a| (1..=10).contains(&a.episode_duration_mins))
            .count(),
        5,
        "Finish 5 titles with episodes of 10 minutes or less."
    );

    award!(
        "genre-explorer",
        3,
        "Genre explorer",
        "compass",
        genres,
        10,
        "Watch anime spanning 10 genres."
    );
    award!(
        "full-spectrum",
        3,
        "Full spectrum",
        "rainbow",
        genres,
        15,
        "Watch anime spanning 15 genres."
    );
    award!(
        "studio-tour",
        3,
        "Studio tour",
        "building-2",
        studios,
        10,
        "Watch work from 10 studios."
    );
    award!(
        "studio-atlas",
        3,
        "Studio atlas",
        "map",
        studios,
        40,
        "Watch work from 40 studios."
    );
    award!(
        "time-traveler",
        3,
        "Time traveler",
        "hourglass",
        decades,
        4,
        "Watch anime from 4 different decades."
    );
    award!(
        "yearbook",
        3,
        "Yearbook",
        "calendar-days",
        years.len(),
        20,
        "Watch anime from 20 release years."
    );
    award!(
        "retro-rewind",
        3,
        "Retro rewind",
        "cassette-tape",
        finished
            .iter()
            .filter(|a| (1..2000).contains(&a.year))
            .count(),
        3,
        "Finish 3 anime released before 2000."
    );

    award!(
        "first-verdict",
        4,
        "First verdict",
        "star",
        rated,
        1,
        "Rate a watched anime."
    );
    award!(
        "critic",
        4,
        "Critic",
        "notebook-pen",
        rated,
        25,
        "Rate 25 watched anime."
    );
    award!(
        "jury-duty",
        4,
        "Jury duty",
        "gavel",
        rated,
        100,
        "Rate 100 watched anime."
    );
    award!(
        "perfect-ten",
        4,
        "Perfect ten",
        "gem",
        perfect,
        1,
        "Give a watched anime a perfect score."
    );
    award!(
        "top-shelf",
        4,
        "Top shelf",
        "library",
        perfect,
        5,
        "Give 5 watched anime a perfect score."
    );
    award!(
        "encore",
        4,
        "Encore",
        "repeat-2",
        rewatches,
        1,
        "Record a rewatch on one anime."
    );
    award!(
        "on-repeat",
        4,
        "On repeat",
        "rotate-ccw",
        rewatches,
        5,
        "Record rewatches on 5 different anime."
    );

    award!(
        "meet-cute",
        5,
        "Meet cute",
        "heart",
        genre("Romance"),
        10,
        "Finish 10 romance anime."
    );
    award!(
        "punchline",
        5,
        "Punchline",
        "laugh",
        genre("Comedy"),
        10,
        "Finish 10 comedies."
    );
    award!(
        "spellbound",
        5,
        "Spellbound",
        "wand-sparkles",
        genre("Fantasy"),
        10,
        "Finish 10 fantasy anime."
    );
    award!(
        "crossed-blades",
        5,
        "Crossed blades",
        "swords",
        genre("Action"),
        10,
        "Finish 10 action anime."
    );
    award!(
        "cozy-corner",
        5,
        "Cozy corner",
        "coffee",
        genre("Slice of Life"),
        10,
        "Finish 10 slice of life anime."
    );
    award!(
        "plot-twist",
        5,
        "Plot twist",
        "fingerprint",
        genre("Mystery"),
        5,
        "Finish 5 mystery anime."
    );
    award!(
        "deep-space",
        5,
        "Deep space",
        "satellite",
        genre("Sci-Fi"),
        5,
        "Finish 5 sci-fi anime."
    );
    award!(
        "curtain-call",
        5,
        "Curtain call",
        "drama",
        genre("Drama"),
        10,
        "Finish 10 dramas."
    );
    award!(
        "after-dark",
        5,
        "After dark",
        "ghost",
        genre("Horror"),
        3,
        "Finish 3 horror anime."
    );
    award!(
        "overtime",
        5,
        "Overtime",
        "volleyball",
        genre("Sports"),
        3,
        "Finish 3 sports anime."
    );
    award!(
        "sound-check",
        5,
        "Sound check",
        "headphones",
        genre("Music"),
        3,
        "Finish 3 music anime."
    );
    award!(
        "mind-games",
        5,
        "Mind games",
        "brain",
        genre("Psychological"),
        5,
        "Finish 5 psychological anime."
    );
    award!(
        "wayfinder",
        5,
        "Wayfinder",
        "tent",
        genre("Adventure"),
        10,
        "Finish 10 adventure anime."
    );
    award!(
        "other-side",
        5,
        "Other side",
        "moon-star",
        genre("Supernatural"),
        10,
        "Finish 10 supernatural anime."
    );
    award!(
        "suspense",
        5,
        "Suspense",
        "activity",
        genre("Thriller"),
        5,
        "Finish 5 thrillers."
    );
    award!(
        "pilot-license",
        5,
        "Pilot license",
        "bot",
        genre("Mecha"),
        3,
        "Finish 3 mecha anime."
    );
    let tagged = |name: &str| {
        finished
            .iter()
            .filter(|a| a.achievement_tags.iter().any(|t| t == name))
            .count()
    };
    award!(
        "gl",
        5,
        "Yuri enthusiast",
        "heart",
        tagged("Girls' Love"),
        10,
        "Finish 10 Girls’ Love anime."
    );
    award!(
        "bl",
        5,
        "BL enthusiast",
        "rainbow",
        tagged("Boys' Love"),
        10,
        "Finish 10 Boys’ Love anime."
    );
    award!(
        "duality",
        5,
        "The duality",
        "gem",
        tagged("Girls' Love").min(tagged("Boys' Love")),
        10,
        "Finish 10 BL and 10 GL anime."
    );
    award!(
        "damage",
        5,
        "Emotional damage",
        "drama",
        tagged("Tragedy"),
        10,
        "Finish 10 tragedies."
    );
    award!(
        "isekai",
        5,
        "Isekai resident",
        "castle",
        tagged("Isekai"),
        30,
        "Finish 30 isekai anime."
    );
    award!(
        "romantic",
        5,
        "Romance addict",
        "heart",
        genre("Romance"),
        50,
        "Finish 50 romances."
    );
    award!(
        "unfinished",
        0,
        "Unfinished business",
        "hourglass",
        list.iter()
            .filter(|a| a.list_status == ListStatus::OnHold)
            .count(),
        50,
        "Put 50 titles on hold."
    );
    award!(
        "beyond",
        1,
        "Beyond saving",
        "orbit",
        episodes,
        10000,
        "Log 10,000 episodes."
    );
    award!(
        "regrets",
        4,
        "No regrets",
        "star",
        perfect,
        25,
        "Give 25 perfect scores."
    );
    award!(
        "grass",
        6,
        "Touch grass",
        "tent",
        log.best,
        20,
        "Log 20 episodes in one day."
    );
    award!(
        "one-more",
        6,
        "Just one more",
        "coffee",
        log.binge,
        10,
        "Log 10 single episodes with gaps under an hour."
    );
    award!(
        "second",
        6,
        "Second chance",
        "rotate-ccw",
        finished.iter().any(|a| log.dropped.contains(&a.id)),
        1,
        "Finish a previously dropped title."
    );
    award!(
        "night",
        7,
        "Sleep is optional",
        "moon-star",
        log.night,
        1,
        "Log an episode between 4 and 5 am."
    );
    award!(
        "repeat",
        7,
        "Against my judgment",
        "repeat-2",
        watched
            .iter()
            .any(|a| a.rewatch_count > 0 && (1..50).contains(&a.user_score)),
        1,
        "Rewatch a title rated below 5."
    );
    award!(
        "eras",
        7,
        "Across time",
        "cassette-tape",
        decades,
        6,
        "Watch anime from six decades."
    );
    award!(
        "week",
        7,
        "Seven days",
        "calendar-days",
        log.streak,
        7,
        "Log episodes seven days in a row."
    );
    awards
}

#[derive(Default)]
pub(super) struct Shelf {
    open: bool,
    group: Option<usize>,
    mode: usize,
    licenses: bool,
}

fn medallion(ui: &egui::Ui, center: Pos2, a: &Award, p: &ThemePalette) {
    let painter = ui.painter();
    let color = a.color(p);
    let ink = if a.earned() { color } else { p.text_muted };
    painter.circle_filled(center, 24., ink.gamma_multiply(0.11));
    painter.circle_stroke(
        center,
        23.,
        Stroke::new(2_f32, if a.earned() { color } else { p.border_strong }),
    );
    if a.earned() {
        if rarity(a).1 >= 250
            && ui.is_rect_visible(Rect::from_center_size(center, Vec2::splat(50.)))
        {
            let angle = ui.input(|i| i.time) as f32 * 1.6;
            for i in 0..8 {
                let pos = center + Vec2::angled(angle - i as f32 * 0.08) * 23.;
                painter.circle_filled(pos, 3. - i as f32 * 0.28, rarity_color(a, p));
            }
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        painter.circle_stroke(center, 19.5, Stroke::new(1_f32, color.gamma_multiply(0.35)));
    } else if a.count > 0 {
        let points = (0..=48)
            .map(|i| {
                let angle = std::f32::consts::TAU * (i as f32 / 48. * a.fraction() - 0.25);
                center + Vec2::angled(angle) * 23.
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(2.5_f32, color)));
    }
    a.icon.draw(ui, center, 24., ink);
    let mark = center + Vec2::new(17., 16.);
    painter.circle_filled(mark, 9., p.bg_surface);
    painter.circle_filled(mark, 7.5, ink);
    let icon = if a.earned() {
        icon!("check")
    } else {
        icon!("lock-keyhole")
    };
    icon.draw(ui, mark, 11., contrast_text(ink));
}

fn highlights(awards: &[Award], visitor: bool) -> Vec<&Award> {
    // Pick a milestone from each category, then fill spare slots with close goals.
    let mut picks = Vec::new();
    for group in 0..GROUPS.len() {
        if picks.len() == LIMIT {
            break;
        }
        if let Some(a) = awards
            .iter()
            .filter(|a| a.group == group && a.earned())
            .max_by_key(|a| (a.goal, a.count))
        {
            picks.push(a);
        }
    }
    let mut rest: Vec<_> = awards
        .iter()
        .filter(|a| (!visitor || a.earned()) && !picks.iter().any(|b| b.name == a.name))
        .collect();
    rest.sort_by(|a, b| {
        a.earned()
            .cmp(&b.earned())
            .then_with(|| b.fraction().total_cmp(&a.fraction()))
    });
    picks.extend(rest.into_iter().take(LIMIT.saturating_sub(picks.len())));
    picks
}

const LIMIT: usize = 6;
fn picks<'a>(awards: &'a [Award], visitor: bool, saved: Option<&[String]>) -> Vec<&'a Award> {
    let Some(ids) = saved else {
        return highlights(awards, visitor);
    };
    let mut result: Vec<&Award> = Vec::new();
    for id in ids.iter().take(LIMIT) {
        if let Some(a) = awards.iter().find(|a| a.id == id && a.earned()) {
            if !result.iter().any(|b| b.id == a.id) {
                result.push(a);
            }
        }
    }
    result
}

struct DragBadge(String);

// Existing pins move in order. A new badge takes the indicated slot.
fn badge_target(
    ui: &egui::Ui,
    r: &egui::Response,
    ids: &[String],
    to: usize,
    p: &ThemePalette,
) -> Option<(String, usize)> {
    let badge = r.dnd_hover_payload::<DragBadge>()?;
    let from = ids.iter().position(|id| id == &badge.0);
    if from == Some(to) {
        return None;
    }
    let rect = r.rect;
    if let Some(i) = from.filter(|_| to < ids.len()) {
        let y = if i < to { rect.bottom() } else { rect.top() };
        ui.painter()
            .hline(rect.x_range(), y, Stroke::new(3_f32, p.accent));
    } else {
        ui.painter()
            .rect_stroke(rect, 8, Stroke::new(2_f32, p.accent), StrokeKind::Inside);
    }
    r.dnd_release_payload::<DragBadge>()
        .map(|b| (b.0.clone(), to))
}

fn place_badge(ids: &mut Vec<String>, badge: String, to: usize) {
    if let Some(from) = ids.iter().position(|id| id == &badge) {
        ids.remove(from);
        ids.insert(to.min(ids.len()), badge);
    } else if to < ids.len() {
        ids[to] = badge;
    } else if ids.len() < LIMIT {
        ids.push(badge);
    }
}

pub(super) fn edit(
    ui: &mut egui::Ui,
    v: &mut Profile,
    _s: &PersistedState,
    p: &ThemePalette,
    progress: &Progress,
) {
    let awards = progress.awards.as_slice();
    let mut ids = v.showcase.clone().unwrap_or_else(|| {
        highlights(&awards, true)
            .iter()
            .map(|a| a.id.to_owned())
            .collect()
    });
    let mut moved = None;
    let mut manual = v.showcase.is_some();
    section(ui, "Achievement showcase", p, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} / {LIMIT}", ids.len()));
            ui.selectable_value(&mut manual, false, "Automatic");
            ui.selectable_value(&mut manual, true, "Custom");
            if ui.small_button("Clear all").clicked() {
                ids.clear();
                manual = true;
            }
        });
        if !manual {
            ui.label("TaigaRS picks your highlights as you earn them.");
            return;
        }
        ui.label("Drag a badge to its new position. The first badge appears at the top left.");
        let mut removed = None;
        let width = (ui.available_width() - 90.).clamp(180., 480.);
        for (i, id) in ids.iter().enumerate() {
            let award = awards.iter().find(|a| a.id == id);
            ui.horizontal(|ui| {
                let key = ui.make_persistent_id(("showcase_badge", id));
                let dragging = ui.ctx().is_being_dragged(key);
                let row = ui
                    .dnd_drag_source(key, DragBadge(id.clone()), |ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(width, 60.), Sense::hover());
                        let paint = ui.painter();
                        paint.rect_filled(r, 10, p.bg_elevated);
                        if dragging {
                            paint.rect_stroke(
                                r,
                                10,
                                Stroke::new(2_f32, p.accent),
                                StrokeKind::Inside,
                            );
                        }
                        let left = r.left_center();
                        for x in [12., 17.] {
                            for y in [-6., 0., 6.] {
                                paint.circle_filled(left + Vec2::new(x, y), 1.6, p.text_muted);
                            }
                        }
                        paint.text(
                            left + Vec2::new(38., 0.),
                            egui::Align2::CENTER_CENTER,
                            format!("{:02}", i + 1),
                            FontId::proportional(13.),
                            p.text_secondary,
                        );
                        if let Some(a) = award {
                            medallion(ui, left + Vec2::new(80., 0.), a, p);
                        }
                        let title = award
                            .filter(|a| a.earned())
                            .map_or("Unavailable", |a| a.name);
                        let text = paint.layout(
                            title.into(),
                            FontId::proportional(14.),
                            p.text_primary,
                            width - 122.,
                        );
                        paint.galley(
                            left + Vec2::new(114., -text.size().y / 2.),
                            text,
                            p.text_primary,
                        );
                    })
                    .response;
                if let Some(drop) = badge_target(ui, &row, &ids, i, p) {
                    moved = Some(drop);
                }
                if let Some(a) = award {
                    row.on_hover_text(a.description);
                }
                if ui.small_button("Remove").clicked() {
                    removed = Some(i);
                }
            });
        }
        if ids.len() < LIMIT {
            let drop_zone = ui.add_sized(
                [width, 40.],
                egui::Button::new("Drop here to add a badge").sense(Sense::hover()),
            );
            if let Some(drop) = badge_target(ui, &drop_zone, &ids, ids.len(), p) {
                moved = Some(drop);
            }
        }
        if let Some(i) = removed {
            ids.remove(i);
        }
    });
    if !manual {
        v.showcase = None;
        return;
    }
    section(ui, "Earned achievements", p, |ui| {
        if ids.len() >= LIMIT {
            ui.label("Drag a new badge onto a numbered badge to replace it. Drag numbered badges onto each other to reorder.");
        } else if !awards.iter().any(Award::earned) {
            ui.label("Your earned badges will appear here.");
        } else {
            ui.label("Click to add or remove. Drag onto a numbered badge to replace it or reorder your picks.");
        }
        for (group, title) in GROUPS.iter().enumerate() {
            let mut earned = awards
                .iter()
                .filter(|a| a.group == group && a.earned())
                .peekable();
            if earned.peek().is_none() {
                continue;
            }
            ui.add_space(5.);
            ui.label(RichText::new(*title).color(p.text_secondary));
            ui.horizontal_wrapped(|ui| {
                for a in earned {
                    let index = ids.iter().position(|id| id == a.id);
                    let image = egui::Image::from_bytes(a.icon.0, a.icon.1)
                        .fit_to_exact_size(Vec2::splat(20.))
                        .tint(a.color(p));
                    let text = index.map_or_else(
                        || format!("+  {}", a.name),
                        |i| format!("{}  ·  {}", i + 1, a.name),
                    );
                    let button = egui::Button::image_and_text(image, text)
                        .selected(index.is_some())
                        .wrap_mode(egui::TextWrapMode::Extend);
                    let chip = ui
                        .add(button.sense(Sense::click_and_drag()))
                        .on_hover_cursor(egui::CursorIcon::Grab);
                    chip.dnd_set_drag_payload(DragBadge(a.id.to_owned()));
                    if let Some(i) = index {
                        if let Some(drop) = badge_target(ui, &chip, &ids, i, p) {
                            moved = Some(drop);
                        }
                    }
                    if chip.dragged() {
                        if let Some(pos) = ui.ctx().pointer_interact_pos() {
                            let paint = ui
                                .ctx()
                                .layer_painter(egui::LayerId::new(egui::Order::Tooltip, chip.id));
                            let r = Rect::from_center_size(
                                pos + Vec2::new(0., -29.),
                                chip.rect.size() + Vec2::new(8., 6.),
                            );
                            paint.rect_filled(r, 8, p.bg_elevated);
                            paint.rect_stroke(
                                r,
                                8,
                                Stroke::new(2_f32, a.color(p)),
                                StrokeKind::Inside,
                            );
                            let mut ghost =
                                ui.new_child(egui::UiBuilder::new().layer_id(paint.layer_id()));
                            ghost.set_clip_rect(ui.ctx().screen_rect());
                            a.icon.draw(
                                &ghost,
                                r.left_center() + Vec2::new(17., 0.),
                                20.,
                                a.color(p),
                            );
                            paint.text(
                                r.left_center() + Vec2::new(34., 0.),
                                egui::Align2::LEFT_CENTER,
                                a.name,
                                FontId::proportional(13.),
                                p.text_primary,
                            );
                        }
                    }
                    if chip.on_hover_text(a.description).clicked()
                        && (index.is_some() || ids.len() < LIMIT)
                    {
                        if let Some(i) = index {
                            ids.remove(i);
                        } else {
                            ids.push(a.id.to_owned());
                        }
                    }
                }
            });
        }
    });
    if let Some((badge, to)) = moved {
        place_badge(&mut ids, badge, to);
    }
    if egui::DragAndDrop::has_payload_of_type::<DragBadge>(ui.ctx()) {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let clip = ui.clip_rect();
            let dy = if pos.y < clip.top() + 48. {
                10.
            } else if pos.y > clip.bottom() - 48. {
                -10.
            } else {
                0.
            };
            if dy != 0. {
                ui.scroll_with_delta_animation(
                    Vec2::new(0., dy),
                    egui::style::ScrollAnimation::none(),
                );
                ui.ctx().request_repaint();
            }
        }
    }
    v.showcase = Some(ids);
}

impl Shelf {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        s: &PersistedState,
        p: &ThemePalette,
        visitor: bool,
        saved: Option<&[String]>,
        progress: &Progress,
    ) -> bool {
        let mut customize = false;
        let _ = s;
        let awards = progress.awards.as_slice();
        if awards.is_empty() {
            return false;
        }
        let earned = awards.iter().filter(|a| a.earned()).count();
        let selected = picks(&awards, visitor, saved);
        if visitor && selected.is_empty() {
            return false;
        }
        section(ui, "Achievements", p, |ui| {
            ui.horizontal(|ui| {
                let text = if visitor {
                    format!("{earned} earned")
                } else {
                    format!(
                        "{earned}/{} · {:.0}%",
                        awards.len(),
                        100. * earned as f32 / awards.len() as f32
                    )
                };
                ui.label(RichText::new(text).size(13.).color(p.text_secondary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("View all").clicked() {
                        *self = Self {
                            open: true,
                            ..Default::default()
                        };
                    }
                    if !visitor {
                        customize = ui.small_button("Customize").clicked();
                    }
                });
            });
            if !visitor {
                let (bar, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.), Sense::hover());
                ui.painter().rect_filled(bar, 3, p.bg_elevated);
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        bar.min,
                        Vec2::new(bar.width() * earned as f32 / awards.len() as f32, 6.),
                    ),
                    3,
                    p.accent,
                );
            }
            ui.add_space(5.);
            let cols = if ui.available_width() < 345. { 2 } else { 3 };
            let gap = 8.;
            let w = ((ui.available_width() - gap * (cols - 1) as f32) / cols as f32).floor();
            if selected.is_empty() {
                ui.label("Choose badges with Customize.");
            }
            for row in selected.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &a in row {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(w, 94.), Sense::click());
                        let color = if a.earned() { a.color(p) } else { p.text_muted };
                        let paint = ui.painter();
                        paint.rect_filled(
                            rect,
                            13,
                            color.gamma_multiply(if response.hovered() { 0.15 } else { 0.065 }),
                        );
                        paint.rect_stroke(
                            rect,
                            13,
                            Stroke::new(
                                1_f32,
                                color.gamma_multiply(if response.hovered() { 0.90 } else { 0.24 }),
                            ),
                            StrokeKind::Inside,
                        );
                        medallion(ui, rect.center_top() + Vec2::new(0., 35.), a, p);
                        let mut size = 13.5;
                        let mut label = paint.layout_no_wrap(
                            a.name.into(),
                            FontId::proportional(size),
                            p.text_primary,
                        );
                        if label.size().x > w - 8. {
                            size *= (w - 8.) / label.size().x;
                            label = paint.layout_no_wrap(
                                a.name.into(),
                                FontId::proportional(size),
                                p.text_primary,
                            );
                        }
                        paint.galley(
                            rect.center_bottom() - Vec2::new(label.size().x / 2., 27.),
                            label,
                            p.text_primary,
                        );
                        let tip = if a.earned() {
                            format!("Earned  ·  {}", a.description)
                        } else {
                            format!("{}  ·  {} / {}", a.description, a.count, a.goal)
                        };
                        if response
                            .on_hover_text(tip)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            *self = Self {
                                open: true,
                                group: Some(a.group),
                                ..Default::default()
                            };
                        }
                    }
                });
            }
            if !visitor {
                if let Some(next) = awards
                    .iter()
                    .filter(|a| !a.earned())
                    .max_by(|a, b| a.fraction().total_cmp(&b.fraction()))
                {
                    ui.add_space(3.);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Up next").color(p.text_secondary).size(13.));
                        if ui.link(next.name).on_hover_text(next.description).clicked() {
                            *self = Self {
                                open: true,
                                group: Some(next.group),
                                mode: 2,
                                licenses: false,
                            };
                        }
                        ui.label(
                            RichText::new(format!("{} / {}", next.count, next.goal))
                                .color(next.color(p))
                                .strong(),
                        );
                    });
                }
            }
        });
        if self.open {
            self.gallery(ui.ctx(), awards, visitor, p);
        }
        customize
    }

    fn gallery(&mut self, ctx: &egui::Context, awards: &[Award], visitor: bool, p: &ThemePalette) {
        let modal = egui::Modal::new(egui::Id::new("award_gallery")).show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.set_width((screen.width() - 80.).min(830.));
            ui.horizontal(|ui| {
                ui.heading(if visitor {
                    "Earned achievements"
                } else {
                    "Achievement collection"
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        self.open = false;
                    }
                });
            });
            ui.add_space(5.);
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.group, None, "All");
                for (i, name) in GROUPS.iter().enumerate() {
                    if !visitor || awards.iter().any(|a| a.group == i && a.earned()) {
                        ui.selectable_value(&mut self.group, Some(i), *name);
                    }
                }
            });
            if !visitor {
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in ["All goals", "Earned", "In progress"].iter().enumerate() {
                        ui.selectable_value(&mut self.mode, i, *name);
                    }
                });
            }
            let mut filtered: Vec<_> = awards
                .iter()
                .filter(|a| {
                    self.group.is_none_or(|g| a.group == g)
                        && if visitor {
                            a.earned()
                        } else {
                            match self.mode {
                                1 => a.earned(),
                                2 => !a.earned(),
                                _ => true,
                            }
                        }
                })
                .collect();
            if self.mode == 2 {
                filtered.sort_by(|a, b| b.fraction().total_cmp(&a.fraction()));
            }
            ui.separator();
            ScrollArea::vertical()
                .id_salt(("awards", self.group, self.mode, visitor))
                .max_height((screen.height() - 248.).max(160.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let cols = if ui.available_width() >= 750. { 2 } else { 1 };
                    let width = ((ui.available_width() - 22.) / cols as f32).floor();
                    if filtered.is_empty() {
                        ui.label(if self.mode == 2 {
                            "All goals in this category are complete."
                        } else {
                            "No awards earned in this category yet."
                        });
                    }
                    for row in filtered.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.;
                            for &a in row {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::new(width, 108.), Sense::hover());
                                if !ui.is_rect_visible(r) {
                                    continue;
                                }
                                let paint = ui.painter();
                                let color = rarity_color(a, p);
                                paint.rect_filled(
                                    r,
                                    13,
                                    if a.earned() {
                                        color.gamma_multiply(0.08)
                                    } else {
                                        p.bg_elevated
                                    },
                                );
                                paint.rect_stroke(
                                    r,
                                    13,
                                    Stroke::new(
                                        1_f32,
                                        if a.earned() {
                                            color.gamma_multiply(0.32)
                                        } else {
                                            p.border_subtle
                                        },
                                    ),
                                    StrokeKind::Inside,
                                );
                                medallion(ui, r.left_center() + Vec2::new(40., 0.), a, p);
                                let x = r.left() + 80.;
                                let right = r.right() - 15.;
                                paint.text(
                                    Pos2::new(x, r.top() + 14.),
                                    Align2::LEFT_TOP,
                                    format!("{}   ·   {}", a.name, rarity(a).0),
                                    FontId::proportional(14.),
                                    p.text_primary,
                                );
                                let description = paint.layout(
                                    a.description.into(),
                                    FontId::proportional(13.5),
                                    p.text_secondary,
                                    right - x,
                                );
                                paint.galley(
                                    Pos2::new(x, r.top() + 38.),
                                    description,
                                    p.text_secondary,
                                );
                                let y = r.bottom() - 17.;
                                let status = if a.earned() {
                                    "Earned".to_string()
                                } else {
                                    format!("{} / {}", a.count, a.goal)
                                };
                                paint.text(
                                    Pos2::new(right, y),
                                    Align2::RIGHT_CENTER,
                                    status,
                                    FontId::proportional(12.5),
                                    color,
                                );
                                let track = Rect::from_min_max(
                                    Pos2::new(x, y - 2.5),
                                    Pos2::new(right - 84., y + 2.5),
                                );
                                paint.rect_filled(track, 3, p.border_subtle);
                                paint.rect_filled(
                                    Rect::from_min_size(
                                        track.min,
                                        Vec2::new(track.width() * a.fraction(), 5.),
                                    ),
                                    3,
                                    color,
                                );
                            }
                        });
                    }
                    if self.licenses {
                        ui.label(LICENSE);
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} achievements", filtered.len()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Lucide icons · License").clicked() {
                        self.licenses = !self.licenses;
                    }
                });
            });
        });
        if modal.should_close() {
            self.open = false;
        }
    }
}

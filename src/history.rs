use super::*;

const SAVE_DELAY: Duration = Duration::from_millis(850);
const LIMIT: usize = 500;

// Keep only the editable fields. A library scan or cover refresh isn't a user edit.
#[derive(Clone, PartialEq)]
struct Fields {
    status: ListStatus,
    episode: u32,
    score: u32,
    rewatching: bool,
    repeats: u32,
    start: String,
    finish: String,
    notes: String,
    aliases: Vec<String>,
}

impl Fields {
    fn read(a: &AnimeEntry) -> Self {
        Self {
            status: a.list_status,
            episode: a.watched_episodes,
            score: a.user_score,
            rewatching: a.rewatching,
            repeats: a.rewatch_count,
            start: a.start_date.clone(),
            finish: a.finish_date.clone(),
            notes: a.notes.clone(),
            aliases: a.user_synonyms.clone(),
        }
    }

    fn changes(&self, new: &Self) -> String {
        let mut parts = Vec::new();
        if self.status != new.status {
            parts.push(format!("{} → {}", self.status.label(), new.status.label()));
        }
        if self.episode != new.episode {
            parts.push(format!("Ep {} → {}", self.episode, new.episode));
        }
        if self.score != new.score {
            parts.push(format!(
                "Score {:.1} → {:.1}",
                self.score as f32 / 10.0,
                new.score as f32 / 10.0
            ));
        }
        if self.rewatching != new.rewatching {
            parts.push(
                if new.rewatching {
                    "Rewatch started"
                } else {
                    "Rewatch stopped"
                }
                .into(),
            );
        }
        if self.repeats != new.repeats {
            parts.push(format!("Rewatches {} → {}", self.repeats, new.repeats));
        }
        if self.start != new.start || self.finish != new.finish {
            parts.push("Dates changed".into());
        }
        if self.notes != new.notes {
            parts.push("Notes changed".into());
        }
        if self.aliases != new.aliases {
            parts.push("Synonyms changed".into());
        }
        if parts.is_empty() {
            "Previous values restored".into()
        } else {
            parts.join("   ·   ")
        }
    }
}

// One open inspector owns at most one active history row. A sync or a separate
// activity ends that group. Queue IDs still change on every actual save so a
// delayed response cannot acknowledge a more recent change.
pub(super) struct Edit {
    id: u64,
    original: Fields,
    saved: Fields,
    dirty_at: Option<Instant>,
    row: Option<DateTime<Utc>>,
}

impl Edit {
    pub(super) fn new(a: &AnimeEntry) -> Self {
        let saved = Fields::read(a);
        Self {
            id: a.id,
            original: saved.clone(),
            saved,
            dirty_at: None,
            row: None,
        }
    }

    pub(super) fn changed(&mut self, now: Instant) {
        self.dirty_at = Some(now);
    }

    fn flush(
        &mut self,
        state: &mut PersistedState,
        next: &mut u64,
        now: Instant,
        force: bool,
    ) -> bool {
        let Some(when) = self.dirty_at else {
            return false;
        };
        if !force && now.saturating_duration_since(when) < SAVE_DELAY {
            return false;
        }
        self.dirty_at = None;
        let Some(a) = state.anime_list.iter_mut().find(|a| a.id == self.id) else {
            return false;
        };
        let current = Fields::read(a);
        if current == self.saved {
            return false;
        }
        let replace = state.history.first().is_some_and(|h| {
            Some(h.timestamp) == self.row && h.anime_id == self.id && h.action == "Details Edited"
        });
        if !replace {
            self.original = self.saved.clone();
        }
        let detail = self.original.changes(&current);
        a.last_updated = Utc::now();
        self.saved = current;
        self.row = record(state, next, self.id, "Details Edited", &detail, replace);
        true
    }
}

pub(super) fn record(
    state: &mut PersistedState,
    next: &mut u64,
    id: u64,
    action: &str,
    detail: &str,
    replace: bool,
) -> Option<DateTime<Utc>> {
    let anime = state.anime_list.iter().find(|a| a.id == id)?;
    let title = anime
        .display_title(state.settings.title_language)
        .to_owned();
    let timestamp = Utc::now();
    let item = SyncQueueItem {
        id: *next,
        anime_id: id,
        anime_title: title.clone(),
        status: anime.list_status,
        episode: anime.watched_episodes,
        score: anime.user_score,
        notes: anime.notes.clone(),
        queued_at: timestamp,
    };
    *next += 1;
    state.sync_queue.retain(|q| q.anime_id != id);
    state.sync_queue.push(item);
    let event = HistoryEvent {
        timestamp,
        anime_id: id,
        anime_title: title,
        action: action.into(),
        detail: detail.into(),
    };
    if replace {
        state.history[0] = event;
    } else {
        state.history.insert(0, event);
    }
    state.history.truncate(LIMIT);
    Some(timestamp)
}

impl TaigaApp {
    pub(super) fn flush_edits(&mut self, finish: bool) {
        if let Some(edit) = &mut self.edit {
            if edit.flush(
                &mut self.state,
                &mut self.next_id_counter,
                Instant::now(),
                finish,
            ) {
                self.persist();
            }
        }
        if finish {
            self.edit = None;
        }
    }
}

fn legacy(ev: &HistoryEvent) -> bool {
    ev.action == "Details Edited" && ev.detail == "Updated via Inspector"
}

// Match the pair shipped with older starter libraries, including the matching
// timestamp. Real episode changes must remain visible, even for these shows.
pub(super) fn demo_pair(events: &[HistoryEvent]) -> bool {
    matches!(events, [a,b] if a.timestamp==b.timestamp
        && a.anime_id==154587 && a.anime_title=="Frieren: Beyond Journey's End"
        && b.anime_id==171018 && b.anime_title=="DAN DA DAN"
        && a.action=="Episode Updated" && b.action=="Episode Updated"
        && a.detail=="Progress 23 -> 24" && b.detail=="Progress 8 -> 9")
}

struct Row<'a> {
    event: &'a HistoryEvent,
    count: usize,
    sample: bool,
}

fn rows<'a>(events: &'a [HistoryEvent], query: &str, raw: bool) -> Vec<Row<'a>> {
    let query = query.trim().to_lowercase();
    let mut out = Vec::new();
    let sample_at = events
        .len()
        .checked_sub(2)
        .filter(|&i| demo_pair(&events[i..]))
        .unwrap_or(events.len());
    let mut i = 0;
    while i < events.len() {
        let start = i;
        let event = &events[i];
        let sample = i >= sample_at;
        i += 1;
        if !raw && sample {
            continue;
        }
        if !raw && legacy(event) {
            while let Some(other) = events.get(i) {
                let gap = events[i - 1].timestamp - other.timestamp;
                if !legacy(other)
                    || other.anime_id != event.anime_id
                    || other.anime_title != event.anime_title
                    || gap < chrono::Duration::zero()
                    || gap > chrono::Duration::seconds(60)
                {
                    break;
                }
                i += 1;
            }
        }
        if query.is_empty()
            || [&event.anime_title, &event.detail, &event.action]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
        {
            out.push(Row {
                event,
                count: i - start,
                sample,
            });
        }
    }
    out
}

#[derive(Default)]
pub(super) struct View {
    search: String,
    raw: bool,
}

impl View {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, p: &ThemePalette, events: &[HistoryEvent]) {
        let mut reset = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Activity").font(home::bold(ui,19.))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                reset |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.search)
                            .desired_width(210.0)
                            .hint_text("Search titles or changes…"),
                    )
                    .changed();
                reset |= ui
                    .checkbox(&mut self.raw, "Show raw log")
                    .on_hover_text(
                        "Show each original record, including repeated edits and starter examples.",
                    )
                    .changed();
            });
        });
        let items = rows(events, &self.search, self.raw);
        if items.is_empty() {
            let message = if self.search.trim().is_empty() {
                "No activity yet."
            } else {
                "No matching activity."
            };
            ui.label(RichText::new(message).color(p.text_secondary));
            return;
        }
        let mut list = ScrollArea::vertical()
            .id_salt("activity_rows")
            .auto_shrink([false, false]);
        if reset {
            list = list.vertical_scroll_offset(0.0);
        }
        list.show_rows(ui, 54.0, items.len(), |ui, range| {
            for row in &items[range] {
                let ev = row.event;
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width() - 10.0, 54.0),
                    Sense::hover(),
                );
                if response.hovered() {
                    ui.painter().rect_filled(rect, 7, p.bg_elevated);
                }
                let (action, color) = if row.sample {
                    ("Sample", p.text_muted)
                } else if ev.action == "Episode Updated" {
                    ("Episode", p.success)
                } else if ev.action == "Details Edited" {
                    ("Edited", p.info)
                } else {
                    (&ev.action[..], p.accent_secondary)
                };
                let when = ev.timestamp.with_timezone(&Local);
                let detail = if row.count > 1 {
                    format!("{} repeated editor updates grouped", row.count)
                } else if !self.raw && legacy(ev) {
                    "Edited in the previous version".into()
                } else {
                    ev.detail.clone()
                };
                let paint = |x: f32, y: f32, value: &str, size: f32, c: Color32| {
                    ui.painter()
                        .with_clip_rect(ui.clip_rect().intersect(rect))
                        .text(
                            rect.min + Vec2::new(x, y),
                            Align2::LEFT_CENTER,
                            value,
                            FontId::proportional(size),
                            c,
                        );
                };
                paint(
                    9.0,
                    16.0,
                    &when.format("%b %e, %Y").to_string(),
                    12.0,
                    p.text_secondary,
                );
                paint(
                    9.0,
                    37.0,
                    &when.format("%H:%M:%S").to_string(),
                    12.0,
                    p.text_muted,
                );
                paint(118.0, 16.0, &truncate_str(action, 13), 12.0, color);
                paint(225.0, 16.0, &ev.anime_title, 14.0, p.text_primary);
                paint(225.0, 37.0, &detail, 12.5, p.text_secondary);
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    Stroke::new(1.0_f32, p.border_subtle),
                );
                response.on_hover_text(format!(
                    "{}\n{}   ·   {}\n{}",
                    ev.anime_title,
                    ev.action,
                    when.format("%Y-%m-%d %H:%M:%S%.3f"),
                    detail
                ));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_event(id: u64, age: i64) -> HistoryEvent {
        HistoryEvent {
            timestamp: DateTime::from_timestamp(1700000000 - age, 0).unwrap(),
            anime_id: id,
            anime_title: format!("Title {id}"),
            action: "Details Edited".into(),
            detail: "Updated via Inspector".into(),
        }
    }

    #[test]
    fn typing_and_dragging_coalesce_but_closing_flushes_immediately() {
        let mut s = default_starter_state();
        let mut edit = Edit::new(&s.anime_list[0]);
        let mut next = 10;
        let start = Instant::now();
        for i in 0..129 {
            let t = start + Duration::from_millis(i * 40);
            s.anime_list[0].notes.push('x');
            edit.changed(t);
            assert!(!edit.flush(&mut s, &mut next, t, false));
        }
        assert!(s.history.is_empty() && s.sync_queue.is_empty());
        let later = start + Duration::from_secs(7);
        assert!(edit.flush(&mut s, &mut next, later, false));
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.history[0].detail, "Notes changed");
        assert_eq!(s.sync_queue[0].notes, s.anime_list[0].notes);
        let first = s.sync_queue[0].id;
        s.anime_list[0].user_score = 78;
        edit.changed(later);
        assert!(edit.flush(&mut s, &mut next, later, true));
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.sync_queue.len(), 1);
        assert!(
            s.history[0].detail.contains("7.8") && s.history[0].detail.contains("Notes changed")
        );
        assert_ne!(s.sync_queue[0].id, first);
        assert_eq!(s.sync_queue[0].score, 78);
        assert!(!edit.flush(&mut s, &mut next, later, true));
        let mut another = Edit::new(&s.anime_list[0]);
        s.anime_list[0].user_score = 65;
        another.changed(later);
        assert!(another.flush(&mut s, &mut next, later, true));
        assert_eq!(s.history.len(), 2);
    }

    #[test]
    fn reverted_and_noop_edits_do_nothing() {
        let mut s = default_starter_state();
        let before = s.anime_list[0].clone();
        let mut edit = Edit::new(&before);
        let mut next = 1;
        let t = Instant::now();
        s.anime_list[0].notes.push('x');
        edit.changed(t);
        s.anime_list[0].notes.pop();
        edit.changed(t);
        assert!(!edit.flush(&mut s, &mut next, t, true));
        assert!(s.history.is_empty() && s.sync_queue.is_empty());
        assert_eq!(s.anime_list[0], before);
    }

    #[test]
    fn legacy_grouping_is_non_destructive_and_separates_real_activity() {
        let mut events: Vec<_> = (0..129).map(|i| legacy_event(1, i)).collect();
        events.push(legacy_event(1, 200));
        events.push(legacy_event(2, 201));
        events.push(HistoryEvent {
            action: "Episode Updated".into(),
            detail: "Episode 1 -> 2".into(),
            ..legacy_event(2, 202)
        });
        events.push(legacy_event(2, 203));
        let grouped = rows(&events, "", false);
        assert_eq!(grouped.len(), 5);
        assert_eq!(grouped[0].count, 129);
        assert_eq!(rows(&events, "Episode", false).len(), 1);
        assert_eq!(rows(&events, "TITLE 2", false).len(), 3);
        assert_eq!(rows(&events, "", true).len(), 133);
        assert_eq!(events.len(), 133);
    }

    #[test]
    fn only_the_exact_starter_pair_is_hidden() {
        let mut demo = vec![
            HistoryEvent {
                anime_title: "Frieren: Beyond Journey's End".into(),
                action: "Episode Updated".into(),
                detail: "Progress 23 -> 24".into(),
                ..legacy_event(154587, 0)
            },
            HistoryEvent {
                anime_title: "DAN DA DAN".into(),
                action: "Episode Updated".into(),
                detail: "Progress 8 -> 9".into(),
                ..legacy_event(171018, 0)
            },
        ];
        assert!(rows(&demo, "", false).is_empty());
        assert!(rows(&demo, "", true).iter().all(|r| r.sample));
        demo[1].timestamp += chrono::Duration::seconds(1);
        assert_eq!(rows(&demo, "", false).len(), 2);
    }

    #[test]
    fn queue_and_history_stay_bounded_during_long_runs() {
        let mut s = default_starter_state();
        let id = s.anime_list[0].id;
        let mut next = 10;
        for i in 0..10000 {
            s.anime_list[0].watched_episodes = i;
            record(&mut s, &mut next, id, "Episode Updated", "Test", false);
        }
        assert_eq!(s.history.len(), LIMIT);
        assert_eq!(s.sync_queue.len(), 1);
        assert_eq!(s.sync_queue[0].episode, 9999);
    }

    #[test]
    fn raw_log_paints_only_visible_rows() {
        let context = egui::Context::default();
        let palette = ThemePalette::from_preset(ThemePreset::ObsidianIndigo);
        let mut view = View {
            raw: true,
            ..Default::default()
        };
        let events: Vec<_> = (0..500).map(|i| legacy_event(i as u64, i)).collect();
        for _ in 0..32 {
            let frame = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        view.show(ui, &palette, &events);
                    });
                },
            );
            assert!(frame.shapes.len() < 180 && frame.shapes.len() > 20);
        }
    }

    #[test]
    #[ignore = "Read-only stress check using the saved history"]
    fn local_history_stress() {
        #[derive(Deserialize)]
        struct Log {
            history: Vec<HistoryEvent>,
        }
        let events = serde_json::from_slice::<Log>(&fs::read(state_file_path()).unwrap())
            .unwrap()
            .history;
        let context = egui::Context::default();
        let palette = ThemePalette::from_preset(ThemePreset::ObsidianIndigo);
        let mut view = View::default();
        let start = Instant::now();
        let mut peak = 0;
        for i in 0..5000 {
            view.raw = i % 100 >= 50;
            let frame = context.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1080.0, 620.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| view.show(ui, &palette, &events));
                },
            );
            peak = peak.max(frame.shapes.len());
        }
        println!(
            "{} records -> {} groups, 5000 frames in {:?}, peak {} shapes",
            events.len(),
            rows(&events, "", false).len(),
            start.elapsed(),
            peak
        );
        assert!(peak < 200);
    }
}

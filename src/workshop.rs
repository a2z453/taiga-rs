use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Boards {
    folders: BTreeMap<String, BTreeSet<u64>>,
    tiers: BTreeMap<u64, usize>,
    metadata: BTreeMap<u64, Media>,
    updated: i64,
}
#[derive(Default, Serialize, Deserialize)]
struct Media {
    title: String,
    year: i64,
    edges: Vec<(String, u64, String)>,
    next: Option<(i64, u64)>,
}
#[derive(Default)]
pub(super) struct Workshop {
    pub(super) tab: usize,
    boards: Boards,
    filename: String,
    folder: String,
    new_name: String,
    query: String,
    selected: Option<u64>,
    pending: Option<Receiver<Result<BTreeMap<u64, Media>, String>>>,
    error: String,
    blocked: bool,
    dirty: bool,
}
fn title(m: &Value) -> String {
    m["title"]["english"]
        .as_str()
        .or_else(|| m["title"]["romaji"].as_str())
        .unwrap_or("Unknown")
        .to_string()
}
fn fetch(ids: Vec<u64>) -> Result<BTreeMap<u64, Media>, String> {
    let mut map = BTreeMap::new();
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    for (i, chunk) in ids.chunks(30).enumerate() {
        if i != 0 {
            thread::sleep(Duration::from_millis(2200));
        }
        let result:Value=client.post("https://graphql.anilist.co").json(&json!({
 "query":r#"query($ids:[Int]){Page(perPage:30){media(type:ANIME,id_in:$ids){id title{english romaji} startDate{year} nextAiringEpisode{episode airingAt} relations{edges{relationType node{id type title{english romaji}}}}}}}"#,
 "variables":{"ids":chunk}
 })).send().and_then(|r|r.error_for_status()).and_then(|r|r.json()).map_err(|e|format!("AniList request failed. {e}"))?;
        for m in result["data"]["Page"]["media"]
            .as_array()
            .ok_or("AniList didn't return media. Try refreshing later.")?
        {
            let Some(id) = m["id"].as_u64() else { continue };
            let mut media = Media {
                title: title(m),
                year: m["startDate"]["year"].as_i64().unwrap_or(0),
                ..Default::default()
            };
            let n = &m["nextAiringEpisode"];
            media.next = n["airingAt"].as_i64().zip(n["episode"].as_u64());
            for e in m["relations"]["edges"].as_array().into_iter().flatten() {
                let rel = e["relationType"].as_str().unwrap_or("");
                let node = &e["node"];
                if node["type"] == "ANIME"
                    && matches!(
                        rel,
                        "PREQUEL"
                            | "SEQUEL"
                            | "SIDE_STORY"
                            | "PARENT"
                            | "SPIN_OFF"
                            | "SUMMARY"
                            | "ALTERNATIVE"
                            | "CONTAINS"
                            | "COMPILATION"
                    )
                {
                    if let Some(other) = node["id"].as_u64() {
                        media
                            .edges
                            .push((rel.replace('_', " "), other, title(node)));
                    }
                }
            }
            map.insert(id, media);
        }
    }
    Ok(map)
}
struct Poster(u64);
impl Workshop {
    pub(super) fn complete_series(&self, s: &PersistedState) -> bool {
        let done: HashSet<_> = s
            .anime_list
            .iter()
            .filter(|a| a.list_status == ListStatus::Completed)
            .filter_map(|a| a.anilist_id)
            .collect();
        let mut seen = HashSet::new();
        for root in &done {
            let mut stack = vec![*root];
            let mut size = 0;
            let mut complete = true;
            while let Some(id) = stack.pop() {
                if !seen.insert(id) {
                    continue;
                }
                size += 1;
                let Some(entry) = self.boards.metadata.get(&id) else {
                    complete = false;
                    continue;
                };
                if !done.contains(&id) {
                    complete = false;
                }
                for (kind, next, _) in &entry.edges {
                    if matches!(
                        kind.as_str(),
                        "PREQUEL" | "SEQUEL" | "SIDE STORY" | "PARENT" | "SPIN OFF"
                    ) {
                        stack.push(*next);
                    }
                }
            }
            if complete && size >= 2 {
                return true;
            }
        }
        false
    }
    pub(super) fn load(&mut self, s: &PersistedState) {
        let key = format!(
            "library-tools-{}.json",
            s.library_owner
                .trim()
                .to_lowercase()
                .bytes()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        if self.filename != key {
            *self = Self {
                filename: key,
                tab: self.tab,
                ..Default::default()
            };
            match fs::read(data_dir_path().join(&self.filename)) {
                Ok(bytes) => match serde_json::from_slice(&bytes) {
                    Ok(b) => self.boards = b,
                    Err(_) => self.blocked = true,
                },
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => self.blocked = true,
                _ => {}
            }
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        s: &PersistedState,
        p: &ThemePalette,
        actions: &mut Vec<UiAction>,
    ) {
        self.load(s);
        design::heading(ui,p,"Library tools");
        ui.horizontal_wrapped(|ui| {
            if ui.button("‹ Anime List").clicked() {
                self.tab = 0;
            }
            for (i, name) in ["Collections", "Tier list", "Franchises", "Airing calendar"]
                .iter()
                .enumerate()
            {
                if design::tab(ui,p,name,self.tab==i+1){self.tab=i+1;}
            }
        });
        ui.separator();
        if self.blocked {
            ui.label("Could not load library tools. The original file has been preserved.");
            return;
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(m)) => {
                    self.boards.metadata = m;
                    self.boards.updated = Utc::now().timestamp();
                    self.dirty = true;
                    self.pending = None;
                }
                Ok(Err(e)) => {
                    self.error = e;
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = "Refresh stopped.".into();
                    self.pending = None;
                }
                _ => {}
            }
        }
        if self.tab >= 3 {
            ui.horizontal_wrapped(|ui|{
 if self.pending.is_some(){ui.spinner();ui.label("Checking schedules and series links…");}
 else if ui.button("Refresh from AniList").on_hover_text("Look up anime IDs from this library. No ratings or notes are sent.").clicked(){
 let ids:Vec<_>=s.anime_list.iter().filter_map(|a|a.anilist_id).collect();
 if ids.is_empty(){self.error="Sync an AniList library first.".into();}else{
 let(tx,rx)=mpsc::channel();self.pending=Some(rx);self.error.clear();
 thread::spawn(move||{let _=tx.send(fetch(ids));});
 }
 }
 if self.boards.updated>0{if let Some(dt)=DateTime::from_timestamp(self.boards.updated,0){ui.small(format!("Updated {}   ·   {} titles",dt.with_timezone(&Local).format("%b %d, %H:%M"),self.boards.metadata.len()));}}
 else{ui.label("Refresh once to load relations and the next scheduled episode for your library.");}
 });
        }
        if !self.error.is_empty() {
            ui.colored_label(p.warning, &self.error);
        }
        if self.tab != 4 {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Find a title…")
                    .desired_width(320.),
            );
        }
        ui.add_space(5.);
        let q = self.query.trim().to_lowercase();
        let rows: Vec<_> = s
            .anime_list
            .iter()
            .filter(|a| {
                q.is_empty()
                    || a.all_searchable_titles()
                        .iter()
                        .any(|t| t.to_lowercase().contains(&q))
            })
            .collect();
        let lang = s.settings.title_language;
        match self.tab {
            1 => {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_name)
                            .hint_text("Collection name")
                            .char_limit(48),
                    );
                    if ui
                        .add_enabled(
                            !self.new_name.trim().is_empty(),
                            egui::Button::new("Create"),
                        )
                        .clicked()
                    {
                        self.folder = self.new_name.trim().to_string();
                        self.boards.folders.entry(self.folder.clone()).or_default();
                        self.new_name.clear();
                        self.dirty = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (name, items) in &self.boards.folders {
                        ui.selectable_value(
                            &mut self.folder,
                            name.clone(),
                            format!("{name}   {}", items.len()),
                        );
                    }
                });
                if let Some(items) = self.boards.folders.get_mut(&self.folder) {
                    ui.small("Local collection   ·   Select titles below to add or remove them. Click a cover for details.");
                    ScrollArea::vertical().id_salt(("collections",&self.folder,&self.query)).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for a in s.anime_list.iter().filter(|a| items.contains(&a.id)) {
                                let label = a.display_title(lang);
                                let r =
                                    paint_poster(ui, Vec2::new(84., 120.), &a.cover_url, label, p);
                                if ui
                                    .interact(r, ui.id().with(a.id), Sense::click())
                                    .on_hover_text(label)
                                    .clicked()
                                {
                                    actions.push(UiAction::OpenInspector(a.id));
                                }
                            }
                        });
                        ui.separator();
                        for a in &rows {
                            let mut checked = items.contains(&a.id);
                            if ui.checkbox(&mut checked, a.display_title(lang)).changed() {
                                if checked {
                                    items.insert(a.id);
                                } else {
                                    items.remove(&a.id);
                                }
                                self.dirty = true;
                            }
                        }
                    });
                } else {
                    ui.label("Create or select a collection to organize your list.");
                }
            }
            2 => {
                ui.label("Drag a cover onto a rank or right-click to move it.");
                let labels = ["S", "A", "B", "C", "D", "F", "Unranked"];
                let colors = [
                    p.danger,
                    p.warning,
                    p.success,
                    p.info,
                    p.accent,
                    p.accent_secondary,
                    p.text_secondary,
                ];
                let mut change = None;
                let compact=ui.available_height()<620.;
                let side=if compact{42.}else{68.};
                ScrollArea::vertical().id_salt("tiers").show(ui, |ui| {
                    for (i, label) in labels.iter().enumerate() {
                        let frame = Frame::new()
                            .fill(p.bg_surface)
                            .corner_radius(10)
                            .inner_margin(6);
                        let zone = ui.dnd_drop_zone::<Poster, ()>(frame, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.set_min_height(side);
                            let width=(side*0.72).round();
                            let gap=ui.spacing().item_spacing.x;
                            let cols=((ui.available_width()-78.)/(width+gap)).floor().max(1.) as usize;
                            let members:Vec<_>=rows.iter().filter(|a|self.boards.tiers.get(&a.id).copied().unwrap_or(6)==i).collect();
                            ui.horizontal_top(|ui|{
                                let (r,_)=ui.allocate_exact_size(Vec2::new(78.,side),Sense::hover());
                                ui.painter().rect_filled(r,7,colors[i].gamma_multiply(0.15));
                                ui.painter().text(r.center(),Align2::CENTER_CENTER,*label,FontId::proportional(if i==6{13.}else{24.}),colors[i]);
                                ui.vertical(|ui|{
                                    if members.is_empty(){
                                        ui.add_space((side-18.)*0.5);
                                        ui.colored_label(p.text_secondary, if i==6{"No unranked matches"}else{"Drop a cover here"});
                                    }
                                    for group in members.chunks(cols){
                                        ui.horizontal_top(|ui|{
                                            for a in group{
                                                let title=a.display_title(lang);
                                                let key=ui.make_persistent_id(("tier",a.id));
                                                let card=ui.dnd_drag_source(key,Poster(a.id),|ui|{
                                                    let r=paint_poster(ui,Vec2::new(width,side),&a.cover_url,title,p);
                                                    if width<45. && ui.is_rect_visible(r){
                                                        ui.painter().rect_filled(Rect::from_min_size(r.left_bottom()-Vec2::new(0.,15.),Vec2::new(width,15.)),3,Color32::from_black_alpha(154));
                                                        ui.painter().text(r.center_bottom()-Vec2::new(0.,8.),Align2::CENTER_CENTER,title.split_whitespace().filter_map(|w|w.chars().next()).take(2).collect::<String>(),FontId::proportional(11.),Color32::WHITE);
                                                    }
                                                });
                                                ui.interact(card.response.rect,key.with("menu"),Sense::click()).on_hover_text(title).on_hover_cursor(egui::CursorIcon::Grab).context_menu(|ui|{
                                                    for (to,n) in labels.iter().enumerate(){
                                                        if ui.button(*n).clicked(){change=Some((a.id,to));ui.close_menu();}
                                                    }
                                                });
                                            }
                                        });
                                    }
                                });
                            });
                        });
                        if let Some(item) = zone.1 {
                            change = Some((item.0, i));
                        }
                    }
                    if egui::DragAndDrop::has_payload_of_type::<Poster>(ui.ctx()) {
                        if let Some(pos) = ui.ctx().pointer_interact_pos() {
                            let clip = ui.clip_rect();
                            let dy = if pos.y < clip.top() + 48. {
                                12.
                            } else if pos.y > clip.bottom() - 48. {
                                -12.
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
                });
                if let Some((id, to)) = change {
                    self.boards.tiers.insert(id, to);
                    self.dirty = true;
                }
            }
            3 => self.franchises(ui, &rows, s, p, actions),
            4 => {
                let now = Utc::now().timestamp();
                let mut events: Vec<_> = s
                    .anime_list
                    .iter()
                    .filter_map(|a| {
                        let (t, ep) = self.boards.metadata.get(&a.anilist_id?)?.next?;
                        (t >= now && a.list_status != ListStatus::Dropped).then_some((t, ep, a))
                    })
                    .collect();
                events.sort_by_key(|e| e.0);
                ui.small("Local time    ·    Next broadcast for each title    ·    Dropped titles hidden");
                if events.is_empty() {
                    ui.label("No upcoming episodes in the current snapshot.");
                }
                ScrollArea::vertical().id_salt("schedule").show(ui, |ui| {
                    let mut last = String::new();
                    for (t, ep, a) in events {
                        let Some(dt) =
                            DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&Local))
                        else {
                            continue;
                        };
                        let day = dt.format("%A   /   %B %d").to_string();
                        if day != last {
                            ui.add_space(10.);
                            ui.heading(&day);
                            last = day;
                        }
                        ui.horizontal(|ui| {
                            ui.colored_label(p.accent, dt.format("%H:%M").to_string());
                            paint_poster(
                                ui,
                                Vec2::new(40., 56.),
                                &a.cover_url,
                                a.display_title(lang),
                                p,
                            );
                            let title=a.display_title(lang);
                            if ui.add_sized([ (ui.available_width()-175.).max(96.),24.],egui::Label::new(RichText::new(title).color(p.text_primary).strong()).truncate().sense(Sense::click())).on_hover_text(title).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                actions.push(UiAction::OpenInspector(a.id));
                            }
                            ui.label(format!(
                                "E{ep}   ·   in {}h {}m",
                                (t - now) / 3600,
                                (t - now) / 60 % 60
                            ));
                        });
                    }
                });
            }
            _ => {}
        }
        if self.dirty {
            match profile::write(&self.filename, &self.boards) {
                Ok(()) => {
                    self.dirty = false;
                    self.error.clear();
                }
                Err(e) => {
                    self.error = e;
                    self.dirty = false;
                }
            }
        }
    }

    fn franchises(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[&AnimeEntry],
        s: &PersistedState,
        p: &ThemePalette,
        actions: &mut Vec<UiAction>,
    ) {
        let map = &self.boards.metadata;
        let mut links: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        for (&id, m) in map {
            for (_, other, _) in &m.edges {
                links.entry(id).or_default().insert(*other);
                links.entry(*other).or_default().insert(id);
            }
        }
        let mut visited = HashSet::new();
        ui.small("Select a title to explore AniList links. Groups are sorted by release year. Alternate versions are optional.");
        ScrollArea::vertical().id_salt("series").show(ui, |ui| {
            for a in rows {
                let Some(id) = a.anilist_id else { continue };
                if !links.contains_key(&id) || visited.contains(&id) {
                    continue;
                }
                let mut todo = vec![id];
                let mut group = Vec::new();
                while let Some(node) = todo.pop() {
                    if visited.insert(node) {
                        if map.contains_key(&node) {
                            group.push(node);
                        }
                        if let Some(ns) = links.get(&node) {
                            todo.extend(ns.iter().copied());
                        }
                    }
                }
                if group.is_empty(){continue;}
                group.sort_by_key(|n| (map[n].year, *n));
                let chosen = self
                    .selected
                    .filter(|v| group.contains(v))
                    .unwrap_or(if self.query.trim().is_empty(){group[0]}else{id});
                Frame::new()
                    .fill(p.bg_surface)
                    .inner_margin(12)
                    .corner_radius(12)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.strong(format!(
                            "{}   ·   {} in library",
                            map[&group[0]].title,
                            group.len()
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for (i, &n) in group.iter().enumerate() {
                                if i > 0 {
                                    ui.label("→");
                                }
                                let m = &map[&n];
                                if ui
                                    .selectable_label(
                                        n == chosen,
                                        format!("{}   {}", m.year, truncate_str(&m.title, 38)),
                                    )
                                    .clicked()
                                {
                                    self.selected = Some(n);
                                }
                            }
                        });
                        let m = &map[&chosen];
                        ui.horizontal_wrapped(|ui| {
                            if let Some(a) =
                                s.anime_list.iter().find(|a| a.anilist_id == Some(chosen))
                            {
                                paint_poster(ui, Vec2::new(64., 92.), &a.cover_url, &m.title, p);
                                if ui.button("Details").clicked() {
                                    actions.push(UiAction::OpenInspector(a.id));
                                }
                            }
                            ui.vertical(|ui| {
                                for (relation, n, title) in &m.edges {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(
                                            p.accent,
                                            match relation.as_str() {
                                                "PREQUEL" => "←  Watch before",
                                                "SEQUEL" => "→  Watch after",
                                                other => other,
                                            },
                                        );
                                        if map.contains_key(n) {
                                            if ui.link(title).clicked() {
                                                self.selected = Some(*n);
                                            }
                                        } else {
                                            ui.hyperlink_to(
                                                title,
                                                format!("https://anilist.co/anime/{n}"),
                                            );
                                        }
                                    });
                                }
                            });
                        });
                    });
                ui.add_space(8.);
            }
            if visited.is_empty() {
                ui.label("No linked series found for these titles.");
            }
        });
    }
}

// Local milestones are first observed, never backdated to a guessed watch date.
use chrono::{NaiveDate, Timelike};
#[derive(Default)]
struct Log {
    days: BTreeMap<NaiveDate, u64>,
    dropped: HashSet<u64>,
    best: u64,
    binge: u64,
    streak: u64,
    night: bool,
}
impl Log {
    fn read(s: &PersistedState) -> Self {
        let mut l = Self::default();
        let mut events = s.history.as_slice();
        if events.len() >= 2 && history::demo_pair(&events[events.len() - 2..]) {
            events = &events[..events.len() - 2];
        }
        let mut previous = None;
        let mut run = 0;
        for e in events.iter().rev() {
            if e.detail.contains("Dropped") {
                l.dropped.insert(e.anime_id);
            }
            for part in e.detail.split('·').flat_map(|x| x.split(", ")) {
                let part = part.trim();
                let Some(pair) = ["Episode ", "Ep ", "Progress "]
                    .iter()
                    .find_map(|p| part.strip_prefix(p))
                else {
                    continue;
                };
                let Some((a, b)) = pair.split_once(" -> ").or_else(|| pair.split_once(" → "))
                else {
                    continue;
                };
                let (Ok(a), Ok(b)) = (
                    a.parse::<u32>(),
                    b.split_whitespace().next().unwrap_or("").parse::<u32>(),
                ) else {
                    continue;
                };
                if b <= a {
                    continue;
                }
                let t = e.timestamp.with_timezone(&Local);
                let n = l.days.entry(t.date_naive()).or_default();
                *n += u64::from(b - a);
                l.best = l.best.max(*n);
                l.night |= t.hour() == 4;
                if b - a == 1 {
                    let now = t.timestamp();
                    run = if previous.is_some_and(|prev: i64| (0..3600).contains(&(now - prev))) {
                        run + 1
                    } else {
                        1
                    };
                    l.binge = l.binge.max(run);
                    previous = Some(now);
                }
                break;
            }
        }
        let mut n = 0;
        for day in l.days.keys() {
            n = if day.pred_opt().is_some_and(|d| l.days.contains_key(&d)) {
                n + 1
            } else {
                1
            };
            l.streak = l.streak.max(n);
        }
        l
    }
}
fn rarity(a: &Award) -> (&'static str, u64) {
    match a.id {
        "final-boss" | "beyond" | "duality" | "lead" => ("Mythic", 500),
        "supernova" | "hall-of-fame" | "regrets" | "romantic" | "isekai" | "eras"
        | "hyperdrive" => ("Legendary", 250),
        "century-club" | "1000-episodes" | "jury-duty" | "gl" | "bl" | "week" | "grass"
        | "one-more" | "damage" => ("Epic", 125),
        _ if a.group == 7 || a.goal >= 10 => ("Rare", 60),
        _ => ("Common", 25),
    }
}
fn rarity_color(a: &Award, p: &ThemePalette) -> Color32 {
    match rarity(a).1 {
        500 => p.profile_ink(Color32::from_rgb(255, 105, 158)),
        250 => p.profile_ink(Color32::from_rgb(250, 177, 55)),
        125 => p.profile_ink(Color32::from_rgb(180, 124, 255)),
        60 => p.profile_ink(Color32::from_rgb(66, 170, 255)),
        _ => p.text_secondary,
    }
}
#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(default)]
struct Record {
    unlocked: BTreeMap<String, String>,
    challenges: BTreeMap<String, u64>,
    best: u64,
    initialized: bool,
    muted: bool,
    openings: BTreeSet<(u64, u32)>,
}
#[derive(Default)]
pub(super) struct Progress {
    record: Record,
    file: String,
    awards: Vec<Award>,
    quests: Vec<(String, String, u64, u64, u64)>,
    xp: u64,
    last: Option<Instant>,
    visible: bool,
    tab: usize,
    error: String,
    dirty: bool,
    blocked: bool,
}
impl Progress {
    pub(super) fn open(&mut self) {
        self.visible = true;
    }
    pub(super) fn level(&self) -> u64 {
        self.xp / 500 % 100 + 1
    }
    pub(super) fn prestige(&self) -> u64 {
        self.xp / 50000
    }
    pub(super) fn unlocked(&self, id: &str) -> bool {
        self.record.unlocked.contains_key(id)
    }
    pub(super) fn titles(&self) -> Vec<(&'static str, bool)> {
        self.awards
            .iter()
            .filter(|a| a.group != 7 || a.earned())
            .map(|a| (a.name, a.earned()))
            .collect()
    }
    pub(super) fn opening(&mut self, id: u64, ep: u32) {
        if self.record.openings.len() < 100 && self.record.openings.insert((id, ep)) {
            self.dirty = true;
            self.last = None;
        }
    }
    pub(super) fn tick(
        &mut self,
        s: &PersistedState,
        tools: &workshop::Workshop,
    ) -> Option<String> {
        if self
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return None;
        }
        self.last = Some(Instant::now());
        let user = s.library_owner.trim().to_lowercase();
        let file = format!(
            "progress-{}.json",
            user.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        );
        if self.file != file {
            *self = Self {
                file,
                last: self.last,
                ..Self::default()
            };
            match fs::read(data_dir_path().join(&self.file)) {
                Ok(bytes) => match serde_json::from_slice(&bytes) {
                    Ok(r) => self.record = r,
                    Err(_) => {
                        self.error = "Could not read progress. Original file preserved.".into();
                        self.blocked = true;
                    }
                },
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    self.error = e.to_string();
                    self.blocked = true;
                }
                _ => {}
            }
        }
        if s.demo_library || s.anime_list.is_empty() {
            self.awards.clear();
            return None;
        }
        let old = self.record.clone();
        let log = Log::read(s);
        let today = Local::now().date_naive();
        let iso = today.iso_week();
        let quarter = today.month0() / 3;
        let mut sum = [0u64; 4];
        for (day, count) in &log.days {
            if *day > today {
                continue;
            }
            if *day == today {
                sum[0] += count;
            }
            if day.iso_week() == iso {
                sum[1] += count;
            }
            if day.year() == today.year() {
                if day.month() == today.month() {
                    sum[2] += count;
                }
                if day.month0() / 3 == quarter {
                    sum[3] += count;
                }
            }
        }
        self.quests = vec![
            ("Daily".into(), today.to_string(), sum[0], 3, 30),
            (
                "Weekly".into(),
                format!("{}-W{:02}", iso.year(), iso.week()),
                sum[1],
                15,
                100,
            ),
            (
                "Monthly".into(),
                today.format("%Y-%m").to_string(),
                sum[2],
                50,
                250,
            ),
            (
                ["Winter", "Spring", "Summer", "Fall"][quarter as usize].into(),
                format!("{}-Q{}", today.year(), quarter + 1),
                sum[3],
                150,
                600,
            ),
        ];
        let mut notifications = Vec::new();
        for (name, key, n, goal, reward) in &self.quests {
            if n >= goal
                && self
                    .record
                    .challenges
                    .insert(key.clone(), *reward)
                    .is_none()
            {
                notifications.push(format!("{name} challenge  +{reward} XP"));
            }
        }
        let base = s
            .anime_list
            .iter()
            .map(|a| {
                u64::from(a.watched_episodes) * 5
                    + 25 * u64::from(a.list_status == ListStatus::Completed)
            })
            .sum();
        self.record.best = self.record.best.max(base);
        self.xp = self.record.best + self.record.challenges.values().sum::<u64>();
        self.awards = catalog(&s.anime_list, &log);
        self.awards.push(Award {
            id: "op",
            name: "Opening enjoyer",
            icon: icon!("headphones"),
            group: 6,
            count: self.record.openings.len() as u64,
            goal: 100,
            description: "Watch 100 marked openings without skipping.",
        });
        self.awards.push(Award {
            id: "franchise",
            name: "The completionist",
            icon: icon!("library"),
            group: 3,
            count: u64::from(tools.complete_series(s)),
            goal: 1,
            description: "Finish a linked series. Refresh Franchises to check.",
        });
        self.awards.push(Award {
            id: "lead",
            name: "Main character",
            icon: icon!("crown"),
            group: 0,
            count: 0,
            goal: 100,
            description: "Reach level 100.",
        });
        for a in &mut self.awards {
            if a.id == "lead" {
                a.count = self.xp / 500 + 1;
            }
            if a.earned() && !self.record.unlocked.contains_key(a.id) {
                let date = if old.initialized {
                    Local::now().format("%Y-%m-%d %H:%M").to_string()
                } else {
                    String::new()
                };
                self.record.unlocked.insert(a.id.into(), date);
                notifications.push(format!("{}  +{} XP", a.name, rarity(a).1));
            }
            if self.record.unlocked.contains_key(a.id) {
                a.count = a.count.max(a.goal);
                self.xp += rarity(a).1;
            } else if a.group == 7 {
                a.name = "Secret achievement";
                a.description = "Keep exploring to reveal this goal.";
                a.icon = icon!("lock-keyhole");
                a.count = 0;
                a.goal = 1;
            }
        }
        self.record.initialized = true;
        if !self.blocked && (old != self.record || self.dirty) {
            match write(&self.file, &self.record) {
                Ok(()) => {
                    self.error.clear();
                    self.dirty = false;
                }
                Err(e) => {
                    self.error = e;
                    self.dirty = true;
                }
            }
        }
        if !old.initialized || notifications.is_empty() {
            return None;
        }
        if !self.record.muted {
            std::thread::spawn(|| {
                use rodio::Source;
                if let Ok((_stream, h)) = rodio::OutputStream::try_default() {
                    if let Ok(sink) = rodio::Sink::try_new(&h) {
                        sink.append(
                            rodio::source::SineWave::new(880.)
                                .take_duration(Duration::from_millis(125))
                                .amplify(0.045)
                                .fade_in(Duration::from_millis(6)),
                        );
                        sink.sleep_until_end();
                    }
                }
            });
        }
        Some(if notifications.len() == 1 {
            format!("Unlocked  ·  {}", notifications[0])
        } else {
            format!(
                "{} new rewards  ·  Open Profile → Progress",
                notifications.len()
            )
        })
    }

    pub(super) fn window(&mut self, ctx: &egui::Context, s: &PersistedState, p: &ThemePalette) {
        if !self.visible {
            return;
        }
        let modal = egui::Modal::new(egui::Id::new("progress_hub")).frame(Frame::new().fill(p.bg_surface).corner_radius(16).inner_margin(18).stroke(Stroke::new(1_f32,p.border_subtle)))
            .show(ctx, |ui| self.body(ui, ctx, s, p));
        if modal.should_close() {
            self.visible = false;
        }
    }
    fn body(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        s: &PersistedState,
        p: &ThemePalette,
    ) {
        ui.set_width((ctx.screen_rect().width() - 70.).min(730.));
        ui.horizontal(|ui| {
            ui.heading("Trophy cabinet");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    self.visible = false;
                }
                if ui
                    .checkbox(&mut self.record.muted, "Mute unlocks")
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });
        if !self.error.is_empty() {
            ui.colored_label(p.warning, &self.error);
        }
        if self.awards.is_empty() {
            ui.label("Sync a personal library to begin.");
            return;
        }
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Level {}", self.level()))
                    .size(25.)
                    .strong()
                    .color(p.accent),
            );
            ui.strong(format!(
                "Prestige {}    ·    {} XP",
                self.prestige(),
                self.xp
            ));
            ui.label(format!(
                "{} / {} trophies",
                self.record.unlocked.len(),
                self.awards.len()
            ));
        });
        ui.add(
            egui::ProgressBar::new((self.xp % 500) as f32 / 500.)
                .text(format!("{} XP to next level", 500 - self.xp % 500)),
        );
        ui.small("5 XP per episode and 25 per finish at your library peak, plus rewards. Prestige advances every 100 levels.");
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["Collections", "Challenges", "Genres", "Studios", "Timeline"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, *n);
            }
        });
        ui.separator();
        ScrollArea::vertical().id_salt(("progress_tab",self.tab)).max_height((ctx.screen_rect().height()-275.).clamp(160.,520.)).auto_shrink([false,false]).show(ui,|ui|{
 match self.tab{
 0=>{
 ui.small("Every earned badge unlocks its title. Equip it in the profile editor.");
 for (i,name) in GROUPS.iter().enumerate(){
 let all:Vec<_>=self.awards.iter().filter(|a|a.group==i).collect();
 let earned=all.iter().filter(|a|a.earned()).count();
 ui.add_space(8.);
 ui.strong(format!("{name}    {earned} / {}",all.len()));
 ui.horizontal_wrapped(|ui|{
 for a in all{
 let (r,response)=ui.allocate_exact_size(Vec2::splat(58.),Sense::hover());
 medallion(ui,r.center(),a,p);
 let (tier,xp)=rarity(a);
 response.on_hover_ui(|ui|{ui.strong(a.name);ui.colored_label(rarity_color(a,p),format!("{tier}   ·   {xp} XP"));ui.label(a.description);});
 }
 });}
 ui.small("Tag milestones use AniList data from your next sync.");
 }
 1=>{
 ui.label("Episode increases in local history count automatically. Weeks start on Monday.");
 for (name,key,n,goal,reward) in &self.quests{
 let done=self.record.challenges.contains_key(key);
 ui.add_space(12.);
 ui.horizontal_wrapped(|ui|{ui.strong(format!("{name}   ·   {key}"));ui.colored_label(if done{p.success}else{p.text_secondary},format!("{} {reward} XP",if done{"Earned"}else{"+"}));});
 ui.add(egui::ProgressBar::new(if done{1.}else{*n as f32/ *goal as f32}).text(format!("{} / {goal} episodes",if done{*goal}else{*n})));
 }
 ui.add_space(12.);
 ui.label(format!("{} challenges completed  ·  {} lifetime bonus XP",self.record.challenges.len(),self.record.challenges.values().sum::<u64>()));
 }
 2|3=>{
 ui.label("One mastery level every five completed anime.");
 let mut counts=BTreeMap::new();
 for a in s.anime_list.iter().filter(|a|a.list_status==ListStatus::Completed){
 for name in if self.tab==2{&a.genres}else{&a.studios}{
 if !name.trim().is_empty(){*counts.entry(name).or_insert(0usize)+=1;}
 }}
 let mut sorted:Vec<_>=counts.into_iter().collect();
 sorted.sort_by_key(|(_,n)|std::cmp::Reverse(*n));
 for (name,n) in sorted{ui.add_space(6.);ui.strong(format!("{name}   ·   Lv {}   ·   {n} finished",n/5));ui.add(egui::ProgressBar::new((n%5)as f32/5.).desired_height(5.));}
 }
 _=>{
 ui.small("Dates show when TaigaRS first recorded each unlock.");
 let mut entries:Vec<_>=self.awards.iter().filter_map(|a|Some((self.record.unlocked.get(a.id)?,a))).collect();
 entries.sort_by(|a,b|b.0.cmp(a.0));
 for (time,a) in entries{ui.horizontal(|ui|{
 let (r,_)=ui.allocate_exact_size(Vec2::splat(36.),Sense::hover());a.icon.draw(ui,r.center(),22.,rarity_color(a,p));
 ui.label(if time.is_empty(){"Previously earned"}else{time.as_str()});
 ui.strong(a.name);ui.colored_label(rarity_color(a,p),format!("{}  +{} XP",rarity(a).0,rarity(a).1));});}
 }
 }
 });
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;
    #[test]
    fn all_groups_and_themes() {
        let state = default_starter_state();
        let awards = catalog(&state.anime_list, &Log::default());
        let mut seen = HashSet::new();
        for a in &awards {
            assert!(seen.insert(a.id));
            assert!(a.group < GROUPS.len());
            for preset in ThemePreset::all() {
                let _ = a.color(&ThemePalette::from_preset(preset));
            }
        }
        assert!(highlights(&awards, false).len() <= LIMIT);
        assert!(highlights(&awards, true).iter().all(|a| a.earned()));
    }
    #[test]
    fn no_duplicate_rewards() {
        let mut s = default_starter_state();
        s.demo_library = false;
        s.settings.anilist_username.clear();
        s.history = vec![HistoryEvent {
            timestamp: Utc::now(),
            anime_id: 1,
            anime_title: "Test".into(),
            action: "Progress".into(),
            detail: "Episode 1 -> 4".into(),
        }];
        let mut p = Progress {
            file: "progress-.json".into(),
            blocked: true,
            ..Default::default()
        };
        assert_eq!(p.tick(&s, &workshop::Workshop::default()), None);
        assert_eq!(p.quests[0].2, 3);
        let xp = p.xp;
        p.last = None;
        assert_eq!(p.tick(&s, &workshop::Workshop::default()), None);
        assert_eq!(xp, p.xp);
        assert!(p
            .awards
            .iter()
            .filter(|a| a.group == 7 && !a.earned())
            .all(|a| a.name == "Secret achievement"));
    }
    #[test]
    fn render_trophy_tabs_and_profile_editors() {
        let mut s = default_starter_state();
        s.demo_library = false;
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut progress = Progress {
            file: "progress-.json".into(),
            blocked: true,
            ..Default::default()
        };
        progress.tick(&s, &workshop::Workshop::default());
        assert_eq!(progress.awards.len(), 70);
        let mut v = Profile::default();
        for preset in [ThemePreset::ObsidianIndigo, ThemePreset::NordicLight] {
            let p = ThemePalette::from_preset(preset);
            for mut tab in 0..10 {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if tab < 5 {
                            progress.tab = tab;
                            progress.body(ui, ctx, &s, &p);
                        } else {
                            editor::edit(
                                ui,
                                &mut v,
                                &s,
                                &p,
                                &mut tab,
                                &mut String::new(),
                                &progress,
                            );
                        }
                    });
                });
            }
        }
    }
    #[test]
    fn drag_drop() {
        let mut ids = vec![];
        for c in "abcdef".chars() {
            place_badge(&mut ids, c.to_string(), LIMIT);
        }
        place_badge(&mut ids, "g".into(), 2);
        place_badge(&mut ids, "f".into(), 1);
        assert_eq!(ids.concat(), "afbgde");
        place_badge(&mut ids, "a".into(), 5);
        place_badge(&mut ids, "z".into(), 6);
        assert_eq!(ids.concat(), "fbgdea");
    }
}

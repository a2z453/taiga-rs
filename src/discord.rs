//! Desktop Rich Presence. Only catalog metadata crosses Discord's local IPC.
use super::*;
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde_json::{json, Value};

pub(super) const APP_ID: &str = "1585502896215167111";

#[derive(Clone, PartialEq)]
pub(super) struct Playback {
    pub title: String,
    pub episode: Option<u32>,
    pub anilist: Option<u64>,
    pub cover: String,
    pub paused: bool,
    pub start: i64,
    pub end: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Options {
    cover: bool,
    anilist_link: bool,
    hide_paused: bool,
    quick_only: bool,
    hidden: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            cover: true,
            anilist_link: true,
            hide_paused: false,
            quick_only: false,
            hidden: String::new(),
        }
    }
}
impl Options {
    fn blocked(&self, playback: &Playback, entry: Option<&AnimeEntry>) -> bool {
        if self.hide_paused && playback.paused {
            return true;
        }
        if self.hidden.trim().is_empty() {
            return false;
        }
        let mut names = vec![playback.title.to_lowercase()];
        if let Some(a) = entry {
            names.extend(a.all_searchable_titles().iter().map(|s| s.to_lowercase()));
        }
        self.hidden
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|s| {
                let needle = s.to_lowercase();
                names.iter().any(|n| n.contains(&needle))
            })
    }
}
// Keep cover URLs on the AniList CDN. Never publish local paths or tokens.
fn public_cover(url: &str) -> Option<&str> {
    let clean = url.split(['?', '#']).next()?;
    let (host, path) = clean.strip_prefix("https://")?.split_once('/')?;
    let shard = host.strip_suffix(".anilist.co")?.strip_prefix('s')?;
    (shard.len() <= 2
        && shard.bytes().all(|n| n.is_ascii_digit())
        && !path.is_empty()
        && !clean.contains(char::is_whitespace))
    .then_some(clean)
}
impl Playback {
    fn activity(&self, settings: &AppSettings, entry: Option<&AnimeEntry>) -> Value {
        let mut title = self.title.split_whitespace().collect::<Vec<_>>().join(" ");
        while title.len() > 124 {
            title.pop();
        }
        if title.chars().count() < 2 {
            title = format!("Anime · {title}");
        }
        let mut a = json!({"type":3,"details":title,"status_display_type":2});
        let mut state = Vec::new();
        if settings.discord_show_episode {
            if let Some(ep) = self.episode {
                if let Some(total) = entry
                    .map(|a| a.total_episodes)
                    .filter(|&n| n > 0 && n >= ep)
                {
                    state.push(format!("Episode {ep} of {total}"));
                } else {
                    state.push(format!("Episode {ep}"));
                }
            }
        }
        if self.paused {
            state.push("Paused".into());
        }
        if !state.is_empty() {
            a["state"] = json!(state.join("  ·  "));
        }
        if settings.discord_show_timestamp && !self.paused {
            a["timestamps"] = json!({"start":self.start});
            if let Some(end) = self.end.filter(|t| *t > self.start) {
                a["timestamps"]["end"] = json!(end);
            }
        }
        if let Some(id) = self
            .anilist
            .filter(|_| settings.discord_options.anilist_link)
        {
            a["buttons"] =
                json!([{"label":"View on AniList","url":format!("https://anilist.co/anime/{id}")}]);
        }
        if settings.discord_options.cover {
            if let Some(cover) =
                public_cover(&self.cover).or_else(|| entry.and_then(|a| public_cover(&a.cover_url)))
            {
                a["assets"] = json!({"large_image":cover,"large_text":title});
            }
        }
        a
    }
}

type State = Option<Value>;
type Result<T> = std::result::Result<T, &'static str>;
const LOST: &str = "Discord disconnected. Retrying…";
const IDLE: &str = "Connected  ·  Waiting for playback";
const LIVE: &str = "Connected  ·  Sharing now";
fn connect() -> Result<DiscordIpcClient> {
    let mut rpc = DiscordIpcClient::new(APP_ID);
    rpc.connect_ipc()
        .map_err(|_| "Waiting for Discord Desktop…")?;
    rpc.send(json!({"v":1,"client_id":APP_ID}), 0)
        .map_err(|_| LOST)?;
    let (op, data) = rpc.recv().map_err(|_| LOST)?;
    if op != 1 || data["evt"] != "READY" {
        return Err("Discord rejected the application ID");
    }
    Ok(rpc)
}

fn publish(rpc: &mut DiscordIpcClient, activity: &State, sequence: &mut u64) -> Result<()> {
    *sequence += 1;
    let nonce = sequence.to_string();
    rpc.send(
        json!({"cmd":"SET_ACTIVITY","nonce":nonce,
        "args":{"pid":std::process::id(),"activity":activity}}),
        1,
    )
    .map_err(|_| LOST)?;
    loop {
        let (op, response) = rpc.recv().map_err(|_| LOST)?;
        match op {
            3 => rpc.send(response, 4).map_err(|_| LOST)?,
            1 if response["nonce"] == nonce => {
                if response["evt"] == "ERROR" {
                    return Err("Discord rejected the activity");
                }
                return Ok(());
            }
            2 => return Err(LOST),
            _ => {}
        }
    }
}

// The UI owns the sender. Dropping it also closes the pipe, which removes
// this process's presence even when the app is closed mid-episode.
fn worker(rx: Receiver<State>, status: Sender<&'static str>) {
    let mut rpc: Option<DiscordIpcClient> = None;
    let mut desired = None;
    let mut sequence = 0;
    let mut last_sent = Instant::now() - Duration::from_secs(30);
    let mut previous: Option<State> = None;
    let mut retry = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(value) => {
                desired = value;
                while let Ok(value) = rx.try_recv() {
                    desired = value;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut client) = rpc {
                    if previous.as_ref().is_some_and(Option::is_some) {
                        let _ = client.clear_activity();
                    }
                    let _ = client.close();
                }
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if rpc.is_none() {
            if Instant::now() < retry {
                continue;
            }
            match connect() {
                Ok(client) => {
                    rpc = Some(client);
                    previous = Some(None);
                    let _ = status.send(IDLE);
                }
                Err(e) => {
                    let _ = status.send(e);
                    retry = Instant::now() + Duration::from_secs(8);
                    continue;
                }
            }
        }
        let elapsed = last_sent.elapsed();
        if previous.as_ref() == Some(&desired)
            && (desired.is_none() || elapsed < Duration::from_secs(30))
        {
            continue;
        }
        if desired.is_some() && elapsed < Duration::from_secs(3) {
            continue;
        }
        let Some(client) = rpc.as_mut() else {
            continue;
        };
        match publish(client, &desired, &mut sequence) {
            Ok(()) => {
                previous = Some(desired.clone());
                last_sent = Instant::now();
                let _ = status.send(if desired.is_some() { LIVE } else { IDLE });
            }
            Err(e) => {
                let _ = status.send(e);
                rpc = None;
                retry = Instant::now() + Duration::from_secs(8);
            }
        }
    }
}

struct Connection {
    tx: Sender<State>,
    rx: Receiver<&'static str>,
    sent: Option<State>,
    message: &'static str,
}
#[derive(Default)]
pub(super) struct Presence {
    connection: Option<Connection>,
    last_check: Option<Instant>,
}
impl Presence {
    pub(super) fn settings(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut AppSettings,
        p: &ThemePalette,
    ) -> bool {
        let mut changed = ui
            .checkbox(
                &mut s.discord_rpc_enabled,
                "Share what I’m watching on Discord",
            )
            .changed();
        ui.label(
            RichText::new("Shares the current anime title. Choose the details and sources below.")
                .color(p.text_secondary),
        );
        ui.add_enabled_ui(s.discord_rpc_enabled, |ui| {
            changed |= ui
                .checkbox(&mut s.discord_show_episode, "Show episode number")
                .changed();
            changed |= ui
                .checkbox(&mut s.discord_show_timestamp, "Show playback time")
                .changed();
            let options = &mut s.discord_options;
            changed |= ui
                .checkbox(&mut options.cover, "Show cover artwork")
                .changed();
            changed |= ui
                .checkbox(&mut options.anilist_link, "Show AniList link")
                .changed();
            changed |= ui
                .checkbox(
                    &mut options.hide_paused,
                    "Hide activity while Quick Watch is paused",
                )
                .changed();
            changed |= ui
                .checkbox(&mut options.quick_only, "Share only Quick Watch")
                .changed();
            ui.label("Never share titles containing these words");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut options.hidden)
                        .hint_text("Separate phrases with ;")
                        .desired_width(360.)
                        .char_limit(1024),
                )
                .changed();
            ui.small("Matches partial titles and known library aliases, ignoring capitalization.");
        });
        let status = if !s.discord_rpc_enabled {
            "Off"
        } else {
            self.connection
                .as_ref()
                .map_or("Connecting…", |c| c.message)
        };
        ui.horizontal_wrapped(|ui| {
            render_pill(
                ui,
                status,
                if status == LIVE || status == IDLE {
                    p.success
                } else {
                    p.text_muted
                },
            );
            if s.discord_rpc_enabled && ui.button("Reconnect").clicked() {
                self.connection = None;
                self.last_check = None;
            }
        });
        ui.small("Discord Desktop must be open with activity sharing enabled. Browser playback and simulations stay private.");
        if changed {
            self.last_check = None;
        }
        changed
    }
}
impl TaigaApp {
    pub(super) fn update_discord(&mut self) {
        let s = &self.state.settings;
        if !s.discord_rpc_enabled {
            self.discord = Presence::default();
            return;
        }
        if self
            .discord
            .last_check
            .is_some_and(|t| t.elapsed() < Duration::from_millis(750))
        {
            return;
        }
        self.discord.last_check = Some(Instant::now());
        let playback = self.watch.playback().or_else(|| {
            if !s.enable_recognition || s.discord_options.quick_only {
                return None;
            }
            let pb = self.active_playback.as_ref()?;
            let (a, episode, _, _) = match_anime_in_library(
                &pb.parsed,
                &self.state.anime_list,
                &self.state.anime_relations,
            )?;
            Some(Playback {
                title: a.display_title(s.title_language).into(),
                episode,
                anilist: a.anilist_id,
                cover: a.cover_url.clone(),
                paused: false,
                start: Utc::now().timestamp() - pb.detected_at.elapsed().as_secs() as i64,
                end: None,
            })
        });
        let desired = playback.and_then(|p| {
            let entry = self.state.anime_list.iter().find(|a| match p.anilist {
                Some(id) => a.anilist_id == Some(id),
                None => a
                    .display_title(s.title_language)
                    .eq_ignore_ascii_case(&p.title),
            });
            (!s.discord_options.blocked(&p, entry)).then(|| p.activity(s, entry))
        });
        let conn = self.discord.connection.get_or_insert_with(|| {
            let (tx, requests) = mpsc::channel();
            let (status, rx) = mpsc::channel();
            thread::spawn(move || worker(requests, status));
            Connection {
                tx,
                rx,
                message: "Connecting…",
                sent: None,
            }
        });
        while let Ok(status) = conn.rx.try_recv() {
            conn.message = status;
        }
        if conn.sent.as_ref() != Some(&desired) {
            if conn.tx.send(desired.clone()).is_err() {
                self.discord.connection = None;
                return;
            }
            conn.sent = Some(desired);
        }
    }
}

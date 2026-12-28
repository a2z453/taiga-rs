use super::*;

const SITE: &str = "https://anikototv.bz";

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Player {
    #[default]
    Anikoto,
    Hayase,
    AniCliSub,
    AniCliDub,
}

impl Player {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Anikoto => "Anikoto",
            Self::Hayase => "Hayase",
            Self::AniCliSub => "ani-cli  /  Sub",
            Self::AniCliDub => "ani-cli  /  Dub",
        }
    }

    pub(super) fn selector(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label("Quick watch");
        self.player_menu(ui)
    }

    pub(super) fn player_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let old = *self;
        egui::ComboBox::from_id_salt("quick_watch")
            .selected_text(self.name())
            .width(120.0)
            .show_ui(ui, |ui| {
                for player in [Self::Anikoto, Self::Hayase, Self::AniCliSub, Self::AniCliDub] {
                    ui.selectable_value(self, player, player.name());
                }
            }).response.on_hover_text("Anikoto opens in your browser. Hayase opens the series by AniList ID. Choose the episode there. Windows ani-cli opens mpv on top. Click the pin or press T to unpin. Opening an episode leaves your list unchanged.");
        old != *self
    }
}

#[derive(Clone)]
pub(super) struct Episode {
    total:u32,
    cover: String,
    anilist: Option<u64>,
    english: Option<String>,
    romaji: String,
    number: u32,
}

impl Episode {
    pub(super) fn next(a: &AnimeEntry) -> Self {
        let number = if a.total_episodes > 0 && a.watched_episodes >= a.total_episodes
            || a.list_status == ListStatus::Completed && !a.rewatching
        {
            1
        } else {
            a.watched_episodes.saturating_add(1)
        };
        Self {
            total:a.total_episodes,
            cover: a.cover_url.clone(),
            english: a.title_english.clone(),
            romaji: a.title_romaji.clone(),
            anilist: a.anilist_id,
            number,
        }
    }

    pub(super) fn first(a: &CatalogAnime) -> Self {
        Self {
            total:a.total_episodes,
            cover: a.cover_url.clone(),
            english: a.title_english.clone(),
            romaji: a.title_romaji.clone(),
            anilist: Some(a.anilist_id),
            number: 1,
        }
    }

    fn title(&self) -> &str {
        self.english
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.romaji)
    }

    fn hayase_url(&self) -> Option<String> {
        self.anilist.filter(|&id| id > 0).map(|id| format!("hayase://anime/{id}"))
    }

    pub(super) fn button(
        self,
        ui: &mut egui::Ui,
        player: Player,
        p: &ThemePalette,
        actions: &mut Vec<UiAction>,
    ) {
        let label = if player == Player::Hayase {
            format!("Hayase · E{}", self.number)
        } else {
            format!("Watch E{}", self.number)
        };
        if ui
            .add(
                egui::Button::new(
                    RichText::new(label)
                        .color(p.on_accent)
                        .font(home::bold(ui,13.)),
                )
                .fill(p.accent)
                .min_size(Vec2::new(0.0, 25.0)),
            )
            .on_hover_text(format!(
                "{}  •  {}  •  Episode {}\nDoes not mark watched",
                player.name(),
                self.title(),
                self.number
            ))
            .clicked()
        {
            actions.push(UiAction::Watch(self));
        }
    }
}

pub(super) fn search(title: &str) -> String {
    format!("{SITE}/filter?keyword={}", url_encode(title))
}

// Accept one unambiguous, exact English or romaji match in the results section.
// Always reconstruct the URL locally, ignoring any episode in the search response.
fn resolve(html: &str, ep: &Episode) -> Option<String> {
    let (_, results) = html.split_once("id=\"list-items\"")?;
    let names = [
        normalize_title_key(ep.title()),
        normalize_title_key(&ep.romaji),
    ];
    let mut found = HashSet::new();
    for anchor in results.split("<a ").skip(1) {
        let Some((attrs, label)) = anchor.split_once('>') else {
            continue;
        };
        if !attrs.contains("class=\"name d-title\"") {
            continue;
        }
        let attr = |key: &str| attrs.split_once(key)?.1.split_once('"').map(|s| s.0);
        let Some(href) = attr("href=\"") else {
            continue;
        };
        let Some(path) = href
            .strip_prefix(SITE)
            .unwrap_or(href)
            .strip_prefix("/watch/")
        else {
            continue;
        };
        let slug = path.split('/').next()?;
        if slug.is_empty() || !slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
            continue;
        }
        let label = label.split('<').next().unwrap_or_default();
        if [label, attr("data-jp=\"").unwrap_or_default()]
            .iter()
            .any(|s| {
                let key = normalize_title_key(&decode_xml_entities(&s.replace("&#039;", "'")));
                !key.is_empty() && names.contains(&key)
            })
        {
            found.insert(slug);
        }
    }
    if found.len() != 1 {
        return None;
    }
    Some(format!(
        "{SITE}/watch/{}/ep-{}",
        found.into_iter().next()?,
        ep.number
    ))
}

fn lookup(ep: &Episode) -> Option<String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?;
    let html = client
        .get(search(ep.title()))
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .text()
        .ok()?;
    resolve(&html, ep)
}

// ani-cli splits ANI_CLI_PLAYER_FLAGS on spaces. Keep the script name relative
// to a private working directory so Windows user paths may contain spaces.
#[cfg(windows)]
const PLAYER_FLAGS: &str = "--no-osc --no-border --ontop=yes --window-corners=round --autofit-larger=85%x85% --window-minimized=no --osd-on-seek=no --no-osd-bar --cursor-autohide=2100 --script=taiga_player.lua";

#[cfg(windows)]
fn player_dir() -> Result<PathBuf, String> {
    let dir = data_dir_path().join("QuickWatch");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot prepare Quick Watch: {e}"))?;
    let path = dir.join("taiga_player.lua");
    let controller = include_bytes!("taiga_player.lua");
    if fs::read(&path).as_deref().ok() != Some(controller.as_slice()) {
        fs::write(&path, controller).map_err(|e| format!("Cannot install player controls: {e}"))?;
    }
    Ok(dir)
}

#[cfg(windows)]
fn ani_command(ep: &Episode, dub: bool) -> Result<Command, String> {
    use std::os::windows::process::CommandExt;
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .ok_or("Missing user profile")?;
    let scoop = std::env::var_os("SCOOP")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("scoop"));
    let script = scoop.join("apps/ani-cli/current/ani-cli");
    if !script.is_file() {
        return Err("Scoop ani-cli was not found".into());
    }
    let bash = [
        scoop.join("apps/git/current/bin/bash.exe"),
        PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"),
        home.join("AppData/Local/Programs/Git/bin/bash.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .ok_or("Git Bash was not found")?;
    let title = ep.title().trim();
    if title.is_empty() || title.starts_with('-') || title.chars().any(char::is_control) {
        return Err("Unsupported ani-cli title".into());
    }
    // Never use the Windows bash shim, cmd.exe, or a shell command string.
    let mut cmd = Command::new(bash);
    let mut flags = std::env::var_os("ANI_CLI_PLAYER_FLAGS").unwrap_or_default();
    if !flags.is_empty() {
        flags.push(" ");
    }
    flags.push(PLAYER_FLAGS);
    cmd.current_dir(player_dir()?)
        .creation_flags(0x08000000)
        .args(["--noprofile", "--norc"])
        .arg(script)
        .env("ANI_CLI_PLAYER", "mpv.exe")
        .env("ANI_CLI_PLAYER_FLAGS", flags)
        .env("ANI_CLI_EXACT", "1")
        .env("ANI_CLI_DEFAULT_SOURCE", "search")
        .env("ANI_CLI_MODE", if dub { "dub" } else { "sub" })
        .env("TERM", "xterm")
        .env_remove("BASH_ENV")
        .args(["--exit-after-play", "-S", "1", "-e"])
        .arg(ep.number.to_string())
        .arg(title);
    Ok(cmd)
}

#[cfg(windows)]
fn run_ani(ep: &Episode, dub: bool, signal: &str) -> Result<(), String> {
    let status = ani_command(ep, dub)?
        .env("TAIGA_PLAYBACK_SIGNAL", signal)
        .env("TAIGA_NEXT", if ep.number<ep.total {"1"}else{"0"})
        .env("TAIGA_SERIES",ep.anilist.map(|id|id.to_string()).unwrap_or_default())
        .env("TAIGA_EPISODE",ep.number.to_string())
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("ani-cli couldn't play an exact match in mpv".into())
    }
}

#[cfg(not(windows))]
fn run_ani(_: &Episode, _: bool, _: &str) -> Result<(), String> {
    Err("This ani-cli launcher requires Windows".into())
}

#[derive(Default)]
pub(super) struct Watch {
    signal: Option<PathBuf>,
    last_playback: Option<discord::Playback>,
    color_sent:bool,
    pending: Option<Receiver<Result<String, String>>>,
    fallback: Option<(String, Episode)>,
}

impl Watch {
    pub(super) fn playing_cover(&self)->Option<&str>{
        self.signal.as_ref()?;
        Some(&self.fallback.as_ref()?.1.cover)
    }
    pub(super) fn playback(&mut self) -> Option<discord::Playback> {
        let path = self.signal.as_ref()?;
        let (_, ep) = self.fallback.as_ref()?;
        let Ok(raw) = fs::read_to_string(path) else {
            return None;
        };
        if raw.is_empty() {
            return self.last_playback.clone();
        }
        let mut fields = raw.split_whitespace();
        let start = fields.next()?.parse().ok()?;
        let end = fields.next()?.parse::<i64>().ok()?;
        let end = (end > 0).then_some(end);
        let paused = fields.next()? == "1";
        self.last_playback = Some(discord::Playback {
            title: ep.title().into(),
            episode: Some(ep.number),
            cover: ep.cover.clone(),
            anilist: ep.anilist,
            start,
            end,
            paused,
        });
        self.last_playback.clone()
    }
}

impl TaigaApp {
    pub(super) fn quick_watch(&mut self, ep: Episode) {
        if self.watch.pending.is_some() {
            self.push_toast(
                ToastKind::Info,
                "Quick watch is already active. Close mpv before starting another episode.",
            );
            return;
        }
        let player = self.state.settings.player;
        self.push_toast(
            ToastKind::Info,
            format!("Opening episode {} with {}…", ep.number, player.name()),
        );
        let (tx, rx) = mpsc::channel();
        let signal = format!(
            "taiga-{}-{}.status",
            std::process::id(),
            Utc::now().timestamp_micros()
        );
        if matches!(player, Player::AniCliSub | Player::AniCliDub) {
            self.watch.signal = Some(data_dir_path().join("QuickWatch").join(&signal));
        }
        self.watch.color_sent=false;
        self.watch.pending = Some(rx);
        self.watch.fallback = Some((String::new(), ep.clone()));
        thread::spawn(move || {
            let result = if player == Player::Hayase {
                ep.hayase_url()
                    .ok_or_else(|| "Hayase needs an AniList ID. Search for this title in Hayase manually.".to_owned())
                    .and_then(|url| {
                        open::that_detached(url)
                            .map(|_| format!("Select episode {} in Hayase.", ep.number))
                            .map_err(|e| format!("Install and launch Hayase to enable its links. {e}"))
                    })
            } else if player == Player::Anikoto {
                let url = lookup(&ep);
                let msg = if url.is_some() {
                    "Opened Anikoto"
                } else {
                    "No unique match. Choose the title in Anikoto search."
                };
                open::that(url.unwrap_or_else(|| search(ep.title())))
                    .map(|_| msg.to_owned())
                    .map_err(|e| e.to_string())
            } else {
                run_ani(&ep, player == Player::AniCliDub, &signal).map(|_| String::new())
            };
            let _ = tx.send(result);
        });
    }

    pub(super) fn poll_watch(&mut self, ctx: &egui::Context) {
        if !self.watch.color_sent{
            if let (Some(path),Some((_,ep)))=(&self.watch.signal,&self.watch.fallback){
                if let Some([r,g,b])=crate::cover_accent(ctx,&ep.cover){
                    self.watch.color_sent=fs::write(path.with_extension("accent"),format!("{r:02X}{g:02X}{b:02X}")).is_ok();
                }
            }
        }
        if let Some(rx) = &self.watch.pending {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Quick watch stopped unexpectedly".into()),
            };
            self.watch.pending = None;
            self.watch.last_playback = None;
            if let Some(path) = self.watch.signal.take() {
                let next=path.with_extension("next");
                if fs::remove_file(path.with_extension("opening")).is_ok(){
                    if let Some((_,ep))=&self.watch.fallback{
                        if let Some(id)=ep.anilist{self.profile.opening_watched(id,ep.number);}
                    }
                }
                let _=fs::remove_file(path.with_extension("accent"));
                let _=fs::remove_file(path);
                if fs::remove_file(next).is_ok() && result.is_ok() && matches!(self.state.settings.player, Player::AniCliSub | Player::AniCliDub){
                    if let Some((_,mut ep))=self.watch.fallback.take(){
                        if ep.number<ep.total{ep.number+=1;self.quick_watch(ep);return;}
                    }
                }
            }
            match result {
                Ok(msg) => {
                    self.watch.fallback = None;
                    if !msg.is_empty() {
                        self.push_toast(ToastKind::Info, msg);
                    }
                }
                Err(err) => {
                    if let Some((message, _)) = &mut self.watch.fallback {
                        *message = err;
                    }
                }
            }
        }
        if let Some((message, ep)) = &self.watch.fallback {
            let mut show = true;
            egui::Window::new("Quick watch")
                .open(&mut show)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(message.as_str());
                    ui.hyperlink_to(
                        format!("Search Anikoto for {}   •   E{}", ep.title(), ep.number),
                        search(ep.title()),
                    );
                });
            if !show {
                self.watch.fallback = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn episode() -> Episode {
        Episode {
            total:12,
            cover: String::new(),
            anilist: None,
            english: Some("Frieren: Beyond Journey's End".into()),
            romaji: "Sousou no Frieren".into(),
            number: 2,
        }
    }

    #[test]
    fn hayase_uses_only_the_anilist_series_id() {
        let mut ep = episode();
        assert_eq!(ep.hayase_url(), None);
        ep.anilist = Some(0);
        assert_eq!(ep.hayase_url(), None);
        ep.anilist = Some(154587);
        assert_eq!(ep.hayase_url().as_deref(), Some("hayase://anime/154587"));
    }

    #[test]
    fn progress_and_replay() {
        let mut a = default_starter_state().anime_list.remove(0);
        a.list_status = ListStatus::Watching;
        a.watched_episodes = 8;
        a.total_episodes = 0;
        assert_eq!(Episode::next(&a).number, 9);
        a.total_episodes = 8;
        assert_eq!(Episode::next(&a).number, 1);
        a.watched_episodes = 0;
        assert_eq!(Episode::next(&a).number, 1);
    }

    #[test]
    fn safe_search() {
        assert_eq!(
            search("A & B + 夏"),
            format!("{SITE}/filter?keyword=A%20%26%20B%20%2B%20%E5%A4%8F")
        );
    }

    #[test]
    fn exact_only_and_no_redirects() {
        let head = r#"<div id="list-items">"#;
        let card = |href: &str| {
            format!(
                r#"<a class="name d-title" href="{href}" data-jp="Sousou no Frieren">Frieren: Beyond Journey&#039;s End</a>"#
            )
        };
        let one = format!("{}{}", head, card("/watch/frieren-123/ep-56"));
        assert_eq!(
            resolve(&one, &episode()),
            Some(format!("{SITE}/watch/frieren-123/ep-2"))
        );
        assert!(resolve(
            &format!("{}{}", one, card("/watch/frieren-456")),
            &episode()
        )
        .is_none());
        for href in ["https://wrong.example/watch/a", "/watch/..", "/watch/a?bad"] {
            assert!(resolve(&format!("{}{}", head, card(href)), &episode()).is_none());
        }
        assert!(resolve(&one.replace("Frieren", "Frieren 2"), &episode()).is_none());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Requires the local Scoop installation"]
    fn native_arguments() {
        let mut e = episode();
        e.english = Some("A & B $(x)".into());
        let cmd = ani_command(&e, true).unwrap();
        let path = Path::new(cmd.get_program());
        assert!(path.ends_with("git/current/bin/bash.exe") || path.ends_with("Git/bin/bash.exe"));
        let working_dir = cmd.get_current_dir().unwrap();
        assert_eq!(
            fs::read(working_dir.join("taiga_player.lua")).unwrap(),
            include_bytes!("taiga_player.lua").as_slice()
        );
        let flags = cmd
            .get_envs()
            .find(|(k, _)| *k == "ANI_CLI_PLAYER_FLAGS")
            .unwrap()
            .1
            .unwrap();
        assert!(flags.to_string_lossy().ends_with(PLAYER_FLAGS));
        for arg in [
            "--ontop=yes",
            "--no-osc",
            "--no-border",
            "--script=taiga_player.lua",
        ] {
            assert!(PLAYER_FLAGS.split_ascii_whitespace().any(|s| s == arg));
        }
        assert_eq!(cmd.get_args().last().unwrap(), "A & B $(x)");
        assert!(!cmd.get_args().any(|s| s == "-c"));
        assert!(cmd
            .get_envs()
            .any(|(k, v)| k == "ANI_CLI_MODE" && v == Some(std::ffi::OsStr::new("dub"))));
        e.english = Some("--update".into());
        assert!(ani_command(&e, false).is_err());
    }

    #[test]
    #[ignore = "Live Anikoto search and page check"]
    fn live_anikoto() {
        let t = Instant::now();
        let url = lookup(&episode()).expect("unique exact match");
        println!("{url} in {:?}", t.elapsed());
        let html = reqwest::blocking::get(&url)
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .unwrap();
        assert!(html.contains("Episode 2") && html.contains("Frieren"));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Live native ani-cli and one silent frame in mpv"]
    fn live_mpv() {
        let ep = Episode {
            total:12,
            cover: String::new(),
            anilist: None,
            english: Some("Death Note".into()),
            romaji: "Death Note".into(),
            number: 1,
        };
        let mut cmd = ani_command(&ep, std::env::var_os("TEST_DUB").is_some()).unwrap();
        let scratch = std::env::current_dir().unwrap().join("target/ani-test");
        fs::create_dir_all(&scratch).unwrap();
        let result=cmd.env("ANI_CLI_HIST_DIR",scratch.to_string_lossy().replace('\\',"/"))
            .env("ANI_CLI_PLAYER_FLAGS",format!("{PLAYER_FLAGS} --msg-level=taiga_player=v --no-config --vo=null --ao=null --frames=1 --no-resume-playback --network-timeout=10"))
            .output().unwrap();
        let out = String::from_utf8_lossy(&result.stdout);
        let err = String::from_utf8_lossy(&result.stderr);
        println!(
            "exit {} blocked {} no-match {} video {}",
            result.status,
            err.contains("Blocked"),
            err.contains("match"),
            out.contains("VO:") || out.contains("Video:")
        );
        assert!(
            !err.contains("Lua error")
                && !err.contains("Cannot open file")
                && !err.contains("Could not load script")
        );
        assert!(
            out.contains("Quick Watch ready") || err.contains("Quick Watch ready"),
            "The player did not load the controller"
        );
        assert!(result.status.success() && (out.contains("VO:") || out.contains("Video:")));
    }
}

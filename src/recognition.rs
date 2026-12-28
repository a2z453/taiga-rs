//! Filename recognition for the detector, library, RSS and the read-only tester.
//! anitomy-ng ports erengy/anitomy's tokenizer, keyword tables and parser to Rust.
use super::*;
use anitomy_ng::{Element, ElementKind as Kind};

#[derive(Debug, Clone)]
pub(super) struct ParsedMedia {
    pub anime_title: String,
    pub episode_number: Option<u32>,
    pub release_group: String,
    pub video_resolution: String,
    pub video_terms: Vec<String>,
    elements: Vec<Element>,
}

fn media_name(input: &str) -> &str {
    let mut name = input.trim().trim_matches('"');
    for suffix in [
        " - Mozilla Firefox",
        " - Google Chrome",
        " - Brave",
        " - mpv",
        " - VLC media player",
        " - Media Player Classic",
        " - MPC-HC",
        " - MPC-BE",
        " - PotPlayer",
        " - SMPlayer",
        " - IINA",
        " - Crunchyroll",
        " - YouTube",
    ] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            name = stripped.trim_end().trim_matches('"');
        }
    }
    // A slash can also be part of an RSS title (e.g. Fate/stay night).
    if name.contains('\\') || name.starts_with('/') || name.as_bytes().get(1) == Some(&b':') {
        name.rsplit(['\\', '/']).next().unwrap_or(name)
    } else {
        name
    }
}

pub(super) fn parse_anime_filename(input: &str) -> ParsedMedia {
    let elements = anitomy_ng::parse(media_name(input), Default::default());
    let first = |kind| {
        elements
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.value.clone())
            .unwrap_or_default()
    };
    let mut episodes = elements.iter().filter(|e| e.kind == Kind::Episode);
    // Preserve every token for inspection. A range, alternate numbering or
    // fractional special is not a single unambiguous progress update.
    let episode_number = episodes
        .next()
        .and_then(|e| e.value.parse::<u32>().ok())
        .filter(|n| *n > 0 && episodes.next().is_none());
    ParsedMedia {
        anime_title: first(Kind::Title),
        episode_number,
        release_group: first(Kind::ReleaseGroup),
        video_resolution: first(Kind::VideoResolution),
        video_terms: elements
            .iter()
            .filter(|e| e.kind == Kind::VideoTerm)
            .map(|e| e.value.clone())
            .collect(),
        elements,
    }
}

impl ParsedMedia {
    pub(super) fn trackable_episode(&self, ep: Option<u32>, anime: &AnimeEntry) -> Option<u32> {
        let movie = anime.format == AnimeFormat::Movie
            && anime.total_episodes == 1
            && !self.elements.iter().any(|e| e.kind == Kind::Episode);
        ep.or(movie.then_some(1))
            .filter(|n| anime.total_episodes == 0 || *n <= anime.total_episodes)
    }

    // Anitomy extracts the season separately. Without this check S02E03
    // would preferentially match the unsuffixed first season.
    pub(super) fn season_titles(&self) -> Option<Vec<String>> {
        let n = self
            .elements
            .iter()
            .find(|e| e.kind == Kind::Season)?
            .value
            .parse::<u32>()
            .ok()?;
        if n <= 1 {
            return None;
        }
        let base = &self.anime_title;
        let suffix = match (n % 100, n % 10) {
            (11..=13, _) => "th",
            (_, 1) => "st",
            (_, 2) => "nd",
            (_, 3) => "rd",
            _ => "th",
        };
        Some(vec![
            format!("{base} {n}"),
            format!("{base} Season {n}"),
            format!("{base} S{n}"),
            format!("{base} S{n:02}"),
            format!("{base} {n}{suffix} Season"),
        ])
    }
}

/// This component owns only transient input and parsed tokens. It has no
/// detector, mutable library, playback timer, worker sender or action queue.
pub(super) struct Tester {
    input: String,
    parsed: Option<ParsedMedia>,
    simulating: bool,
}

impl Default for Tester {
    fn default() -> Self {
        Self {
            input: "[SubsPlease] Sousou no Frieren - 25 (1080p) [E4A7B1C2].mkv".into(),
            parsed: None,
            simulating: false,
        }
    }
}

impl Tester {
    fn run(&mut self, simulate: bool) {
        self.parsed = Some(parse_anime_filename(&self.input));
        self.simulating = simulate;
    }

    fn clear(&mut self) {
        self.parsed = None;
        self.simulating = false;
    }

    fn preview(&self, state: &PersistedState) -> Option<String> {
        if !self.simulating {
            return None;
        }
        let parsed = self.parsed.as_ref()?;
        let Some((anime, ep, score, redirected)) =
            match_anime_in_library(parsed, &state.anime_list, &state.anime_relations)
        else {
            return Some(
                "No library match. Try another filename or add a recognition synonym.".into(),
            );
        };
        let title = anime.display_title(state.settings.title_language);
        let relation = if redirected {
            "  •  Anime Relations"
        } else {
            ""
        };
        let outcome = match ep {
            None => "No single episode in range. Progress would stay the same.".to_string(),
            Some(n) if n <= anime.watched_episodes => {
                format!("Episode {n} already watched. Progress would stay the same.")
            }
            Some(n) if !state.settings.auto_update_enabled => {
                format!("Episode {n} detected. Auto-update is off.")
            }
            Some(n) => format!(
                "Would advance from {} to {} after {}s of real playback.",
                anime.watched_episodes, n, state.settings.auto_update_delay_secs
            ),
        };
        Some(format!(
            "{title}  •  {:.0}% match{relation}\n{outcome}",
            score * 100.0
        ))
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, p: &ThemePalette, state: &PersistedState) {
        ui.label(
            RichText::new("Anitomy  /  Recognition tester")
                .size(15.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(
                "Inspect a filename or preview a library match. Simulations never save or sync.",
            )
            .size(12.5)
            .color(p.text_secondary),
        );
        ui.add_space(8.0);
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.input)
                .desired_width(f32::INFINITY)
                .hint_text("Anime filename, file path or player title")
                .char_limit(4096),
        );
        if edit.changed() {
            self.clear();
        }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.input.trim().is_empty(), |ui| {
                if ui.button("Parse Tokens").clicked() || enter {
                    self.run(false);
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Simulate Playback")
                                .strong()
                                .color(p.on_accent),
                        )
                        .fill(p.accent),
                    )
                    .clicked()
                {
                    self.run(true);
                }
            });
            if self.simulating && ui.button("Stop Simulation").clicked() {
                self.clear();
            }
        });
        if let Some(result) = self.preview(state) {
            ui.add_space(8.0);
            Frame::new()
                .fill(p.accent_soft)
                .inner_margin(Margin::same(10))
                .corner_radius(8)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("SIMULATION  /  READ ONLY")
                            .size(11.0)
                            .strong()
                            .color(p.accent),
                    );
                    ui.label(RichText::new(result).color(p.text_primary));
                });
        }
        if let Some(parsed) = &self.parsed {
            ui.add_space(8.0);
            if parsed.elements.is_empty() {
                ui.colored_label(p.warning, "No recognizable tokens.");
            }
            ui.horizontal_wrapped(|ui| {
                for element in &parsed.elements {
                    let color = match element.kind {
                        Kind::Title => p.accent,
                        Kind::Episode | Kind::Season => p.success,
                        Kind::ReleaseGroup => p.info,
                        Kind::FileChecksum => p.warning,
                        _ => p.text_secondary,
                    };
                    let label = element.kind.as_str().replace('_', " ");
                    let label = format!("{}  ·  {}", label, element.value);
                    ui.label(RichText::new(label).size(12.5).color(color))
                        .on_hover_text(format!(
                            "Character {} in the filename",
                            element.position + 1
                        ));
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anitomy_reference_filename_keeps_every_category() {
        let parsed = parse_anime_filename(
            r#""C:\Anime\[TaigaSubs]_Toradora!_(2008)_-_01v2_-_Tiger_and_Dragon_[1280x720_H.264_FLAC][1234ABCD].mkv" - mpv"#,
        );
        assert_eq!(parsed.anime_title, "Toradora!");
        assert_eq!(parsed.release_group, "TaigaSubs");
        assert_eq!(parsed.episode_number, Some(1));
        assert_eq!(parsed.video_resolution, "1280x720");
        assert_eq!(parsed.video_terms, ["H.264"]);
        for (kind, value) in [
            (Kind::Year, "2008"),
            (Kind::ReleaseVersion, "2"),
            (Kind::Episode, "01"),
            (Kind::EpisodeTitle, "Tiger and Dragon"),
            (Kind::AudioTerm, "FLAC"),
            (Kind::FileChecksum, "1234ABCD"),
            (Kind::FileExtension, "mkv"),
        ] {
            assert!(
                parsed
                    .elements
                    .iter()
                    .any(|e| e.kind == kind && e.value == value),
                "{kind} {parsed:?}"
            );
        }
    }

    #[test]
    fn never_guess_progress_for_a_batch_special_or_missing_episode() {
        let state = default_starter_state();
        for file in [
            "Sousou no Frieren - 01-12.mkv",
            "Sousou no Frieren - 07.5.mkv",
            "Sousou no Frieren.mkv",
            "Sousou no Frieren - 00.mkv",
            "Sousou no Frieren - 99.mkv",
        ] {
            let parsed = parse_anime_filename(file);
            let result = match_anime_in_library(&parsed, &state.anime_list, &[]);
            assert_eq!(result.and_then(|(_, ep, _, _)| ep), None, "{parsed:?}");
        }
    }

    #[test]
    fn later_season_does_not_update_the_original_series() {
        let mut state = default_starter_state();
        let parsed = parse_anime_filename("Sousou no Frieren S02E03.mkv");
        assert!(
            match_anime_in_library(&parsed, &state.anime_list, &[]).is_none(),
            "{parsed:?}"
        );
        let mut sequel = state.anime_list[0].clone();
        sequel.title_romaji = "Sousou no Frieren 2nd Season".into();
        sequel.id = 9999;
        state.anime_list.push(sequel);
        let (a, ep, _, _) = match_anime_in_library(&parsed, &state.anime_list, &[]).unwrap();
        assert_eq!((a.id, ep), (9999, Some(3)));
    }

    #[test]
    fn preview_is_read_only_even_with_zero_delay_and_a_relation() {
        let mut state = default_starter_state();
        state.settings.auto_update_enabled = true;
        state.settings.auto_update_delay_secs = 0;
        state.anime_relations = vec![AnimeRelation {
            source_title: "Winter Journey".into(),
            source_ep_start: 29,
            source_ep_end: 56,
            target_title: "Sousou no Frieren".into(),
            target_ep_offset: -28,
            enabled: true,
        }];
        let before = serde_json::to_value(&state).unwrap();
        let mut tester = Tester::default();
        tester.run(false);
        assert_eq!(tester.preview(&state), None);
        tester.input = "Winter Journey - 53.mkv".into();
        tester.run(true);
        for _ in 0..3 {
            let text = tester.preview(&state).unwrap();
            assert!(
                text.contains("Anime Relations") && text.contains("from 24 to 25"),
                "{text}"
            );
        }
        tester.clear();
        assert!(tester.preview(&state).is_none());
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
    }
}

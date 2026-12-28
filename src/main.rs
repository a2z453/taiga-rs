//! TaigaRS desktop anime tracker. Build the project with cargo build --release.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod discord;
mod home;
mod design;
#[cfg(windows)]
mod tray;
mod history;
mod appearance;
mod workshop;
mod profile;
mod recognition;
mod recommend;
use recognition::{parse_anime_filename, ParsedMedia};
mod stats;
mod watch;

use chrono::{DateTime, Datelike, Local, Utc};
use directories::ProjectDirs;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

// ============================================================================
// SECTION 1: THEME & MODERN DESIGN SYSTEM
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ThemePreset {
    ObsidianIndigo,
    CatppuccinMocha,
    SakuraMidnight,
    NordicLight,
}

impl ThemePreset {
    fn label(self) -> &'static str {
        match self {
            Self::ObsidianIndigo => "Obsidian Indigo (Dark)",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::SakuraMidnight => "Sakura Midnight",
            Self::NordicLight => "Nordic Light",
        }
    }

    fn all() -> [Self; 4] {
        [
            Self::ObsidianIndigo,
            Self::CatppuccinMocha,
            Self::SakuraMidnight,
            Self::NordicLight,
        ]
    }
}

/// Complete design token palette powering every panel, card, badge, and chart.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ThemePalette {
    is_dark: bool,
    bg_canvas: Color32,
    bg_sidebar: Color32,
    bg_surface: Color32,
    bg_elevated: Color32,
    bg_hover: Color32,
    border_subtle: Color32,
    border_strong: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    on_accent: Color32,
    accent_soft: Color32,
    accent_secondary: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    info: Color32,
}

/// Picks crisp dark or white foreground text based on perceived luminance.
fn contrast_text(bg: Color32) -> Color32 {
    let lum = 0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32;
    if lum > 152.0 {
        Color32::from_rgb(17, 17, 27)
    } else {
        Color32::WHITE
    }
}

impl ThemePalette {
    fn from_preset(preset: ThemePreset) -> Self {
        match preset {
            ThemePreset::ObsidianIndigo => Self {
                is_dark: true,
                bg_canvas: Color32::from_rgb(12, 14, 21),
                bg_sidebar: Color32::from_rgb(16, 19, 28),
                bg_surface: Color32::from_rgb(25, 29, 42),
                bg_elevated: Color32::from_rgb(36, 41, 58),
                bg_hover: Color32::from_rgb(47, 47, 63),
                border_subtle: Color32::from_rgb(44, 50, 68),
                border_strong: Color32::from_rgb(56, 68, 96),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(168, 179, 201),
                text_muted: Color32::from_rgb(149, 149, 171),
                accent: Color32::from_rgb(161, 161, 255),
                on_accent: Color32::from_rgb(22, 14, 42),
                accent_soft: Color32::from_rgba_unmultiplied(161, 130, 255, 38),
                accent_secondary: Color32::from_rgb(107, 222, 204),
                success: Color32::from_rgb(79, 210, 175),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                info: Color32::from_rgb(56, 189, 248),
            },
            ThemePreset::CatppuccinMocha => Self {
                is_dark: true,
                bg_canvas: Color32::from_rgb(17, 17, 27),
                bg_sidebar: Color32::from_rgb(24, 24, 37),
                bg_surface: Color32::from_rgb(30, 30, 46),
                bg_elevated: Color32::from_rgb(49, 50, 68),
                bg_hover: Color32::from_rgb(69, 71, 90),
                border_subtle: Color32::from_rgb(56, 58, 78),
                border_strong: Color32::from_rgb(88, 91, 112),
                text_primary: Color32::from_rgb(205, 214, 244),
                text_secondary: Color32::from_rgb(166, 173, 200),
                text_muted: Color32::from_rgb(127, 132, 156),
                accent: Color32::from_rgb(203, 166, 247),
                on_accent: Color32::from_rgb(17, 17, 27),
                accent_soft: Color32::from_rgba_unmultiplied(203, 166, 247, 36),
                accent_secondary: Color32::from_rgb(137, 180, 250),
                success: Color32::from_rgb(166, 227, 161),
                warning: Color32::from_rgb(249, 226, 175),
                danger: Color32::from_rgb(243, 139, 168),
                info: Color32::from_rgb(137, 220, 235),
            },
            ThemePreset::SakuraMidnight => Self {
                is_dark: true,
                bg_canvas: Color32::from_rgb(16, 11, 20),
                bg_sidebar: Color32::from_rgb(23, 15, 29),
                bg_surface: Color32::from_rgb(31, 21, 39),
                bg_elevated: Color32::from_rgb(44, 29, 56),
                bg_hover: Color32::from_rgb(59, 39, 74),
                border_subtle: Color32::from_rgb(63, 41, 79),
                border_strong: Color32::from_rgb(95, 62, 118),
                text_primary: Color32::from_rgb(250, 242, 248),
                text_secondary: Color32::from_rgb(198, 173, 209),
                text_muted: Color32::from_rgb(135, 110, 148),
                accent: Color32::from_rgb(244, 114, 182),
                on_accent: Color32::from_rgb(20, 11, 26),
                accent_soft: Color32::from_rgba_unmultiplied(244, 114, 182, 38),
                accent_secondary: Color32::from_rgb(192, 132, 252),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(251, 113, 133),
                info: Color32::from_rgb(96, 165, 250),
            },
            ThemePreset::NordicLight => Self {
                is_dark: false,
                bg_canvas: Color32::from_rgb(244, 246, 251),
                bg_sidebar: Color32::from_rgb(255, 255, 255),
                bg_surface: Color32::from_rgb(255, 255, 255),
                bg_elevated: Color32::from_rgb(238, 242, 249),
                bg_hover: Color32::from_rgb(227, 233, 245),
                border_subtle: Color32::from_rgb(204, 213, 229),
                border_strong: Color32::from_rgb(152, 167, 189),
                text_primary: Color32::from_rgb(12, 18, 31),
                text_secondary: Color32::from_rgb(40, 54, 75),
                text_muted: Color32::from_rgb(66, 80, 101),
                accent: Color32::from_rgb(59, 48, 190),
                on_accent: Color32::WHITE,
                accent_soft: Color32::from_rgba_unmultiplied(79, 70, 229, 28),
                accent_secondary: Color32::from_rgb(107, 30, 166),
                success: Color32::from_rgb(0, 100, 70),
                warning: Color32::from_rgb(137, 65, 0),
                danger: Color32::from_rgb(170, 22, 42),
                info: Color32::from_rgb(0, 84, 139),
            },
        }
    }

    fn label_size(&self, size: f32) -> f32 {
        if self.is_dark { size } else { (size + 1.5).max(12.5) }
    }

    // A custom pastel profile accent is useful for decoration, but not as ink on white.
    fn profile_ink(&self, accent: Color32) -> Color32 {
        if self.is_dark { accent } else {
            Color32::from_rgb(accent.r().min(95), accent.g().min(73), accent.b().min(132))
        }
    }

    fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        let mut visuals = if self.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.panel_fill = self.bg_canvas;
        visuals.window_fill = self.bg_surface;
        visuals.extreme_bg_color = if self.is_dark {self.bg_canvas}else{self.bg_elevated};
        visuals.hyperlink_color=self.accent;
        visuals.faint_bg_color = self.bg_elevated;
        visuals.override_text_color = Some(self.text_primary);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0_f32, self.border_strong);

        visuals.selection.bg_fill = self.accent_soft;
        visuals.selection.stroke = Stroke::new(1.2_f32, self.accent);

        visuals.widgets.noninteractive.bg_fill = self.bg_surface;
        visuals.widgets.noninteractive.weak_bg_fill = self.bg_surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

        visuals.widgets.inactive.bg_fill = self.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = self.bg_elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32,self.border_subtle);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

        visuals.widgets.hovered.bg_fill = self.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = self.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, self.text_primary);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, self.text_primary);
        visuals.widgets.active.weak_bg_fill=self.bg_hover;
        visuals.widgets.active.corner_radius = CornerRadius::same(8);

        if !self.is_dark {
            visuals.hyperlink_color = self.info;
            // Ordinary pressed buttons keep the same dark text as idle ones.
            visuals.widgets.active.weak_bg_fill = self.bg_hover;
            visuals.widgets.active.bg_fill = self.bg_hover;
            visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, self.text_primary);
        }
        // Restore the original typography when switching back to a dark preset.
        let defaults = egui::Style::default();
        for (kind, size) in [
            (egui::TextStyle::Body, 14.5),
            (egui::TextStyle::Button, 14.0),
            (egui::TextStyle::Small, 12.5),
        ] {
            let mut font = kind.resolve(&defaults);
            font.size = size;
            style.text_styles.insert(kind, font);
        }
        // Covers already have placeholders. An egui spinner can extend past a narrow poster.
        visuals.image_loading_spinners = false;
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.spacing.window_margin = Margin::same(20);

        style.spacing.scroll.bar_width = 7.0;
        style.spacing.scroll.floating = true;

        ctx.set_style(style);
    }
}

// ============================================================================
// SECTION 2: CORE DATA MODELS (1:1 WITH TAIGA)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum ListStatus {
    Watching,
    Completed,
    OnHold,
    Dropped,
    PlanToWatch,
}

impl ListStatus {
    fn all() -> [Self; 5] {
        [
            Self::Watching,
            Self::Completed,
            Self::OnHold,
            Self::Dropped,
            Self::PlanToWatch,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Watching => "Watching",
            Self::Completed => "Completed",
            Self::OnHold => "On Hold",
            Self::Dropped => "Dropped",
            Self::PlanToWatch => "Plan to Watch",
        }
    }

    fn color(self, p: &ThemePalette) -> Color32 {
        match self {
            Self::Watching => p.success,
            Self::Completed => p.accent,
            Self::OnHold => p.warning,
            Self::Dropped => p.danger,
            Self::PlanToWatch => p.info,
        }
    }

    fn to_anilist(self) -> &'static str {
        match self {
            Self::Watching => "CURRENT",
            Self::Completed => "COMPLETED",
            Self::OnHold => "PAUSED",
            Self::Dropped => "DROPPED",
            Self::PlanToWatch => "PLANNING",
        }
    }

    fn from_anilist(s: &str) -> Self {
        match s {
            "CURRENT" | "REPEATING" => Self::Watching,
            "COMPLETED" => Self::Completed,
            "PAUSED" => Self::OnHold,
            "DROPPED" => Self::Dropped,
            _ => Self::PlanToWatch,
        }
    }

    fn from_mal(s: &str) -> Self {
        match s {
            "watching" => Self::Watching,
            "completed" => Self::Completed,
            "on_hold" => Self::OnHold,
            "dropped" => Self::Dropped,
            _ => Self::PlanToWatch,
        }
    }

    fn to_mal(self) -> &'static str {
        match self {
            Self::Watching => "watching",
            Self::Completed => "completed",
            Self::OnHold => "on_hold",
            Self::Dropped => "dropped",
            Self::PlanToWatch => "plan_to_watch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum AnimeFormat {
    Tv,
    Movie,
    Ova,
    Ona,
    Special,
    Music,
}

impl AnimeFormat {
    fn label(self) -> &'static str {
        match self {
            Self::Tv => "TV",
            Self::Movie => "Movie",
            Self::Ova => "OVA",
            Self::Ona => "ONA",
            Self::Special => "Special",
            Self::Music => "Music",
        }
    }

    fn from_str_loose(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "TV" | "TV_SHORT" => Self::Tv,
            "MOVIE" => Self::Movie,
            "OVA" => Self::Ova,
            "ONA" => Self::Ona,
            "MUSIC" => Self::Music,
            _ => Self::Special,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum AiringStatus {
    Airing,
    Finished,
    NotYetAired,
}

impl AiringStatus {
    fn label(self) -> &'static str {
        match self {
            Self::Airing => "Airing",
            Self::Finished => "Finished",
            Self::NotYetAired => "Upcoming",
        }
    }

    fn from_str_loose(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "RELEASING" | "CURRENTLY_AIRING" | "CURRENT" => Self::Airing,
            "NOT_YET_RELEASED" | "NOT_YET_AIRED" | "UPCOMING" => Self::NotYetAired,
            _ => Self::Finished,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum SyncService {
    AniList,
    MyAnimeList,
    Kitsu,
}

impl SyncService {
    fn label(self) -> &'static str {
        match self {
            Self::AniList => "AniList",
            Self::MyAnimeList => "MyAnimeList",
            Self::Kitsu => "Kitsu",
        }
    }

    fn all() -> [Self; 3] {
        [Self::AniList, Self::MyAnimeList, Self::Kitsu]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum TitleLanguage {
    Romaji,
    English,
    Native,
}

impl TitleLanguage {
    fn label(self) -> &'static str {
        match self {
            Self::Romaji => "Romaji",
            Self::English => "English",
            Self::Native => "Native (Japanese)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum AnimeSeason {
    Winter,
    Spring,
    Summer,
    Fall,
}

impl AnimeSeason {
    fn all() -> [Self; 4] {
        [Self::Winter, Self::Spring, Self::Summer, Self::Fall]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Winter => "Winter",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Fall => "Fall",
        }
    }

    fn to_anilist(self) -> &'static str {
        match self {
            Self::Winter => "WINTER",
            Self::Spring => "SPRING",
            Self::Summer => "SUMMER",
            Self::Fall => "FALL",
        }
    }

    fn current() -> (Self, i32) {
        let now = Local::now();
        let season = match now.month() {
            1..=3 => Self::Winter,
            4..=6 => Self::Spring,
            7..=9 => Self::Summer,
            _ => Self::Fall,
        };
        (season, now.year())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct AnimeEntry {
    id: u64,
    anilist_id: Option<u64>,
    mal_id: Option<u64>,
    kitsu_id: Option<String>,
    title_romaji: String,
    title_english: Option<String>,
    title_native: Option<String>,
    synonyms: Vec<String>,
    #[serde(default)]
    achievement_tags: Vec<String>,
    user_synonyms: Vec<String>,
    format: AnimeFormat,
    airing_status: AiringStatus,
    total_episodes: u32,
    episode_duration_mins: u32,
    season: String,
    year: i32,
    mean_score: f32,
    genres: Vec<String>,
    studios: Vec<String>,
    synopsis: String,
    cover_url: String,
    list_status: ListStatus,
    watched_episodes: u32,
    user_score: u32,
    rewatching: bool,
    rewatch_count: u32,
    start_date: String,
    finish_date: String,
    notes: String,
    last_updated: DateTime<Utc>,
    local_folder: Option<String>,
    local_episodes: BTreeMap<u32, String>,
}

impl AnimeEntry {
    fn display_title(&self, lang: TitleLanguage) -> &str {
        match lang {
            TitleLanguage::Romaji => &self.title_romaji,
            TitleLanguage::English => self
                .title_english
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&self.title_romaji),
            TitleLanguage::Native => self
                .title_native
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&self.title_romaji),
        }
    }

    fn all_searchable_titles(&self) -> Vec<&str> {
        let mut out = vec![self.title_romaji.as_str()];
        if let Some(ref e) = self.title_english {
            if !e.is_empty() {
                out.push(e.as_str());
            }
        }
        if let Some(ref n) = self.title_native {
            if !n.is_empty() {
                out.push(n.as_str());
            }
        }
        for s in &self.synonyms {
            out.push(s.as_str());
        }
        for s in &self.user_synonyms {
            out.push(s.as_str());
        }
        out
    }

    fn progress_ratio(&self) -> f32 {
        if self.total_episodes > 0 {
            (self.watched_episodes as f32 / self.total_episodes as f32).clamp(0.0, 1.0)
        } else if self.watched_episodes > 0 {
            (self.watched_episodes as f32 / (self.watched_episodes as f32 + 4.0)).clamp(0.0, 0.92)
        } else {
            0.0
        }
    }

    fn availability_ratio(&self) -> f32 {
        let max_avail = self.local_episodes.keys().copied().max().unwrap_or(0);
        if max_avail == 0 {
            return 0.0;
        }
        if self.total_episodes > 0 {
            (max_avail as f32 / self.total_episodes as f32).clamp(0.0, 1.0)
        } else {
            (max_avail as f32 / (max_avail.max(self.watched_episodes) as f32 + 4.0))
                .clamp(0.0, 0.95)
        }
    }

    fn next_unwatched_local_file(&self) -> Option<(u32, &String)> {
        let next_ep = self.watched_episodes + 1;
        if let Some(path) = self.local_episodes.get(&next_ep) {
            return Some((next_ep, path));
        }
        self.local_episodes
            .iter()
            .find(|(&ep, _)| ep > self.watched_episodes)
            .map(|(&ep, p)| (ep, p))
    }

    fn service_url(&self, service: SyncService) -> String {
        match service {
            SyncService::AniList => {
                if let Some(id) = self.anilist_id {
                    format!("https://anilist.co/anime/{}", id)
                } else {
                    format!(
                        "https://anilist.co/search/anime?search={}",
                        url_encode(&self.title_romaji)
                    )
                }
            }
            SyncService::MyAnimeList => {
                if let Some(id) = self.mal_id {
                    format!("https://myanimelist.net/anime/{}", id)
                } else {
                    format!(
                        "https://myanimelist.net/anime.php?q={}",
                        url_encode(&self.title_romaji)
                    )
                }
            }
            SyncService::Kitsu => {
                if let Some(ref id) = self.kitsu_id {
                    format!("https://kitsu.app/anime/{}", id)
                } else {
                    format!(
                        "https://kitsu.app/anime?text={}",
                        url_encode(&self.title_romaji)
                    )
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CatalogAnime {
    anilist_id: u64,
    mal_id: Option<u64>,
    title_romaji: String,
    title_english: Option<String>,
    title_native: Option<String>,
    format: AnimeFormat,
    airing_status: AiringStatus,
    total_episodes: u32,
    duration_mins: u32,
    season: String,
    year: i32,
    mean_score: f32,
    genres: Vec<String>,
    studios: Vec<String>,
    synopsis: String,
    cover_url: String,
}

impl CatalogAnime {
    fn into_anime_entry(self, status: ListStatus) -> AnimeEntry {
        let today = Local::now().format("%Y-%m-%d").to_string();
        AnimeEntry {
            id: self.anilist_id,
            anilist_id: Some(self.anilist_id),
            mal_id: self.mal_id,
            kitsu_id: None,
            title_romaji: self.title_romaji,
            title_english: self.title_english,
            title_native: self.title_native,
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: self.format,
            airing_status: self.airing_status,
            total_episodes: self.total_episodes,
            episode_duration_mins: if self.duration_mins == 0 { 24 } else { self.duration_mins },
            season: self.season,
            year: self.year,
            mean_score: self.mean_score,
            genres: self.genres,
            studios: self.studios,
            synopsis: self.synopsis,
            cover_url: self.cover_url,
            list_status: status,
            watched_episodes: if status == ListStatus::Completed && self.total_episodes > 0 {
                self.total_episodes
            } else {
                0
            },
            user_score: 0,
            rewatching: false,
            rewatch_count: 0,
            start_date: if status == ListStatus::Watching {
                today
            } else {
                String::new()
            },
            finish_date: String::new(),
            notes: String::new(),
            last_updated: Utc::now(),
            local_folder: None,
            local_episodes: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryEvent {
    timestamp: DateTime<Utc>,
    anime_id: u64,
    anime_title: String,
    action: String,
    detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SyncQueueItem {
    id: u64,
    anime_id: u64,
    anime_title: String,
    status: ListStatus,
    episode: u32,
    score: u32,
    notes: String,
    queued_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AnimeRelation {
    source_title: String,
    source_ep_start: u32,
    source_ep_end: u32,
    target_title: String,
    target_ep_offset: i32,
    enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum FilterAction {
    Select,
    Discard,
    Prefer,
}

impl FilterAction {
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Discard => "Discard",
            Self::Prefer => "Prefer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum FilterField {
    FansubGroup,
    Resolution,
    TitleContains,
    VideoTerm,
    MinSeeders,
    OnlyWatching,
    OnlyUnwatchedEpisode,
}

impl FilterField {
    fn label(self) -> &'static str {
        match self {
            Self::FansubGroup => "Fansub Group",
            Self::Resolution => "Resolution",
            Self::TitleContains => "Title Contains",
            Self::VideoTerm => "Video Term",
            Self::MinSeeders => "Min Seeders",
            Self::OnlyWatching => "Anime Status is Watching",
            Self::OnlyUnwatchedEpisode => "Episode > Watched",
        }
    }

    fn all() -> [Self; 7] {
        [
            Self::FansubGroup,
            Self::Resolution,
            Self::TitleContains,
            Self::VideoTerm,
            Self::MinSeeders,
            Self::OnlyWatching,
            Self::OnlyUnwatchedEpisode,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TorrentFilter {
    id: u64,
    name: String,
    enabled: bool,
    action: FilterAction,
    field: FilterField,
    value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TorrentState {
    Normal,
    Selected,
    Preferred,
    Discarded,
    Downloaded,
}

#[derive(Debug, Clone)]
struct TorrentItem {
    guid: String,
    raw_title: String,
    link: String,
    magnet: String,
    pub_date: String,
    size: String,
    seeders: u32,
    leechers: u32,
    parsed: ParsedMedia,
    matched_anime_id: Option<u64>,
    matched_anime_title: Option<String>,
    state: TorrentState,
    checked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ListViewMode {
    PosterGrid,
    CompactTable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppSettings {
    #[serde(default)]
    design: appearance::Design,
    #[serde(default)]
    player: watch::Player,
    #[serde(default)]
    for_you_filters_collapsed: bool,
    theme: ThemePreset,
    title_language: TitleLanguage,
    default_list_view: ListViewMode,
    active_service: SyncService,
    anilist_username: String,
    anilist_token: String,
    mal_username: String,
    mal_token: String,
    kitsu_username: String,
    kitsu_token: String,
    auto_sync_on_startup: bool,
    library_folders: Vec<String>,
    video_extensions: Vec<String>,
    auto_scan_library: bool,
    enable_recognition: bool,
    recognition_interval_secs: u64,
    auto_update_delay_secs: u64,
    auto_update_enabled: bool,
    monitored_players: Vec<String>,
    rss_feed_url: String,
    torrent_auto_download: bool,
    torrent_client_path: String,
    torrent_client_args: String,
    discord_rpc_enabled: bool,
    discord_show_episode: bool,
    discord_show_timestamp: bool,
    #[serde(default)]
    discord_options: discord::Options,
    http_share_enabled: bool,
    http_share_url: String,
    http_share_template: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            design:Default::default(),
            player: watch::Player::default(),
            for_you_filters_collapsed: false,
            theme: ThemePreset::ObsidianIndigo,
            title_language: TitleLanguage::English,
            default_list_view: ListViewMode::PosterGrid,
            active_service: SyncService::AniList,
            anilist_username: String::new(),
            anilist_token: String::new(),
            mal_username: String::new(),
            mal_token: String::new(),
            kitsu_username: String::new(),
            kitsu_token: String::new(),
            auto_sync_on_startup: false,
            library_folders: Vec::new(),
            video_extensions: vec![
                "mkv".into(),
                "mp4".into(),
                "avi".into(),
                "webm".into(),
                "m4v".into(),
            ],
            auto_scan_library: true,
            enable_recognition: true,
            recognition_interval_secs: 3,
            auto_update_delay_secs: 120,
            auto_update_enabled: true,
            monitored_players: vec![
                "mpv".into(),
                "vlc".into(),
                "mpc-hc".into(),
                "mpc-be".into(),
                "potplayer".into(),
                "smplayer".into(),
                "iina".into(),
                "celluloid".into(),
                "kodi".into(),
                "plex".into(),
            ],
            rss_feed_url: "https://nyaa.si/?page=rss&c=1_2&f=0".into(),
            torrent_auto_download: false,
            torrent_client_path: String::new(),
            torrent_client_args: "\"%file%\"".into(),
            discord_rpc_enabled: true,
            discord_show_episode: true,
            discord_show_timestamp: true,
            discord_options: Default::default(),
            http_share_enabled: false,
            http_share_url: String::new(),
            http_share_template:
                r#"{"content":"Watching %title% — Episode %episode%/%total% via TaigaRS"}"#.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedState {
    #[serde(default)]
    library_owner:String,
    #[serde(default)]
    demo_library: bool,
    settings: AppSettings,
    anime_list: Vec<AnimeEntry>,
    history: Vec<HistoryEvent>,
    sync_queue: Vec<SyncQueueItem>,
    torrent_filters: Vec<TorrentFilter>,
    anime_relations: Vec<AnimeRelation>,
    downloaded_guids: HashSet<String>,
}

// ============================================================================
// SECTION 3: ANITOMY LIBRARY MATCHING
// ============================================================================

fn cover_accent(ctx:&egui::Context,url:&str)->Option<[u8;3]>{
    if url.is_empty(){return None}
    let key=egui::Id::new(("cover_accent",url));
    if let Some(rgb)=ctx.data(|d|d.get_temp::<[u8;3]>(key)){return Some(rgb);}
    let egui::load::ImagePoll::Ready{image}=ctx.try_load_image(url,egui::load::SizeHint::default()).ok()? else{return None};
    let mut sum=[0u64;3];let mut weight=0;
    for c in image.pixels.iter().step_by((image.pixels.len()/1600).max(1)){
        let rgb=[c.r(),c.g(),c.b()];let w=(1+u64::from(rgb.iter().max()? - rgb.iter().min()?)).pow(2);
        weight+=w;for i in 0..3{sum[i]+=w*rgb[i] as u64;}
    }
    let rgb=sum.map(|n|(95+n*160/weight.max(1)/255)as u8);
    ctx.data_mut(|d|d.insert_temp(key,rgb));Some(rgb)
}

fn normalize_title_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn title_similarity(a: &str, b: &str) -> f32 {
    let na = normalize_title_key(a);
    let nb = normalize_title_key(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    if na.contains(&nb) || nb.contains(&na) {
        let ratio = na.len().min(nb.len()) as f32 / na.len().max(nb.len()) as f32;
        if ratio >= 0.55 {
            return 0.85 + 0.14 * ratio;
        }
    }

    let ta: HashSet<&str> = na.split_whitespace().collect();
    let tb: HashSet<&str> = nb.split_whitespace().collect();
    let inter_tok = ta.intersection(&tb).count() as f32;
    let union_tok = ta.union(&tb).count().max(1) as f32;
    let tok_score = inter_tok / union_tok;

    let bigrams = |s: &str| -> Vec<(char, char)> {
        let chars: Vec<char> = s.chars().collect();
        if chars.len() < 2 {
            return Vec::new();
        }
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let ba = bigrams(&na);
    let mut bb = bigrams(&nb);
    let bb_len = bb.len();
    let mut matches = 0usize;
    for bg in &ba {
        if let Some(pos) = bb.iter().position(|x| x == bg) {
            matches += 1;
            bb.swap_remove(pos);
        }
    }
    let dice = if ba.is_empty() && nb.len() < 2 {
        0.0
    } else {
        (2.0 * matches as f32) / (ba.len() + bb_len).max(1) as f32
    };

    (tok_score * 0.45 + dice * 0.55).clamp(0.0, 1.0)
}

fn apply_anime_relations(
    parsed: &ParsedMedia,
    relations: &[AnimeRelation],
) -> (String, Option<u32>, bool) {
    let mut title = parsed.anime_title.clone();
    let mut ep = parsed.episode_number;
    let mut redirected = false;

    if let Some(ep_num) = ep {
        for rel in relations.iter().filter(|r| r.enabled) {
            if title_similarity(&title, &rel.source_title) >= 0.78
                && ep_num >= rel.source_ep_start
                && ep_num <= rel.source_ep_end
            {
                let adjusted = ep_num.saturating_add_signed(rel.target_ep_offset).max(1);
                title = rel.target_title.clone();
                ep = Some(adjusted);
                redirected = true;
                break;
            }
        }
    }

    (title, ep, redirected)
}

fn match_anime_in_library<'a>(
    parsed: &ParsedMedia,
    library: &'a [AnimeEntry],
    relations: &[AnimeRelation],
) -> Option<(&'a AnimeEntry, Option<u32>, f32, bool)> {
    let (effective_title, effective_ep, redirected) = apply_anime_relations(parsed, relations);
    if effective_title.trim().is_empty() {
        return None;
    }
    let season_titles = if redirected {
        None
    } else {
        parsed.season_titles().map(|titles| {
            titles.iter().map(|title| normalize_title_key(title)).collect::<HashSet<_>>()
        })
    };
    let mut best: Option<(&AnimeEntry, f32)> = None;

    for anime in library {
        let mut max_sim = 0.0f32;
        for candidate in anime.all_searchable_titles() {
            let sim = if let Some(titles) = &season_titles {
                if titles.contains(&normalize_title_key(candidate)) {
                    1.0
                } else {
                    continue;
                }
            } else {
                title_similarity(&effective_title, candidate)
            };
            if sim > max_sim {
                max_sim = sim;
            }
        }
        if let Some(ep) = effective_ep {
            if anime.total_episodes > 0 && ep <= anime.total_episodes {
                max_sim = (max_sim + 0.03).min(1.0);
            }
        }
        if max_sim >= 0.62 && best.map(|(_, s)| max_sim > s).unwrap_or(true) {
            best = Some((anime, max_sim));
        }
    }

    best.map(|(anime, score)| {
        let episode = parsed.trackable_episode(effective_ep, anime);
        (anime, episode, score, redirected)
    })
}

// ============================================================================
// SECTION 4: ANISTHESIA-RS — BACKGROUND MEDIA PLAYER DETECTOR
// ============================================================================

#[derive(Debug, Clone)]
struct DetectedPlayback {
    player_name: String,
    parsed: ParsedMedia,
    detected_at: Instant,
}

fn spawn_media_detector(
    tx: Sender<WorkerEvent>,
    enabled: Arc<AtomicBool>,
    players: Arc<Mutex<Vec<String>>>,
    interval_secs: Arc<Mutex<u64>>,
) {
    thread::spawn(move || {
        let mut sys = System::new();
        let mut last_signature: Option<String> = None;

        loop {
            let sleep_s = *interval_secs.lock().unwrap_or_else(|e| e.into_inner());
            thread::sleep(Duration::from_secs(sleep_s.clamp(1, 30)));

            if !enabled.load(Ordering::Relaxed) {
                if last_signature.is_some() {
                    last_signature = None;
                    let _ = tx.send(WorkerEvent::MediaStopped);
                }
                continue;
            }

            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
            );

            let monitored = players.lock().map(|g| g.clone()).unwrap_or_default();
            let mut found: Option<(String, String)> = None;

            for (_pid, proc_info) in sys.processes() {
                let pname = proc_info.name().to_string_lossy().to_lowercase();
                let matched_player = monitored
                    .iter()
                    .find(|m| pname.contains(&m.to_lowercase()));

                if let Some(player_label) = matched_player {
                    // Quick Watch has its own player signal. Do not parse stream
                    // URLs as local files or count them as automatic list updates.
                    if proc_info.cmd().iter().any(|arg| arg == "--script=taiga_player.lua") {
                        continue;
                    }
                    for arg in proc_info.cmd().iter().skip(1) {
                        let arg_str = arg.to_string_lossy().to_string();
                        let lower = arg_str.to_lowercase();
                        if lower.ends_with(".mkv")
                            || lower.ends_with(".mp4")
                            || lower.ends_with(".avi")
                            || lower.ends_with(".webm")
                            || lower.ends_with(".m4v")
                        {
                            found = Some((player_label.clone(), arg_str));
                            break;
                        }
                    }
                }
                if found.is_some() {
                    break;
                }
            }

            match found {
                Some((player_name, raw_source)) => {
                    let sig = format!("{}::{}", player_name, raw_source);
                    if last_signature.as_deref() != Some(&sig) {
                        last_signature = Some(sig);
                        let parsed = parse_anime_filename(&raw_source);
                        let _ = tx.send(WorkerEvent::MediaDetected(DetectedPlayback {
                            player_name,
                            parsed,
                            detected_at: Instant::now(),
                        }));
                    }
                }
                None => {
                    if last_signature.is_some() {
                        last_signature = None;
                        let _ = tx.send(WorkerEvent::MediaStopped);
                    }
                }
            }
        }
    });
}

// ============================================================================
// SECTION 5: LIVE BACKEND WORKER (ANILIST / MAL / KITSU / RSS / SCANNER)
// ============================================================================

enum WorkerCommand {
    HomeFeed(Vec<u64>, bool),
    SyncServiceList {
        service: SyncService,
        username: String,
        token: String,
    },
    PushQueue {
        service: SyncService,
        token: String,
        items: Vec<SyncQueueItem>,
    },
    SearchCatalog {
        query: String,
    },
    FetchSeason {
        season: AnimeSeason,
        year: i32,
    },
    FetchRssFeed {
        url: String,
    },
    ScanLocalFolders {
        folders: Vec<String>,
        extensions: Vec<String>,
    },
    SendHttpShare {
        url: String,
        payload: String,
    },
}

enum WorkerEvent {
    HomeFeed(Result<home::Feed,String>),
    MediaDetected(DetectedPlayback),
    MediaStopped,
    SyncedList {
        service: SyncService,
        entries: Vec<AnimeEntry>,
    },
    QueuePushed {
        synced_ids: Vec<u64>,
        summary: String,
    },
    CatalogSearchResults(String,Vec<CatalogAnime>),
    SeasonResults {
        season: AnimeSeason,
        year: i32,
        items: Vec<CatalogAnime>,
    },
    RssItemsFetched(Vec<RawRssItem>),
    LocalFilesScanned(Vec<(String, ParsedMedia)>),
    Toast {
        kind: ToastKind,
        message: String,
    },
    BusyFinished(String),
}

#[derive(Debug, Clone)]
struct RawRssItem {
    guid: String,
    title: String,
    link: String,
    magnet: String,
    pub_date: String,
    size: String,
    seeders: u32,
    leechers: u32,
}

fn spawn_backend_worker(rx: Receiver<WorkerCommand>, tx: Sender<WorkerEvent>) {
    thread::spawn(move || {
        let client = reqwest::blocking::Client::builder()
            .user_agent("TaigaRS/2.0 (Rust Anime Tracker)")
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());

        while let Ok(cmd) = rx.recv() {
            match cmd {
                WorkerCommand::HomeFeed(ids, discover) => {
                    let _ = tx.send(WorkerEvent::HomeFeed(home::fetch(&client,ids,discover)));
                }
                WorkerCommand::SyncServiceList {
                    service,
                    username,
                    token,
                } => {
                    let res = match service {
                        SyncService::AniList => fetch_anilist_user_list(&client, &username, &token),
                        SyncService::MyAnimeList => fetch_mal_user_list(&client, &username, &token),
                        SyncService::Kitsu => fetch_kitsu_user_list(&client, &username),
                    };
                    match res {
                        Ok(entries) => {
                            let count = entries.len();
                            let _ = tx.send(WorkerEvent::SyncedList { service, entries });
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Success,
                                message: format!(
                                    "Synced {} anime from {} ({})",
                                    count,
                                    service.label(),
                                    username
                                ),
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Error,
                                message: format!("{} sync failed: {}", service.label(), err),
                            });
                        }
                    }
                    let _ = tx.send(WorkerEvent::BusyFinished("sync".into()));
                }

                WorkerCommand::PushQueue {
                    service,
                    token,
                    items,
                } => {
                    let mut synced_ids = Vec::new();
                    let mut failures = 0usize;

                    for item in &items {
                        let ok = match service {
                            SyncService::AniList => {
                                push_anilist_entry(&client, &token, item).is_ok()
                            }
                            SyncService::MyAnimeList => {
                                push_mal_entry(&client, &token, item).is_ok()
                            }
                            SyncService::Kitsu => !token.trim().is_empty(),
                        };
                        if ok {
                            synced_ids.push(item.id);
                        } else {
                            failures += 1;
                        }
                    }

                    let summary = if failures == 0 {
                        format!(
                            "Pushed {} queued update(s) to {}",
                            synced_ids.len(),
                            service.label()
                        )
                    } else {
                        format!(
                            "Pushed {}, {} failed (verify OAuth token in Settings)",
                            synced_ids.len(),
                            failures
                        )
                    };
                    let _ = tx.send(WorkerEvent::QueuePushed {
                        synced_ids,
                        summary,
                    });
                    let _ = tx.send(WorkerEvent::BusyFinished("sync".into()));
                }

                WorkerCommand::SearchCatalog { query } => {
                    match search_anilist_catalog(&client, &query) {
                        Ok(items) => {
                            let _ = tx.send(WorkerEvent::CatalogSearchResults(query,items));
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Error,
                                message: format!("Search failed: {}", e),
                            });
                        }
                    }
                    let _ = tx.send(WorkerEvent::BusyFinished("search".into()));
                }

                WorkerCommand::FetchSeason { season, year } => {
                    match fetch_anilist_season(&client, season, year) {
                        Ok(items) => {
                            let count = items.len();
                            let _ = tx.send(WorkerEvent::SeasonResults {
                                season,
                                year,
                                items,
                            });
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Info,
                                message: format!(
                                    "Loaded {} titles for {} {}",
                                    count,
                                    season.label(),
                                    year
                                ),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Error,
                                message: format!("Season fetch failed: {}", e),
                            });
                        }
                    }
                    let _ = tx.send(WorkerEvent::BusyFinished("season".into()));
                }

                WorkerCommand::FetchRssFeed { url } => {
                    match fetch_rss_feed(&client, &url) {
                        Ok(items) => {
                            let count = items.len();
                            let _ = tx.send(WorkerEvent::RssItemsFetched(items));
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Success,
                                message: format!("Fetched {} torrent releases from RSS", count),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Error,
                                message: format!("RSS fetch failed: {}", e),
                            });
                        }
                    }
                    let _ = tx.send(WorkerEvent::BusyFinished("rss".into()));
                }

                WorkerCommand::ScanLocalFolders {
                    folders,
                    extensions,
                } => {
                    let ext_set: HashSet<String> =
                        extensions.iter().map(|s| s.to_lowercase()).collect();
                    let mut scanned = Vec::new();
                    for folder in &folders {
                        scan_dir_recursive(Path::new(folder), &ext_set, &mut scanned, 0);
                    }
                    let total = scanned.len();
                    let _ = tx.send(WorkerEvent::LocalFilesScanned(scanned));
                    let _ = tx.send(WorkerEvent::Toast {
                        kind: ToastKind::Success,
                        message: format!(
                            "Library scan complete: {} video file(s) indexed",
                            total
                        ),
                    });
                    let _ = tx.send(WorkerEvent::BusyFinished("scan".into()));
                }

                WorkerCommand::SendHttpShare { url, payload } => {
                    let res = client
                        .post(&url)
                        .header("Content-Type", "application/json")
                        .body(payload)
                        .send();
                    match res {
                        Ok(resp) if resp.status().is_success() => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Success,
                                message: "Shared update to HTTP webhook!".into(),
                            });
                        }
                        Ok(resp) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Warning,
                                message: format!("Webhook returned HTTP {}", resp.status()),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Toast {
                                kind: ToastKind::Error,
                                message: format!("Webhook error: {}", e),
                            });
                        }
                    }
                }
            }
        }
    });
}

fn scan_dir_recursive(
    dir: &Path,
    ext_set: &HashSet<String>,
    out: &mut Vec<(String, ParsedMedia)>,
    depth: usize,
) {
    if depth > 6 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir_recursive(&path, ext_set, out, depth + 1);
        } else if path.is_file() {
            if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                if ext_set.contains(&ext.to_lowercase()) {
                    let full = path.to_string_lossy().to_string();
                    let parsed = parse_anime_filename(&full);
                    out.push((full, parsed));
                }
            }
        }
    }
}

// --- AniList GraphQL Integration ---

fn fetch_anilist_user_list(
    client: &reqwest::blocking::Client,
    username: &str,
    token: &str,
) -> Result<Vec<AnimeEntry>, String> {
    if username.trim().is_empty() {
        return Err("Enter your AniList username in Settings first.".into());
    }

    let query = r#"
    query ($userName: String) {
      MediaListCollection(userName: $userName, type: ANIME) {
        lists {
          entries {
            status
            score(format: POINT_100)
            startedAt { year month day }
            completedAt { year month day }
            progress
            repeat
            notes
            updatedAt
            media {
              id
              idMal
              title { romaji english native }
              synonyms
              format
              status
              episodes
              duration
              season
              seasonYear
              averageScore
              genres
              tags { name }
              studios(isMain: true) { nodes { name } }
              description(asHtml: false)
              coverImage { large }
            }
          }
        }
      }
    }
    "#;

    let body = serde_json::json!({
        "query": query,
        "variables": { "userName": username.trim() }
    });

    let mut req = client.post("https://graphql.anilist.co").json(&body);
    if !token.trim().is_empty() {
        req = req.bearer_auth(token.trim());
    }

    let resp = req.send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    if let Some(errs) = val.get("errors") {
        return Err(errs.to_string());
    }

    let mut result = Vec::new();
    let mut seen = HashSet::new();
    let lists = val["data"]["MediaListCollection"]["lists"]
        .as_array()
        .ok_or_else(|| "User list not found or private".to_string())?;

    for list in lists {
        if let Some(entries) = list["entries"].as_array() {
            for e in entries {
                let m = &e["media"];
                let id = m["id"].as_u64().unwrap_or(0);
                if id == 0 || !seen.insert(id) {
                    continue;
                }
                let status = ListStatus::from_anilist(e["status"].as_str().unwrap_or("PLANNING"));
                let rewatching = e["status"].as_str() == Some("REPEATING");
                let updated_ts = e["updatedAt"].as_i64().unwrap_or(0);
                let updated = DateTime::from_timestamp(updated_ts, 0).unwrap_or_else(Utc::now);

                result.push(AnimeEntry {
                    id,
                    anilist_id: Some(id),
                    mal_id: m["idMal"].as_u64(),
                    kitsu_id: None,
                    title_romaji: m["title"]["romaji"].as_str().unwrap_or("Unknown").into(),
                    title_english: m["title"]["english"].as_str().map(|s| s.to_string()),
                    title_native: m["title"]["native"].as_str().map(|s| s.to_string()),
                    synonyms: m["synonyms"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    achievement_tags: m["tags"].as_array().into_iter().flatten()
                        .filter_map(|t|t["name"].as_str()).filter(|n|matches!(*n,"Girls' Love"|"Boys' Love"|"Tragedy"|"Isekai")).map(String::from).collect(),
                    user_synonyms: Vec::new(),
                    format: AnimeFormat::from_str_loose(m["format"].as_str().unwrap_or("TV")),
                    airing_status: AiringStatus::from_str_loose(
                        m["status"].as_str().unwrap_or("FINISHED"),
                    ),
                    total_episodes: m["episodes"].as_u64().unwrap_or(0) as u32,
                    episode_duration_mins: m["duration"].as_u64().unwrap_or(24) as u32,
                    season: m["season"].as_str().unwrap_or("").to_string(),
                    year: m["seasonYear"].as_i64().unwrap_or(0) as i32,
                    mean_score: m["averageScore"].as_f64().unwrap_or(0.0) as f32 / 10.0,
                    genres: m["genres"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    studios: m["studios"]["nodes"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v["name"].as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    synopsis: clean_html_tags(m["description"].as_str().unwrap_or("")),
                    cover_url: m["coverImage"]["large"].as_str().unwrap_or("").to_string(),
                    list_status: status,
                    watched_episodes: e["progress"].as_u64().unwrap_or(0) as u32,
                    user_score: e["score"].as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32,
                    rewatching,
                    rewatch_count: e["repeat"].as_u64().unwrap_or(0) as u32,
                    start_date: stats::anilist_date(&e["startedAt"]),
                    finish_date: stats::anilist_date(&e["completedAt"]),
                    notes: e["notes"].as_str().unwrap_or("").to_string(),
                    last_updated: updated,
                    local_folder: None,
                    local_episodes: BTreeMap::new(),
                });
            }
        }
    }

    Ok(result)
}

fn push_anilist_entry(
    client: &reqwest::blocking::Client,
    token: &str,
    item: &SyncQueueItem,
) -> Result<(), String> {
    if token.trim().is_empty() {
        return Err("AniList OAuth token required for write sync".into());
    }
    let mutation = r#"
    mutation ($mediaId: Int, $status: MediaListStatus, $progress: Int, $scoreRaw: Int, $notes: String) {
      SaveMediaListEntry(mediaId: $mediaId, status: $status, progress: $progress, scoreRaw: $scoreRaw, notes: $notes) {
        id
      }
    }
    "#;
    let body = serde_json::json!({
        "query": mutation,
        "variables": {
            "mediaId": item.anime_id,
            "status": item.status.to_anilist(),
            "progress": item.episode,
            "scoreRaw": item.score,
            "notes": item.notes,
        }
    });
    let resp = client
        .post("https://graphql.anilist.co")
        .bearer_auth(token.trim())
        .json(&body)
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

fn search_anilist_catalog(
    client: &reqwest::blocking::Client,
    query_str: &str,
) -> Result<Vec<CatalogAnime>, String> {
    let query = r#"
    query ($search: String) {
      Page(page: 1, perPage: 24) {
        media(search: $search, type: ANIME, sort: POPULARITY_DESC) {
          id
          idMal
          title { romaji english native }
          format
          status
          episodes
          duration
          season
          seasonYear
          averageScore
          genres
          studios(isMain: true) { nodes { name } }
          description(asHtml: false)
          coverImage { large }
        }
      }
    }
    "#;
    let body = serde_json::json!({
        "query": query,
        "variables": { "search": query_str }
    });
    parse_anilist_catalog_response(client, body)
}

fn fetch_anilist_season(
    client: &reqwest::blocking::Client,
    season: AnimeSeason,
    year: i32,
) -> Result<Vec<CatalogAnime>, String> {
    let query = r#"
    query ($season: MediaSeason, $seasonYear: Int) {
      Page(page: 1, perPage: 36) {
        media(season: $season, seasonYear: $seasonYear, type: ANIME, sort: POPULARITY_DESC) {
          id
          idMal
          title { romaji english native }
          format
          status
          episodes
          duration
          season
          seasonYear
          averageScore
          genres
          studios(isMain: true) { nodes { name } }
          description(asHtml: false)
          coverImage { large }
        }
      }
    }
    "#;
    let body = serde_json::json!({
        "query": query,
        "variables": {
            "season": season.to_anilist(),
            "seasonYear": year
        }
    });
    parse_anilist_catalog_response(client, body)
}

fn parse_anilist_catalog_response(
    client: &reqwest::blocking::Client,
    body: serde_json::Value,
) -> Result<Vec<CatalogAnime>, String> {
    let resp = client
        .post("https://graphql.anilist.co")
        .json(&body)
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let arr = val["data"]["Page"]["media"]
        .as_array()
        .ok_or_else(|| "Empty AniList response".to_string())?;

    Ok(arr.iter().filter_map(catalog_anime).collect())
}

fn catalog_anime(m: &serde_json::Value) -> Option<CatalogAnime> {
    let id = m["id"].as_u64().filter(|id| *id != 0)?;
    Some(CatalogAnime {
        anilist_id: id,
        mal_id: m["idMal"].as_u64(),
        title_romaji: m["title"]["romaji"].as_str().unwrap_or("Unknown").into(),
        title_english: m["title"]["english"].as_str().map(String::from),
        title_native: m["title"]["native"].as_str().map(String::from),
        format: AnimeFormat::from_str_loose(m["format"].as_str().unwrap_or("TV")),
        airing_status: AiringStatus::from_str_loose(
            m["status"].as_str().unwrap_or("FINISHED"),
        ),
        total_episodes: m["episodes"].as_u64().unwrap_or(0) as u32,
        duration_mins: m["duration"].as_u64().unwrap_or(24) as u32,
        season: m["season"].as_str().unwrap_or("").to_string(),
        year: m["seasonYear"].as_i64().unwrap_or(0) as i32,
        mean_score: m["averageScore"].as_f64().unwrap_or(0.0) as f32 / 10.0,
        genres: m["genres"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        studios: m["studios"]["nodes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        synopsis: clean_html_tags(m["description"].as_str().unwrap_or("")),
        cover_url: m["coverImage"]["large"].as_str().unwrap_or("").to_string(),
    })
}

// --- MyAnimeList API v2 Integration ---

fn fetch_mal_user_list(
    client: &reqwest::blocking::Client,
    username: &str,
    token: &str,
) -> Result<Vec<AnimeEntry>, String> {
    if username.trim().is_empty() {
        return Err("Enter your MyAnimeList username in Settings first.".into());
    }
    if token.trim().is_empty() {
        return Err("MAL API v2 requires an OAuth Bearer token in Settings.".into());
    }

    let url = format!(
        "https://api.myanimelist.net/v2/users/{}/animelist?fields=list_status,num_episodes,media_type,status,mean,genres,studios,synopsis,start_season&limit=200",
        url_encode(username.trim())
    );
    let resp = client
        .get(&url)
        .bearer_auth(token.trim())
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("MAL HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let data = val["data"]
        .as_array()
        .ok_or_else(|| "Unexpected MAL payload".to_string())?;

    let mut entries = Vec::new();
    for item in data {
        let node = &item["node"];
        let ls = &item["list_status"];
        let id = node["id"].as_u64().unwrap_or(0);
        if id == 0 {
            continue;
        }
        entries.push(AnimeEntry {
            id,
            anilist_id: None,
            mal_id: Some(id),
            kitsu_id: None,
            title_romaji: node["title"].as_str().unwrap_or("Unknown").into(),
            title_english: None,
            title_native: None,
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::from_str_loose(node["media_type"].as_str().unwrap_or("tv")),
            airing_status: AiringStatus::from_str_loose(
                node["status"].as_str().unwrap_or("finished_airing"),
            ),
            total_episodes: node["num_episodes"].as_u64().unwrap_or(0) as u32,
            episode_duration_mins: 24,
            season: node["start_season"]["season"]
                .as_str()
                .unwrap_or("")
                .to_uppercase(),
            year: node["start_season"]["year"].as_i64().unwrap_or(0) as i32,
            mean_score: node["mean"].as_f64().unwrap_or(0.0) as f32,
            genres: node["genres"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v["name"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            studios: node["studios"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v["name"].as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            synopsis: node["synopsis"].as_str().unwrap_or("").to_string(),
            cover_url: node["main_picture"]["large"]
                .as_str()
                .or_else(|| node["main_picture"]["medium"].as_str())
                .unwrap_or("")
                .to_string(),
            list_status: ListStatus::from_mal(ls["status"].as_str().unwrap_or("plan_to_watch")),
            watched_episodes: ls["num_episodes_watched"].as_u64().unwrap_or(0) as u32,
            user_score: (ls["score"].as_u64().unwrap_or(0) * 10) as u32,
            rewatching: ls["is_rewatching"].as_bool().unwrap_or(false),
            rewatch_count: 0,
            start_date: String::new(),
            finish_date: String::new(),
            notes: String::new(),
            last_updated: Utc::now(),
            local_folder: None,
            local_episodes: BTreeMap::new(),
        });
    }
    Ok(entries)
}

fn push_mal_entry(
    client: &reqwest::blocking::Client,
    token: &str,
    item: &SyncQueueItem,
) -> Result<(), String> {
    if token.trim().is_empty() {
        return Err("MAL OAuth token required".into());
    }
    let url = format!(
        "https://api.myanimelist.net/v2/anime/{}/my_list_status",
        item.anime_id
    );
    let score_10 = (item.score / 10).min(10).to_string();
    let ep_str = item.episode.to_string();
    let params = [
        ("status", item.status.to_mal()),
        ("score", score_10.as_str()),
        ("num_watched_episodes", ep_str.as_str()),
    ];
    let resp = client
        .patch(&url)
        .bearer_auth(token.trim())
        .form(&params)
        .send()
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("MAL HTTP {}", resp.status()))
    }
}

// --- Kitsu JSON:API Integration ---

fn fetch_kitsu_user_list(
    client: &reqwest::blocking::Client,
    username: &str,
) -> Result<Vec<AnimeEntry>, String> {
    if username.trim().is_empty() {
        return Err("Enter your Kitsu username in Settings first.".into());
    }
    let user_url = format!(
        "https://kitsu.io/api/edge/users?filter[name]={}",
        url_encode(username.trim())
    );
    let user_val: serde_json::Value = client
        .get(&user_url)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;
    let user_id = user_val["data"][0]["id"]
        .as_str()
        .ok_or_else(|| "Kitsu user not found".to_string())?;

    let list_url = format!(
        "https://kitsu.io/api/edge/users/{}/library-entries?filter[kind]=anime&include=anime&page[limit]=100",
        user_id
    );
    let list_val: serde_json::Value = client
        .get(&list_url)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let mut anime_map: HashMap<String, &serde_json::Value> = HashMap::new();
    if let Some(inc) = list_val["included"].as_array() {
        for obj in inc {
            if let Some(id) = obj["id"].as_str() {
                anime_map.insert(id.to_string(), obj);
            }
        }
    }

    let mut out = Vec::new();
    if let Some(rows) = list_val["data"].as_array() {
        for row in rows {
            let attrs = &row["attributes"];
            let rel_id = row["relationships"]["anime"]["data"]["id"]
                .as_str()
                .unwrap_or("");
            let Some(anime_obj) = anime_map.get(rel_id) else {
                continue;
            };
            let aa = &anime_obj["attributes"];
            let id_num: u64 = rel_id.parse().unwrap_or(0);
            let status = match attrs["status"].as_str().unwrap_or("planned") {
                "current" => ListStatus::Watching,
                "completed" => ListStatus::Completed,
                "on_hold" => ListStatus::OnHold,
                "dropped" => ListStatus::Dropped,
                _ => ListStatus::PlanToWatch,
            };
            out.push(AnimeEntry {
                id: id_num,
                anilist_id: None,
                mal_id: None,
                kitsu_id: Some(rel_id.to_string()),
                title_romaji: aa["canonicalTitle"].as_str().unwrap_or("Unknown").into(),
                title_english: aa["titles"]["en"].as_str().map(String::from),
                title_native: aa["titles"]["ja_jp"].as_str().map(String::from),
                synonyms: Vec::new(),
                achievement_tags: Vec::new(),
                user_synonyms: Vec::new(),
                format: AnimeFormat::from_str_loose(aa["subtype"].as_str().unwrap_or("TV")),
                airing_status: AiringStatus::from_str_loose(
                    aa["status"].as_str().unwrap_or("finished"),
                ),
                total_episodes: aa["episodeCount"].as_u64().unwrap_or(0) as u32,
                episode_duration_mins: aa["episodeLength"].as_u64().unwrap_or(24) as u32,
                season: String::new(),
                year: aa["startDate"]
                    .as_str()
                    .and_then(|s| s.get(0..4))
                    .and_then(|y| y.parse().ok())
                    .unwrap_or(0),
                mean_score: aa["averageRating"]
                    .as_str()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    / 10.0,
                genres: Vec::new(),
                studios: Vec::new(),
                synopsis: aa["synopsis"].as_str().unwrap_or("").to_string(),
                cover_url: aa["posterImage"]["large"]
                    .as_str()
                    .or_else(|| aa["posterImage"]["medium"].as_str())
                    .unwrap_or("")
                    .to_string(),
                list_status: status,
                watched_episodes: attrs["progress"].as_u64().unwrap_or(0) as u32,
                user_score: (attrs["ratingTwenty"].as_u64().unwrap_or(0) * 5) as u32,
                rewatching: false,
                rewatch_count: attrs["reconsumeCount"].as_u64().unwrap_or(0) as u32,
                start_date: String::new(),
                finish_date: String::new(),
                notes: attrs["notes"].as_str().unwrap_or("").to_string(),
                last_updated: Utc::now(),
                local_folder: None,
                local_episodes: BTreeMap::new(),
            });
        }
    }
    Ok(out)
}

// --- Pure-Rust RSS / Nyaa.si XML Parser ---

fn fetch_rss_feed(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<RawRssItem>, String> {
    let resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let xml = resp.text().map_err(|e| e.to_string())?;
    Ok(parse_rss_xml(&xml))
}

fn parse_rss_xml(xml: &str) -> Vec<RawRssItem> {
    let mut items = Vec::new();
    let mut cursor = xml;

    while let Some(start) = cursor.find("<item>") {
        cursor = &cursor[start + 6..];
        let Some(end) = cursor.find("</item>") else {
            break;
        };
        let block = &cursor[..end];
        cursor = &cursor[end + 7..];

        let title = extract_xml_tag(block, "title");
        let link = extract_xml_tag(block, "link");
        let guid = {
            let g = extract_xml_tag(block, "guid");
            if g.is_empty() {
                link.clone()
            } else {
                g
            }
        };
        let pub_date = extract_xml_tag(block, "pubDate");
        let size = extract_xml_tag(block, "nyaa:size");
        let seeders = extract_xml_tag(block, "nyaa:seeders")
            .parse::<u32>()
            .unwrap_or(0);
        let leechers = extract_xml_tag(block, "nyaa:leechers")
            .parse::<u32>()
            .unwrap_or(0);
        let info_hash = extract_xml_tag(block, "nyaa:infoHash");

        let magnet = if link.starts_with("magnet:") {
            link.clone()
        } else if !info_hash.is_empty() {
            format!(
                "magnet:?xt=urn:btih:{}&dn={}",
                info_hash,
                url_encode(&title)
            )
        } else {
            link.clone()
        };

        if !title.is_empty() {
            items.push(RawRssItem {
                guid,
                title,
                link,
                magnet,
                pub_date,
                size: if size.is_empty() { "—".into() } else { size },
                seeders,
                leechers,
            });
        }
    }

    items
}

fn extract_xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{}", tag);
    let close = format!("</{}>", tag);
    let Some(s) = block.find(&open) else {
        return String::new();
    };
    let rest = &block[s + open.len()..];
    let Some(gt) = rest.find('>') else {
        return String::new();
    };
    let content_start = &rest[gt + 1..];
    let Some(e) = content_start.find(&close) else {
        return String::new();
    };
    let raw = content_start[..e].trim();
    let stripped = raw
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(raw);
    decode_xml_entities(stripped)
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn clean_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_xml_entities(&out)
        .replace("\n\n\n", "\n\n")
        .trim()
        .to_string()
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

// ============================================================================
// SECTION 6: PERSISTENCE & RICH STARTER LIBRARY
// ============================================================================

fn data_dir_path() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("moe", "TaigaRS", "TaigaRS") {
        let dir = proj.data_dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

fn state_file_path() -> PathBuf {
    data_dir_path().join("taiga_rs_state.json")
}

// Older imports may include an identical entry in a custom list as well as
// the main list. Preserve any differing data, including local file mappings.
fn collapse_identical_entries(list: &mut Vec<AnimeEntry>) {
    let mut first = HashMap::new();
    let mut keep = Vec::with_capacity(list.len());
    for entry in list.drain(..) {
        if let Some(id) = entry.anilist_id {
            let index = *first.entry(id).or_insert(keep.len());
            if keep.get(index) == Some(&entry) {
                continue;
            }
        }
        keep.push(entry);
    }
    *list = keep;
}

fn load_persisted_state() -> PersistedState {
    let path = state_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut parsed) = serde_json::from_str::<PersistedState>(&raw) {
            collapse_identical_entries(&mut parsed.anime_list);
            return parsed;
        }
    }
    default_starter_state()
}

fn save_persisted_state(state: &PersistedState) -> Result<(), String> {
    let path = state_file_path();
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

fn default_starter_state() -> PersistedState {
    let now = Utc::now();
    let anime_list = vec![
        AnimeEntry {
            id: 154587,
            anilist_id: Some(154587),
            mal_id: Some(52991),
            kitsu_id: None,
            title_romaji: "Sousou no Frieren".into(),
            title_english: Some("Frieren: Beyond Journey's End".into()),
            title_native: Some("葬送のフリーレン".into()),
            synonyms: vec!["Frieren at the Funeral".into()],
            achievement_tags: Vec::new(),
            user_synonyms: vec!["Frieren".into()],
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 28,
            episode_duration_mins: 24,
            season: "FALL".into(),
            year: 2023,
            mean_score: 9.2,
            genres: vec!["Adventure".into(), "Drama".into(), "Fantasy".into()],
            studios: vec!["Madhouse".into()],
            synopsis: "After a ten-year quest to defeat the Demon King, elven mage Frieren embarks on a quiet journey across the continent to understand humanity and the fleeting nature of time.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx154587-qQTzQnEJJ3oB.jpg".into(),
            list_status: ListStatus::Watching,
            watched_episodes: 24,
            user_score: 100,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2026-10-12".into(),
            finish_date: String::new(),
            notes: "Masterpiece pacing, soundtrack by Evan Call is unreal.".into(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 171018,
            anilist_id: Some(171018),
            mal_id: Some(57334),
            kitsu_id: None,
            title_romaji: "Dandadan".into(),
            title_english: Some("DAN DA DAN".into()),
            title_native: Some("ダンダダン".into()),
            synonyms: vec!["Dan Da Dan".into()],
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Airing,
            total_episodes: 12,
            episode_duration_mins: 24,
            season: "FALL".into(),
            year: 2024,
            mean_score: 8.6,
            genres: vec!["Action".into(), "Comedy".into(), "Sci-Fi".into(), "Supernatural".into()],
            studios: vec!["Science SARU".into()],
            synopsis: "Momo believes in ghosts but not aliens; Okarun believes in aliens but not ghosts. Their bet to prove each other wrong spirals into an absurd supernatural roller coaster.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx171018-60q1B6GK2Ghb.jpg".into(),
            list_status: ListStatus::Watching,
            watched_episodes: 9,
            user_score: 90,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2026-11-01".into(),
            finish_date: String::new(),
            notes: "Science SARU animation direction goes crazy.".into(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 153518,
            anilist_id: Some(153518),
            mal_id: Some(52701),
            kitsu_id: None,
            title_romaji: "Dungeon Meshi".into(),
            title_english: Some("Delicious in Dungeon".into()),
            title_native: Some("ダンジョン飯".into()),
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 24,
            episode_duration_mins: 25,
            season: "WINTER".into(),
            year: 2024,
            mean_score: 8.6,
            genres: vec!["Adventure".into(), "Comedy".into(), "Fantasy".into()],
            studios: vec!["Studio TRIGGER".into()],
            synopsis: "When adventurer Laios loses his sister to a red dragon inside a labyrinth, his broke party decides to survive by cooking and eating the dungeon's monsters.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx153518-IVXPDY5ph3kO.jpg".into(),
            list_status: ListStatus::Watching,
            watched_episodes: 14,
            user_score: 90,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2026-11-10".into(),
            finish_date: String::new(),
            notes: "Senshi is the GOAT.".into(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 161645,
            anilist_id: Some(161645),
            mal_id: Some(54492),
            kitsu_id: None,
            title_romaji: "Kusuriya no Hitorigoto".into(),
            title_english: Some("The Apothecary Diaries".into()),
            title_native: Some("薬屋のひとりごと".into()),
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: vec!["Apothecary Diaries".into()],
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 24,
            episode_duration_mins: 24,
            season: "FALL".into(),
            year: 2023,
            mean_score: 8.8,
            genres: vec!["Drama".into(), "Mystery".into()],
            studios: vec!["OLM".into(), "TOHO animation STUDIO".into()],
            synopsis: "Maomao, a sharp-witted apothecary obsessed with poisons, solves court mysteries inside the Imperial Rear Palace.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx161645-QLbzHXiYRgV2.jpg".into(),
            list_status: ListStatus::Completed,
            watched_episodes: 24,
            user_score: 90,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2026-06-02".into(),
            finish_date: "2026-07-15".into(),
            notes: String::new(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 9253,
            anilist_id: Some(9253),
            mal_id: Some(9253),
            kitsu_id: None,
            title_romaji: "Steins;Gate".into(),
            title_english: Some("Steins;Gate".into()),
            title_native: Some("シュタインズ・ゲート".into()),
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 24,
            episode_duration_mins: 24,
            season: "SPRING".into(),
            year: 2011,
            mean_score: 9.0,
            genres: vec!["Drama".into(), "Psychological".into(), "Sci-Fi".into(), "Thriller".into()],
            studios: vec!["White Fox".into()],
            synopsis: "Eccentric scientist Rintaro Okabe discovers a modified microwave capable of sending text messages into the past, unraveling a chilling conspiracy.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx9253-tIUXF2gfU8Sg.jpg".into(),
            list_status: ListStatus::Completed,
            watched_episodes: 24,
            user_score: 100,
            rewatching: false,
            rewatch_count: 2,
            start_date: "2024-02-01".into(),
            finish_date: "2024-02-14".into(),
            notes: "El Psy Kongroo.".into(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 101348,
            anilist_id: Some(101348),
            mal_id: Some(37521),
            kitsu_id: None,
            title_romaji: "Vinland Saga".into(),
            title_english: Some("Vinland Saga".into()),
            title_native: Some("ヴィンランド・サガ".into()),
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 24,
            episode_duration_mins: 24,
            season: "SUMMER".into(),
            year: 2019,
            mean_score: 8.7,
            genres: vec!["Action".into(), "Adventure".into(), "Drama".into()],
            studios: vec!["WIT STUDIO".into()],
            synopsis: "Raised on tales of Vinland, young Thorfinn vows vengeance against his father's killer Askeladd amid the Viking invasion of England.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx101348-2fhDFPCuMNiz.jpg".into(),
            list_status: ListStatus::Completed,
            watched_episodes: 24,
            user_score: 90,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2025-04-10".into(),
            finish_date: "2025-05-01".into(),
            notes: String::new(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 151807,
            anilist_id: Some(151807),
            mal_id: Some(52299),
            kitsu_id: None,
            title_romaji: "Ore dake Level Up na Ken".into(),
            title_english: Some("Solo Leveling".into()),
            title_native: Some("俺だけレベルアップな件".into()),
            synonyms: Vec::new(),
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Finished,
            total_episodes: 12,
            episode_duration_mins: 24,
            season: "WINTER".into(),
            year: 2024,
            mean_score: 8.2,
            genres: vec!["Action".into(), "Adventure".into(), "Fantasy".into()],
            studios: vec!["A-1 Pictures".into()],
            synopsis: "After surviving a deadly double dungeon, E-rank hunter Sung Jinwoo awakens a mysterious System that lets him level up without limits.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx151807-it355ZgzquUd.png".into(),
            list_status: ListStatus::OnHold,
            watched_episodes: 7,
            user_score: 80,
            rewatching: false,
            rewatch_count: 0,
            start_date: "2026-08-01".into(),
            finish_date: String::new(),
            notes: String::new(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
        AnimeEntry {
            id: 163139,
            anilist_id: Some(163139),
            mal_id: Some(54857),
            kitsu_id: None,
            title_romaji: "Re:Zero kara Hajimeru Isekai Seikatsu 3rd Season".into(),
            title_english: Some("Re:ZERO -Starting Life in Another World- Season 3".into()),
            title_native: Some("Re:ゼロから始める異世界生活 3rd season".into()),
            synonyms: vec!["Re:Zero Season 3".into()],
            achievement_tags: Vec::new(),
            user_synonyms: Vec::new(),
            format: AnimeFormat::Tv,
            airing_status: AiringStatus::Airing,
            total_episodes: 16,
            episode_duration_mins: 25,
            season: "FALL".into(),
            year: 2024,
            mean_score: 8.6,
            genres: vec!["Action".into(), "Drama".into(), "Fantasy".into(), "Psychological".into()],
            studios: vec!["White Fox".into()],
            synopsis: "A year after liberating the Sanctuary, Subaru and Emilia are invited to the Watergate City of Priestella where new Witch Cult threats gather.".into(),
            cover_url: "https://s4.anilist.co/file/anilistcdn/media/anime/cover/medium/bx163139-JchZhUFlNTWU.jpg".into(),
            list_status: ListStatus::PlanToWatch,
            watched_episodes: 0,
            user_score: 0,
            rewatching: false,
            rewatch_count: 0,
            start_date: String::new(),
            finish_date: String::new(),
            notes: "Wait for full cour to finish.".into(),
            last_updated: now,
            local_folder: None,
            local_episodes: BTreeMap::new(),
        },
    ];

    let torrent_filters = vec![
        TorrentFilter {
            id: 1,
            name: "Prefer SubsPlease".into(),
            enabled: true,
            action: FilterAction::Prefer,
            field: FilterField::FansubGroup,
            value: "SubsPlease".into(),
        },
        TorrentFilter {
            id: 2,
            name: "Prefer 1080p".into(),
            enabled: true,
            action: FilterAction::Prefer,
            field: FilterField::Resolution,
            value: "1080p".into(),
        },
        TorrentFilter {
            id: 3,
            name: "Discard 480p".into(),
            enabled: true,
            action: FilterAction::Discard,
            field: FilterField::Resolution,
            value: "480p".into(),
        },
        TorrentFilter {
            id: 4,
            name: "Select Watching Unwatched".into(),
            enabled: true,
            action: FilterAction::Select,
            field: FilterField::OnlyUnwatchedEpisode,
            value: String::new(),
        },
    ];

    let anime_relations = vec![
        AnimeRelation {
            source_title: "Attack on Titan".into(),
            source_ep_start: 26,
            source_ep_end: 37,
            target_title: "Attack on Titan Season 2".into(),
            target_ep_offset: -25,
            enabled: true,
        },
        AnimeRelation {
            source_title: "Jujutsu Kaisen".into(),
            source_ep_start: 25,
            source_ep_end: 47,
            target_title: "Jujutsu Kaisen 2nd Season".into(),
            target_ep_offset: -24,
            enabled: true,
        },
    ];

    PersistedState {
        library_owner:String::new(),
        demo_library: true,
        settings: AppSettings::default(),
        anime_list,
        history: Vec::new(),
        sync_queue: Vec::new(),
        torrent_filters,
        anime_relations,
        downloaded_guids: HashSet::new(),
    }
}

// ============================================================================
// SECTION 7: NAVIGATION, VECTOR ICONS, TOASTS & UI STATE
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavPage {
    Home,
    NowPlaying,
    AnimeList,
    ForYou,
    Seasons,
    Torrents,
    Search,
    History,
    Statistics,
    Profile,
    Settings,
}

impl NavPage {
    fn all() -> [Self; 11] {
        [
            Self::Home,
            Self::NowPlaying,
            Self::AnimeList,
            Self::ForYou,
            Self::Seasons,
            Self::Torrents,
            Self::Search,
            Self::History,
            Self::Statistics,
            Self::Profile,
            Self::Settings,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::NowPlaying => "Now Playing",
            Self::AnimeList => "Anime List",
            Self::ForYou => "For You",
            Self::Seasons => "Seasons",
            Self::Torrents => "Torrents",
            Self::Search => "Search",
            Self::History => "History",
            Self::Statistics => "Statistics",
            Self::Profile => "Profile",
            Self::Settings => "Settings",
        }
    }
}

/// Paints crisp custom vector icons in the sidebar so zero missing Unicode boxes ever appear.
fn paint_nav_icon(painter: &egui::Painter, center: Pos2, nav: NavPage, col: Color32) {
    let stroke = Stroke::new(1.5_f32, col);
    match nav {
        NavPage::Home => {
            let point = |x, y| center + Vec2::new(x,y);
            painter.add(egui::Shape::closed_line(vec![point(-7.,-1.),point(0.,-7.),point(7.,-1.),point(7.,7.),point(2.,7.),point(2.,2.),point(-2.,2.),point(-2.,7.),point(-7.,7.)],stroke));
        }
        NavPage::NowPlaying => {
            let pts = vec![
                Pos2::new(center.x - 4.0, center.y - 5.5),
                Pos2::new(center.x + 5.5, center.y),
                Pos2::new(center.x - 4.0, center.y + 5.5),
            ];
            painter.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        NavPage::AnimeList => {
            for dy in [-4.5_f32, 0.0, 4.5] {
                painter.circle_filled(Pos2::new(center.x - 5.0, center.y + dy), 1.3, col);
                painter.line_segment(
                    [
                        Pos2::new(center.x - 1.5, center.y + dy),
                        Pos2::new(center.x + 6.0, center.y + dy),
                    ],
                    stroke,
                );
            }
        }
        NavPage::ForYou => {
            for (at, r) in [(center, 7.0), (center + Vec2::new(6.0, -6.0), 2.2)] {
                let pts = (0..8).map(|i| {
                    at + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4)
                        * if i % 2 == 0 { r } else { r * 0.38 }
                }).collect();
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }
        NavPage::Seasons => {
            let r = Rect::from_center_size(center, Vec2::new(12.0, 11.0));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(r.min.x, r.min.y + 3.5),
                    Pos2::new(r.max.x, r.min.y + 3.5),
                ],
                Stroke::new(1.2_f32, col),
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 3.0, r.min.y - 2.0),
                    Pos2::new(center.x - 3.0, r.min.y + 1.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + 3.0, r.min.y - 2.0),
                    Pos2::new(center.x + 3.0, r.min.y + 1.0),
                ],
                stroke,
            );
        }
        NavPage::Torrents => {
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 5.5),
                    Pos2::new(center.x, center.y + 2.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 3.5, center.y - 0.5),
                    Pos2::new(center.x, center.y + 3.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + 3.5, center.y - 0.5),
                    Pos2::new(center.x, center.y + 3.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.5, center.y + 5.5),
                    Pos2::new(center.x + 5.5, center.y + 5.5),
                ],
                stroke,
            );
        }
        NavPage::Search => {
            let c = Pos2::new(center.x - 1.5, center.y - 1.5);
            painter.circle_stroke(c, 4.3, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x + 3.1, c.y + 3.1),
                    Pos2::new(center.x + 6.0, center.y + 6.0),
                ],
                Stroke::new(1.8_f32, col),
            );
        }
        NavPage::History => {
            painter.circle_stroke(center, 5.5, stroke);
            painter.line_segment(
                [center, Pos2::new(center.x, center.y - 3.2)],
                Stroke::new(1.4_f32, col),
            );
            painter.line_segment(
                [center, Pos2::new(center.x + 2.8, center.y + 1.2)],
                Stroke::new(1.4_f32, col),
            );
        }
        NavPage::Statistics => {
            let bars = [(-4.5_f32, 3.0_f32), (0.0, 6.5), (4.5, 10.0)];
            for (dx, h) in bars {
                let r = Rect::from_min_max(
                    Pos2::new(center.x + dx - 1.5, center.y + 5.5 - h),
                    Pos2::new(center.x + dx + 1.5, center.y + 5.5),
                );
                painter.rect_filled(r, CornerRadius::same(1), col);
            }
        }
        NavPage::Profile => {
            painter.circle_stroke(center + Vec2::new(0.,-4.), 3.5, stroke);
            painter.add(egui::Shape::line(vec![center+Vec2::new(-7.,7.),center+Vec2::new(-6.,3.5),center+Vec2::new(-3.,2.),center+Vec2::new(3.,2.),center+Vec2::new(6.,3.5),center+Vec2::new(7.,7.)],stroke));
        }
        NavPage::Settings => {
            painter.circle_stroke(center, 3.2, stroke);
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::TAU / 6.0;
                let (s, c) = ang.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(center.x + c * 4.0, center.y + s * 4.0),
                        Pos2::new(center.x + c * 6.2, center.y + s * 6.2),
                    ],
                    Stroke::new(1.6_f32, col),
                );
            }
        }
    }
}

/// Paints a crisp clickable vector sort direction button (no missing Unicode arrows).
fn paint_sort_dir_button(ui: &mut egui::Ui, ascending: bool, p: &ThemePalette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 26.0), Sense::click());
    let bg = if resp.hovered() {
        p.bg_hover
    } else {
        p.bg_elevated
    };
    let border = if resp.hovered() {
        p.accent
    } else {
        p.border_subtle
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(7), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let stroke = Stroke::new(1.6_f32, p.text_primary);
    painter.line_segment(
        [Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 5.0)],
        stroke,
    );
    if ascending {
        painter.line_segment(
            [Pos2::new(c.x - 4.0, c.y - 1.0), Pos2::new(c.x, c.y - 5.0)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + 4.0, c.y - 1.0), Pos2::new(c.x, c.y - 5.0)],
            stroke,
        );
    } else {
        painter.line_segment(
            [Pos2::new(c.x - 4.0, c.y + 1.0), Pos2::new(c.x, c.y + 5.0)],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(c.x + 4.0, c.y + 1.0), Pos2::new(c.x, c.y + 5.0)],
            stroke,
        );
    }
    resp.on_hover_text(if ascending {
        "Ascending (click to reverse)"
    } else {
        "Descending (click to reverse)"
    })
    .clicked()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Services,
    Library,
    Recognition,
    Torrents,
    Sharing,
    Appearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortField {
    Title,
    Score,
    Progress,
    MeanScore,
    LastUpdated,
}

impl SortField {
    fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Score => "My Score",
            Self::Progress => "Progress",
            Self::MeanScore => "Community Rating",
            Self::LastUpdated => "Last Updated",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Success,
    Info,
    Warning,
    Error,
}

struct Toast {
    kind: ToastKind,
    message: String,
    created: Instant,
}

enum UiAction {
    Watch(watch::Episode),
    OpenInspector(u64),
    IncrementEpisode(u64),
    DecrementEpisode(u64),
    SetScore(u64, u32),
    PlayNextLocal(u64),
    PlayFile(String),
    OpenServicePage(u64),
    SearchTorrentsFor(String),
    DeleteAnime(u64),
    AddCatalogAnime(CatalogAnime, ListStatus),
    DownloadTorrent(usize),
    PreferGroup(String),
    DiscardGroup(String),
}

// ============================================================================
// SECTION 8: MAIN APPLICATION STRUCT
// ============================================================================

struct TaigaApp {
    tools:workshop::Workshop,
    #[cfg(windows)]
    tray: tray::Tray,
    discord: discord::Presence,
    profile: profile::Page,
    stats: stats::Stats,
    recs: recommend::Recommendations,
    watch: watch::Watch,
    state: PersistedState,
    palette: ThemePalette,
    home: home::Home,
    page: NavPage,
    settings_tab: SettingsTab,

    cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    recognition_flag: Arc<AtomicBool>,
    recognition_players: Arc<Mutex<Vec<String>>>,
    recognition_interval: Arc<Mutex<u64>>,
    busy_tasks: HashSet<String>,

    active_playback: Option<DetectedPlayback>,
    playback_updated_already: bool,
    playback_cancelled: bool,
    recognition_tester: recognition::Tester,

    status_filter: Option<ListStatus>,
    list_search: String,
    sort_field: SortField,
    sort_ascending: bool,
    list_view_mode: ListViewMode,

    inspected_anime_id: Option<u64>,
    new_synonym_input: String,

    selected_season: AnimeSeason,
    selected_year: i32,
    season_format_filter: Option<AnimeFormat>,
    season_results: Vec<CatalogAnime>,

    catalog_query: String,
    catalog_result_query:String,
    catalog_results: Vec<CatalogAnime>,

    torrents: Vec<TorrentItem>,
    torrent_search: String,
    show_filter_editor: bool,
    new_filter_name: String,
    new_filter_action: FilterAction,
    new_filter_field: FilterField,
    new_filter_value: String,

    new_folder_input: String,
    new_player_input: String,
    new_rel_src: String,
    new_rel_start: String,
    new_rel_end: String,
    new_rel_dst: String,
    new_rel_offset: String,
    backup_json_buffer: String,
    show_backup_modal: bool,

    history_view: history::View,
    edit: Option<history::Edit>,
    toasts: Vec<Toast>,
    next_id_counter: u64,
}

impl TaigaApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        home::fonts(&cc.egui_ctx);

        let mut state = load_persisted_state();
        if state.library_owner.is_empty() && !state.demo_library{state.library_owner=state.settings.anilist_username.clone();}
        let mut tools=workshop::Workshop::default();
        tools.load(&state);
        let palette = ThemePalette::from_preset(state.settings.theme);
        palette.apply_to_ctx(&cc.egui_ctx);

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();

        let recognition_flag = Arc::new(AtomicBool::new(state.settings.enable_recognition));
        let recognition_players = Arc::new(Mutex::new(state.settings.monitored_players.clone()));
        let recognition_interval = Arc::new(Mutex::new(state.settings.recognition_interval_secs));

        spawn_backend_worker(cmd_rx, evt_tx.clone());
        spawn_media_detector(
            evt_tx,
            Arc::clone(&recognition_flag),
            Arc::clone(&recognition_players),
            Arc::clone(&recognition_interval),
        );

        let (cur_season, cur_year) = AnimeSeason::current();
        let default_view = state.settings.default_list_view;
        let next_id_counter = state.sync_queue.iter().map(|q| q.id).max().unwrap_or(100) + 1;

        let mut app = Self {
            #[cfg(windows)]
            tray: tray::Tray::new(cc),
            discord: Default::default(),
            tools,
            profile: profile::Page::load(&state),
            stats: Default::default(),
            recs: Default::default(),
            watch: Default::default(),
            state,
            palette,
            home: Default::default(),
            page: NavPage::Home,
            settings_tab: SettingsTab::Services,
            cmd_tx,
            evt_rx,
            recognition_flag,
            recognition_players,
            recognition_interval,
            busy_tasks: HashSet::new(),
            active_playback: None,
            playback_updated_already: false,
            playback_cancelled: false,
            recognition_tester: recognition::Tester::default(),

            status_filter: None,
            list_search: String::new(),
            sort_field: SortField::LastUpdated,
            sort_ascending: false,
            list_view_mode: default_view,
            inspected_anime_id: None,
            new_synonym_input: String::new(),
            selected_season: cur_season,
            selected_year: cur_year,
            season_format_filter: None,
            season_results: Vec::new(),
            catalog_query: String::new(),
            catalog_result_query:String::new(),
            catalog_results: Vec::new(),
            torrents: Vec::new(),
            torrent_search: String::new(),
            show_filter_editor: false,
            new_filter_name: String::new(),
            new_filter_action: FilterAction::Prefer,
            new_filter_field: FilterField::FansubGroup,
            new_filter_value: String::new(),
            new_folder_input: String::new(),
            new_player_input: String::new(),
            new_rel_src: String::new(),
            new_rel_start: "13".into(),
            new_rel_end: "24".into(),
            new_rel_dst: String::new(),
            new_rel_offset: "-12".into(),
            backup_json_buffer: String::new(),
            show_backup_modal: false,
            history_view: Default::default(),
            edit: None,
            toasts: Vec::new(),
            next_id_counter,
        };

        if app.state.settings.auto_scan_library && !app.state.settings.library_folders.is_empty() {
            app.trigger_library_scan();
        }
        if app.state.settings.auto_sync_on_startup {
            app.trigger_service_sync();
        }

        app
    }

    fn push_toast(&mut self, kind: ToastKind, message: impl Into<String>) {
        self.toasts.push(Toast {
            kind,
            message: message.into(),
            created: Instant::now(),
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    fn persist(&mut self) {
        self.recs.invalidate();
        if let Err(e) = save_persisted_state(&self.state) {
            self.push_toast(ToastKind::Error, format!("Save failed: {}", e));
        }
    }

    fn sync_detector_settings(&self) {
        self.recognition_flag
            .store(self.state.settings.enable_recognition, Ordering::Relaxed);
        if let Ok(mut g) = self.recognition_players.lock() {
            *g = self.state.settings.monitored_players.clone();
        }
        if let Ok(mut g) = self.recognition_interval.lock() {
            *g = self.state.settings.recognition_interval_secs.max(1);
        }
    }

    fn trigger_service_sync(&mut self) {
        self.flush_edits(true);
        let svc = self.state.settings.active_service;
        let (username, token) = match svc {
            SyncService::AniList => (
                self.state.settings.anilist_username.clone(),
                self.state.settings.anilist_token.clone(),
            ),
            SyncService::MyAnimeList => (
                self.state.settings.mal_username.clone(),
                self.state.settings.mal_token.clone(),
            ),
            SyncService::Kitsu => (
                self.state.settings.kitsu_username.clone(),
                self.state.settings.kitsu_token.clone(),
            ),
        };
        self.busy_tasks.insert("sync".into());

        if !self.state.sync_queue.is_empty() && !token.trim().is_empty() {
            let _ = self.cmd_tx.send(WorkerCommand::PushQueue {
                service: svc,
                token: token.clone(),
                items: self.state.sync_queue.clone(),
            });
        }

        let _ = self.cmd_tx.send(WorkerCommand::SyncServiceList {
            service: svc,
            username,
            token,
        });
    }

    fn trigger_library_scan(&mut self) {
        if self.state.settings.library_folders.is_empty() {
            self.push_toast(
                ToastKind::Warning,
                "Add at least one local anime folder in Settings -> Library first.",
            );
            return;
        }
        self.busy_tasks.insert("scan".into());
        let _ = self.cmd_tx.send(WorkerCommand::ScanLocalFolders {
            folders: self.state.settings.library_folders.clone(),
            extensions: self.state.settings.video_extensions.clone(),
        });
    }

    fn trigger_rss_fetch(&mut self) {
        let url = self.state.settings.rss_feed_url.trim().to_string();
        if url.is_empty() {
            self.push_toast(ToastKind::Warning, "RSS feed URL is empty.");
            return;
        }
        self.busy_tasks.insert("rss".into());
        let _ = self.cmd_tx.send(WorkerCommand::FetchRssFeed { url });
    }

    fn trigger_season_fetch(&mut self) {
        self.busy_tasks.insert("season".into());
        let _ = self.cmd_tx.send(WorkerCommand::FetchSeason {
            season: self.selected_season,
            year: self.selected_year,
        });
    }

    fn trigger_catalog_search(&mut self) {
        let q = self.catalog_query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.busy_tasks.insert("search".into());
        let _ = self.cmd_tx.send(WorkerCommand::SearchCatalog { query: q });
    }

    fn enqueue_sync_update(&mut self, anime_id: u64, action: &str, detail: &str) {
        if history::record(
            &mut self.state, &mut self.next_id_counter, anime_id, action, detail, false,
        ).is_some() {
            self.persist();
        }
    }

    fn maybe_trigger_http_share(&self, anime: &AnimeEntry, group: &str) {
        if !self.state.settings.http_share_enabled
            || self.state.settings.http_share_url.trim().is_empty()
        {
            return;
        }
        let payload = self
            .state
            .settings
            .http_share_template
            .replace(
                "%title%",
                anime.display_title(self.state.settings.title_language),
            )
            .replace("%episode%", &anime.watched_episodes.to_string())
            .replace(
                "%total%",
                &if anime.total_episodes == 0 {
                    "?".into()
                } else {
                    anime.total_episodes.to_string()
                },
            )
            .replace("%score%", &format!("{:.1}", anime.user_score as f32 / 10.0))
            .replace("%status%", anime.list_status.label())
            .replace("%group%", group);

        let _ = self.cmd_tx.send(WorkerCommand::SendHttpShare {
            url: self.state.settings.http_share_url.clone(),
            payload,
        });
    }

    fn update_episode_for_anime(&mut self, anime_id: u64, new_ep: u32, group: &str) {
        if self.inspected_anime_id == Some(anime_id) {
            self.flush_edits(true);
        }
        let mut share_clone: Option<AnimeEntry> = None;
        let mut detail = String::new();
        let mut toast_msg = String::new();

        if let Some(anime) = self.state.anime_list.iter_mut().find(|a| a.id == anime_id) {
            let old = anime.watched_episodes;
            let clamped = if anime.total_episodes > 0 {
                new_ep.min(anime.total_episodes)
            } else {
                new_ep
            };
            if clamped == old {
                return;
            }
            anime.watched_episodes = clamped;
            anime.last_updated = Utc::now();

            if anime.start_date.is_empty() && clamped > 0 {
                anime.start_date = Local::now().format("%Y-%m-%d").to_string();
            }
            if anime.total_episodes > 0 && clamped >= anime.total_episodes {
                anime.list_status = ListStatus::Completed;
                if anime.finish_date.is_empty() {
                    anime.finish_date = Local::now().format("%Y-%m-%d").to_string();
                }
            } else if anime.list_status == ListStatus::PlanToWatch && clamped > 0 {
                anime.list_status = ListStatus::Watching;
            }

            detail = format!("Episode {} -> {}", old, clamped);
            toast_msg = format!(
                "Updated {} to Ep {}",
                anime.display_title(self.state.settings.title_language),
                clamped
            );
            share_clone = Some(anime.clone());
        }

        if let Some(a) = share_clone {
            self.enqueue_sync_update(anime_id, "Episode Updated", &detail);
            self.push_toast(ToastKind::Success, toast_msg);
            self.maybe_trigger_http_share(&a, group);
        }
    }

    fn evaluate_torrent_filters(&mut self) {
        for item in &mut self.torrents {
            let mut state = if self.state.downloaded_guids.contains(&item.guid) {
                TorrentState::Downloaded
            } else {
                TorrentState::Normal
            };

            if state != TorrentState::Downloaded {
                let matched_anime = item
                    .matched_anime_id
                    .and_then(|id| self.state.anime_list.iter().find(|a| a.id == id));

                for filter in self.state.torrent_filters.iter().filter(|f| f.enabled) {
                    let matches = match filter.field {
                        FilterField::FansubGroup => item
                            .parsed
                            .release_group
                            .eq_ignore_ascii_case(filter.value.trim()),
                        FilterField::Resolution => item
                            .parsed
                            .video_resolution
                            .eq_ignore_ascii_case(filter.value.trim()),
                        FilterField::TitleContains => item
                            .raw_title
                            .to_lowercase()
                            .contains(&filter.value.trim().to_lowercase()),
                        FilterField::VideoTerm => item
                            .parsed
                            .video_terms
                            .iter()
                            .any(|t| t.eq_ignore_ascii_case(filter.value.trim())),
                        FilterField::MinSeeders => {
                            let min_s = filter.value.trim().parse::<u32>().unwrap_or(1);
                            item.seeders >= min_s
                        }
                        FilterField::OnlyWatching => matched_anime
                            .map(|a| a.list_status == ListStatus::Watching)
                            .unwrap_or(false),
                        FilterField::OnlyUnwatchedEpisode => {
                            match (matched_anime, item.parsed.episode_number) {
                                (Some(a), Some(ep)) => {
                                    a.list_status == ListStatus::Watching
                                        && ep > a.watched_episodes
                                }
                                _ => false,
                            }
                        }
                    };

                    if matches {
                        match filter.action {
                            FilterAction::Discard => {
                                state = TorrentState::Discarded;
                            }
                            FilterAction::Prefer => {
                                if state != TorrentState::Discarded {
                                    state = TorrentState::Preferred;
                                }
                            }
                            FilterAction::Select => {
                                if state != TorrentState::Discarded {
                                    state = TorrentState::Selected;
                                }
                            }
                        }
                    }
                }
            }

            item.state = state;
            item.checked = matches!(state, TorrentState::Selected | TorrentState::Preferred);
        }
    }

    fn launch_torrent(&mut self, idx: usize) {
        let Some(item) = self.torrents.get_mut(idx) else {
            return;
        };
        let target = if !item.magnet.is_empty() {
            item.magnet.clone()
        } else {
            item.link.clone()
        };
        let title = item.raw_title.clone();
        let guid = item.guid.clone();

        let client_path = self.state.settings.torrent_client_path.trim().to_string();
        let res = if !client_path.is_empty() {
            let args_str = self
                .state
                .settings
                .torrent_client_args
                .replace("%file%", &target);
            Command::new(&client_path)
                .arg(args_str.trim_matches('"'))
                .spawn()
                .map(|_| ())
                .map_err(|e| e.to_string())
        } else {
            open::that(&target).map_err(|e| e.to_string())
        };

        match res {
            Ok(_) => {
                self.state.downloaded_guids.insert(guid);
                if let Some(it) = self.torrents.get_mut(idx) {
                    it.state = TorrentState::Downloaded;
                    it.checked = false;
                }
                self.persist();
                self.push_toast(
                    ToastKind::Success,
                    format!("Sent to torrent client: {}", truncate_str(&title, 44)),
                );
            }
            Err(e) => {
                self.push_toast(
                    ToastKind::Error,
                    format!("Could not open torrent client: {}", e),
                );
            }
        }
    }

    fn poll_worker_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::HomeFeed(result) => self.home.receive(result),
                WorkerEvent::MediaDetected(playback) => {
                    let msg = format!(
                        "Detected in {}: {}",
                        playback.player_name,
                        truncate_str(&playback.parsed.anime_title, 36)
                    );
                    self.active_playback = Some(playback);
                    self.playback_updated_already = false;
                    self.playback_cancelled = false;
                    self.push_toast(ToastKind::Info, msg);
                }
                WorkerEvent::MediaStopped => {
                    self.active_playback = None;
                    self.playback_updated_already = false;
                    self.playback_cancelled = false;
                }
                WorkerEvent::SyncedList {
                    service,
                    entries,
                } => {
                    self.flush_edits(true);
                    let mut existing_local: HashMap<
                        u64,
                        (Option<String>, BTreeMap<u32, String>, Vec<String>),
                    > = HashMap::new();
                    for a in &self.state.anime_list {
                        existing_local.insert(
                            a.id,
                            (
                                a.local_folder.clone(),
                                a.local_episodes.clone(),
                                a.user_synonyms.clone(),
                            ),
                        );
                    }
                    let mut merged = Vec::with_capacity(entries.len());
                    for mut e in entries {
                        // Edits made while a pull was running still own their local state.
                        if service == self.state.settings.active_service
                            && self.state.sync_queue.iter().any(|q| q.anime_id == e.id)
                        {
                            if let Some(local) = self.state.anime_list.iter().find(|a| a.id == e.id) {
                                merged.push(local.clone());
                                continue;
                            }
                        }
                        if let Some((folder, eps, syns)) = existing_local.remove(&e.id) {
                            e.local_folder = folder;
                            e.local_episodes = eps;
                            e.user_synonyms = syns;
                        }
                        merged.push(e);
                    }
                    if !merged.is_empty() {
                        self.state.demo_library = service != SyncService::AniList;
                        if !self.state.demo_library { self.state.library_owner=self.state.settings.anilist_username.clone(); }
                        self.state.anime_list = merged;
                        self.tools.load(&self.state);
                        self.persist();
                    }
                }
                WorkerEvent::QueuePushed {
                    synced_ids,
                    summary,
                } => {
                    let set: HashSet<u64> = synced_ids.into_iter().collect();
                    self.state.sync_queue.retain(|q| !set.contains(&q.id));
                    self.persist();
                    self.push_toast(ToastKind::Info, summary);
                }
                WorkerEvent::CatalogSearchResults(query,items) => {
                    self.catalog_result_query=query;
                    self.catalog_results = items;
                }
                WorkerEvent::SeasonResults {
                    season,
                    year,
                    items,
                } => {
                    self.selected_season = season;
                    self.selected_year = year;
                    self.season_results = items;
                }
                WorkerEvent::RssItemsFetched(raw_items) => {
                    let mut list = Vec::with_capacity(raw_items.len());
                    for r in raw_items {
                        let parsed = parse_anime_filename(&r.title);
                        let matched = match_anime_in_library(
                            &parsed,
                            &self.state.anime_list,
                            &self.state.anime_relations,
                        );
                        let (matched_anime_id, matched_anime_title) = match matched {
                            Some((a, _, _, _)) => (
                                Some(a.id),
                                Some(
                                    a.display_title(self.state.settings.title_language)
                                        .to_string(),
                                ),
                            ),
                            None => (None, None),
                        };
                        list.push(TorrentItem {
                            guid: r.guid,
                            raw_title: r.title,
                            link: r.link,
                            magnet: r.magnet,
                            pub_date: r.pub_date,
                            size: r.size,
                            seeders: r.seeders,
                            leechers: r.leechers,
                            parsed,
                            matched_anime_id,
                            matched_anime_title,
                            state: TorrentState::Normal,
                            checked: false,
                        });
                    }
                    self.torrents = list;
                    self.evaluate_torrent_filters();

                    if self.state.settings.torrent_auto_download {
                        let to_dl: Vec<usize> = self
                            .torrents
                            .iter()
                            .enumerate()
                            .filter(|(_, t)| t.checked)
                            .map(|(i, _)| i)
                            .collect();
                        for idx in to_dl {
                            self.launch_torrent(idx);
                        }
                    }
                }
                WorkerEvent::LocalFilesScanned(scanned) => {
                    for anime in &mut self.state.anime_list {
                        anime.local_episodes.clear();
                    }
                    let relations = self.state.anime_relations.clone();
                    for (path_str, parsed) in scanned {
                        let matched_id_ep = match_anime_in_library(
                            &parsed,
                            &self.state.anime_list,
                            &relations,
                        )
                        .and_then(|(a, ep, _, _)| ep.map(|n| (a.id, n)));

                        if let Some((aid, ep)) = matched_id_ep {
                            if let Some(anime) =
                                self.state.anime_list.iter_mut().find(|a| a.id == aid)
                            {
                                if anime.local_folder.is_none() {
                                    anime.local_folder = Path::new(&path_str)
                                        .parent()
                                        .map(|p| p.to_string_lossy().to_string());
                                }
                                anime.local_episodes.insert(ep, path_str);
                            }
                        }
                    }
                    self.persist();
                }
                WorkerEvent::Toast { kind, message } => {
                    self.push_toast(kind, message);
                }
                WorkerEvent::BusyFinished(key) => {
                    self.busy_tasks.remove(&key);
                }
            }
        }
    }

    fn tick_recognition_auto_update(&mut self) {
        if !self.state.settings.auto_update_enabled
            || self.playback_updated_already
            || self.playback_cancelled
        {
            return;
        }
        let Some(ref pb) = self.active_playback else {
            return;
        };
        let elapsed = pb.detected_at.elapsed().as_secs();
        if elapsed < self.state.settings.auto_update_delay_secs {
            return;
        }

        let matched = match_anime_in_library(
            &pb.parsed,
            &self.state.anime_list,
            &self.state.anime_relations,
        )
        .and_then(|(a, ep, _, _)| ep.map(|n| (a.id, a.watched_episodes, n)));

        let group = pb.parsed.release_group.clone();
        if let Some((anime_id, watched, detected_ep)) = matched {
            self.playback_updated_already = true;
            if detected_ep > watched {
                self.update_episode_for_anime(anime_id, detected_ep, &group);
            }
        }
    }

    fn apply_ui_actions(&mut self, actions: Vec<UiAction>) {
        for act in actions {
            match act {
                UiAction::Watch(ep) => self.quick_watch(ep),
                UiAction::OpenInspector(id) => {
                    if self.inspected_anime_id != Some(id) {
                        self.flush_edits(true);
                        self.inspected_anime_id = Some(id);
                    }
                }
                UiAction::IncrementEpisode(id) => {
                    if let Some(ep) = self
                        .state
                        .anime_list
                        .iter()
                        .find(|a| a.id == id)
                        .map(|a| a.watched_episodes + 1)
                    {
                        self.update_episode_for_anime(id, ep, "");
                    }
                }
                UiAction::DecrementEpisode(id) => {
                    if let Some(ep) = self
                        .state
                        .anime_list
                        .iter()
                        .find(|a| a.id == id)
                        .map(|a| a.watched_episodes.saturating_sub(1))
                    {
                        self.update_episode_for_anime(id, ep, "");
                    }
                }
                UiAction::SetScore(id, score) => {
                    if self.inspected_anime_id == Some(id) {
                        self.flush_edits(true);
                    }
                    if let Some(a) = self.state.anime_list.iter_mut().find(|a| a.id == id) {
                        if a.user_score == score.min(100) {
                            continue;
                        }
                        a.user_score = score.min(100);
                        a.last_updated = Utc::now();
                    }
                    self.enqueue_sync_update(
                        id,
                        "Score Changed",
                        &format!("{:.1} / 10", score as f32 / 10.0),
                    );
                }
                UiAction::PlayNextLocal(id) => {
                    let path_opt = self
                        .state
                        .anime_list
                        .iter()
                        .find(|a| a.id == id)
                        .and_then(|a| a.next_unwatched_local_file().map(|(_, p)| p.clone()));
                    if let Some(path) = path_opt {
                        match open::that(&path) {
                            Ok(_) => self.push_toast(
                                ToastKind::Success,
                                format!(
                                    "Launched {}",
                                    Path::new(&path)
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or(&path)
                                ),
                            ),
                            Err(e) => {
                                self.push_toast(ToastKind::Error, format!("Launch failed: {}", e))
                            }
                        }
                    } else {
                        self.push_toast(
                            ToastKind::Warning,
                            "No local episode file found. Scan your library folder in Settings.",
                        );
                    }
                }
                UiAction::PlayFile(path) => match open::that(&path) {
                    Ok(_) => self.push_toast(ToastKind::Success, "Opened media file."),
                    Err(e) => self.push_toast(ToastKind::Error, format!("Open failed: {}", e)),
                },
                UiAction::OpenServicePage(id) => {
                    if let Some(a) = self.state.anime_list.iter().find(|a| a.id == id) {
                        let url = a.service_url(self.state.settings.active_service);
                        let _ = open::that(url);
                    }
                }
                UiAction::SearchTorrentsFor(title) => {
                    self.torrent_search = title;
                    self.page = NavPage::Torrents;
                    if self.torrents.is_empty() {
                        self.trigger_rss_fetch();
                    }
                }
                UiAction::DeleteAnime(id) => {
                    if let Some(pos) = self.state.anime_list.iter().position(|a| a.id == id) {
                        let title = self.state.anime_list[pos]
                            .display_title(self.state.settings.title_language)
                            .to_string();
                        self.state.anime_list.remove(pos);
                        if self.inspected_anime_id == Some(id) {
                            self.inspected_anime_id = None;
                            self.edit = None;
                        }
                        self.persist();
                        self.push_toast(
                            ToastKind::Warning,
                            format!("Removed '{}' from list", title),
                        );
                    }
                }
                UiAction::AddCatalogAnime(cat, status) => {
                    if self
                        .state
                        .anime_list
                        .iter()
                        .any(|a| a.anilist_id == Some(cat.anilist_id) || a.id == cat.anilist_id)
                    {
                        self.push_toast(ToastKind::Info, "Already in your anime list.");
                    } else {
                        let entry = cat.into_anime_entry(status);
                        let id = entry.id;
                        let title = entry
                            .display_title(self.state.settings.title_language)
                            .to_string();
                        self.state.anime_list.insert(0, entry);
                        self.enqueue_sync_update(id, "Added to List", status.label());
                        self.push_toast(
                            ToastKind::Success,
                            format!("Added '{}' ({})", title, status.label()),
                        );
                    }
                }
                UiAction::DownloadTorrent(idx) => {
                    self.launch_torrent(idx);
                }
                UiAction::PreferGroup(group) => {
                    if !group.is_empty() {
                        let fid = self.next_id_counter;
                        self.next_id_counter += 1;
                        self.state.torrent_filters.push(TorrentFilter {
                            id: fid,
                            name: format!("Prefer {}", group),
                            enabled: true,
                            action: FilterAction::Prefer,
                            field: FilterField::FansubGroup,
                            value: group.clone(),
                        });
                        self.evaluate_torrent_filters();
                        self.persist();
                        self.push_toast(
                            ToastKind::Success,
                            format!("Added filter: Prefer fansub group '{}'", group),
                        );
                    }
                }
                UiAction::DiscardGroup(group) => {
                    if !group.is_empty() {
                        let fid = self.next_id_counter;
                        self.next_id_counter += 1;
                        self.state.torrent_filters.push(TorrentFilter {
                            id: fid,
                            name: format!("Discard {}", group),
                            enabled: true,
                            action: FilterAction::Discard,
                            field: FilterField::FansubGroup,
                            value: group.clone(),
                        });
                        self.evaluate_torrent_filters();
                        self.persist();
                        self.push_toast(
                            ToastKind::Warning,
                            format!("Added filter: Discard fansub group '{}'", group),
                        );
                    }
                }
            }
        }
    }
}

// ============================================================================
// SECTION 9: EFRAME APP LOOP & SHELL LAYOUT
// ============================================================================

impl eframe::App for TaigaApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_edits(true);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if let Some(page) = self.tray.navigation() { self.page = page; self.tools.tab=0; }
        self.poll_worker_events();
        self.poll_watch(ctx);
        self.live_palette(ctx);
        self.tick_recognition_auto_update();
        if let Some(msg)=self.profile.tick_progress(&self.state,&self.tools){self.push_toast(ToastKind::Success,msg);}

        self.toasts
            .retain(|t| t.created.elapsed() < Duration::from_millis(4500));

        if self.active_playback.is_some()
            || !self.busy_tasks.is_empty()
            || !self.toasts.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        let mut actions: Vec<UiAction> = Vec::new();

        if self.page != NavPage::Home {
            egui::SidePanel::left("taiga_sidebar")
                .resizable(false)
                .exact_width(206.0)
                .frame(
                    Frame::new()
                        .fill(self.palette.bg_sidebar)
                        .inner_margin(Margin::symmetric(14, 16))
                        .stroke(Stroke::new(1.0_f32, self.palette.border_subtle)),
                )
                .show(ctx, |ui| {
                    self.render_sidebar(ui, ctx);
                });
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(self.palette.bg_canvas)
                    .inner_margin(if self.page == NavPage::Home {Margin::symmetric(32, 12)} else {Margin::symmetric(24,18)}),
            )
            .show(ctx, |ui| match self.page {
                NavPage::Home => self.render_home(ui, &mut actions),
                NavPage::NowPlaying => self.render_now_playing(ui, &mut actions),
                NavPage::AnimeList => self.render_anime_list(ui, &mut actions),
                NavPage::ForYou => self.render_recommendations(ui, &mut actions),
                NavPage::Seasons => self.render_seasons(ui, &mut actions),
                NavPage::Torrents => self.render_torrents(ui, &mut actions),
                NavPage::Search => self.render_search(ui, &mut actions),
                NavPage::History => self.render_history(ui),
                NavPage::Statistics => self.render_statistics(ui, &mut actions),
                NavPage::Profile => self.profile.show(ui, &self.state, &self.palette),
                NavPage::Settings => self.render_settings(ui, ctx),
            });

        if self.page != NavPage::Profile { self.profile.stop_music(); }
        if self.inspected_anime_id.is_some() {
            self.render_inspector_modal(ctx, &mut actions);
        }

        if self.show_backup_modal {
            self.render_backup_modal(ctx);
        }

        self.render_toasts(ctx);
        self.apply_ui_actions(actions);
        self.update_discord();
    }
}

// ============================================================================
// SECTION 10: SIDEBAR & SHARED MODERN UI PRIMITIVES
// ============================================================================

impl TaigaApp {
    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.palette;

        design::brand(ui,&p);
        let tall=ctx.screen_rect().height()>=735.;
        ui.spacing_mut().item_spacing.y=4.;
        for nav in NavPage::all() {
            if tall && matches!(nav,NavPage::Home|NavPage::ForYou|NavPage::History){
                ui.add_space(10.);
                let label=match nav{NavPage::Home=>"LIBRARY",NavPage::ForYou=>"DISCOVER",_=>"PERSONAL"};
                ui.horizontal(|ui|{ui.add_space(7.);ui.label(RichText::new(label).font(home::bold(ui,11.)).color(p.text_muted));});
            }
            let selected = self.page == nav;
            let badge: Option<(String, Color32)> = match nav {
                NavPage::NowPlaying if self.active_playback.is_some() => {
                    Some(("LIVE".into(), p.success))
                }
                NavPage::AnimeList => Some((
                    self.state.anime_list.len().to_string(),
                    if selected {
                        p.text_primary
                    } else {
                        p.text_secondary
                    },
                )),
                NavPage::Torrents if !self.torrents.is_empty() => {
                    let sel_cnt = self.torrents.iter().filter(|t| t.checked).count();
                    if sel_cnt > 0 {
                        Some((sel_cnt.to_string(), p.accent))
                    } else {
                        Some((self.torrents.len().to_string(), p.text_secondary))
                    }
                }
                NavPage::History if !self.state.sync_queue.is_empty() => {
                    Some((self.state.sync_queue.len().to_string(), p.warning))
                }
                _ => None,
            };

            let fill = if selected {
                p.accent_soft
            } else {
                Color32::TRANSPARENT
            };
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), ((ctx.screen_rect().height()-if tall {385.}else{275.})/11.).clamp(29.,43.)), Sense::click());
            let bg = if selected {
                fill
            } else if resp.hovered() {
                p.bg_elevated
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
            if selected {
                let bar = Rect::from_min_size(
                    Pos2::new(rect.min.x + 2.0, rect.min.y + 7.0),
                    Vec2::new(3.0, rect.height() - 14.0),
                );
                ui.painter().rect_filled(bar, CornerRadius::same(2), p.accent);
            }

            let text_col = if selected || resp.hovered() {
                p.text_primary
            } else {
                p.text_secondary
            };

            paint_nav_icon(
                ui.painter(),
                Pos2::new(rect.min.x + 20.0, rect.center().y),
                nav,
                if selected { p.accent } else { text_col },
            );
            ui.painter().text(
                Pos2::new(rect.min.x + 38.0, rect.center().y),
                Align2::LEFT_CENTER,
                nav.label(),
                if selected {home::bold(ui, 15.)} else {FontId::proportional(15.)},
                text_col,
            );

            if let Some((b_text, b_col)) = badge {
                let b_rect = Rect::from_min_size(
                    Pos2::new(rect.max.x - 42.0, rect.center().y - 9.5),
                    Vec2::new(34.0, 19.0),
                );
                let pill_bg = if selected {
                    p.bg_surface
                } else {
                    Color32::from_rgba_unmultiplied(b_col.r(), b_col.g(), b_col.b(), 32)
                };
                ui.painter()
                    .rect_filled(b_rect, CornerRadius::same(9), pill_bg);
                ui.painter().text(
                    b_rect.center(),
                    Align2::CENTER_CENTER,
                    b_text,
                    FontId::proportional(p.label_size(10.5)),
                    b_col,
                );
            }

            if resp.clicked() {
                self.page = nav;
                if nav == NavPage::AnimeList { self.tools.tab = 0; }
                if nav == NavPage::Seasons && self.season_results.is_empty() {
                    self.trigger_season_fetch();
                }
            }
        }

        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            self.account(ui);
            ui.add_space(5.);
            ui.horizontal(|ui| {
                let scan_label = if self.busy_tasks.contains("scan") {
                    "Scanning..."
                } else {
                    "Scan folders"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(scan_label).size(p.label_size(11.5)))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    self.trigger_library_scan();
                }

                let next_theme = match self.state.settings.theme {
                    ThemePreset::ObsidianIndigo => ThemePreset::CatppuccinMocha,
                    ThemePreset::CatppuccinMocha => ThemePreset::SakuraMidnight,
                    ThemePreset::SakuraMidnight => ThemePreset::NordicLight,
                    ThemePreset::NordicLight => ThemePreset::ObsidianIndigo,
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new("Theme").size(p.label_size(11.5)))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .on_hover_text("Cycle theme preset")
                    .clicked()
                {
                    self.state.settings.theme = next_theme;
                    self.palette = ThemePalette::from_preset(next_theme);
                    self.palette.apply_to_ctx(ctx);
                    self.persist();
                }
            });
        });
    }

    fn render_toasts(&self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let p = self.palette;
        egui::Area::new(egui::Id::new("taiga_toasts"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    for toast in self.toasts.iter().rev() {
                        let accent = match toast.kind {
                            ToastKind::Success => p.success,
                            ToastKind::Info => p.info,
                            ToastKind::Warning => p.warning,
                            ToastKind::Error => p.danger,
                        };
                        Frame::new()
                            .fill(p.bg_elevated)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 10))
                            .stroke(Stroke::new(1.2_f32, accent))
                            .show(ui, |ui| {
                                ui.set_max_width(360.0);
                                ui.horizontal(|ui| {
                                    let (r, _) =
                                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.0, accent);
                                    ui.label(
                                        RichText::new(&toast.message)
                                            .size(12.5)
                                            .color(p.text_primary),
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }
}

fn paint_poster(
    ui: &mut egui::Ui,
    size: Vec2,
    cover_url: &str,
    title: &str,
    p: &ThemePalette,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return rect;
    }
    let painter = ui.painter();
    let cr = CornerRadius::same(if size.x < 45.0 { 5 } else { 10 });

    let hash = title
        .bytes()
        .fold(2166136261u32, |acc, b| acc.wrapping_mul(16777619) ^ b as u32);
    let c1 = Color32::from_rgb(
        35 + ((hash & 0xFF) % 70) as u8,
        32 + (((hash >> 8) & 0xFF) % 65) as u8,
        70 + (((hash >> 16) & 0xFF) % 95) as u8,
    );
    painter.rect_filled(rect, cr, c1);
    painter.rect_stroke(
        rect,
        cr,
        Stroke::new(1.0_f32, p.border_subtle),
        StrokeKind::Inside,
    );

    if size.x >= 45.0 {
        let initials: String = title
            .split_whitespace()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .to_uppercase();
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            initials,
            FontId::proportional((size.x * 0.24).clamp(16.0, 38.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 55),
        );
    }

    if !cover_url.trim().is_empty() {
        let img = egui::Image::new(cover_url)
            .fit_to_exact_size(size)
            .corner_radius(cr);
        img.paint_at(ui, rect);
    }

    rect
}

fn paint_dual_progress_bar(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    watched_ratio: f32,
    avail_ratio: f32,
    watched_color: Color32,
    p: &ThemePalette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    let cr = CornerRadius::same((height / 2.0) as u8);

    painter.rect_filled(rect, cr, if p.is_dark { p.bg_canvas } else { p.border_subtle });

    if avail_ratio > 0.005 {
        let avail_rect = Rect::from_min_size(
            rect.min,
            Vec2::new(
                (rect.width() * avail_ratio.clamp(0.0, 1.0)).max(height),
                height,
            ),
        );
        painter.rect_filled(
            avail_rect,
            cr,
            Color32::from_rgba_unmultiplied(56, 189, 248, 90),
        );
    }

    if watched_ratio > 0.005 {
        let fill_rect = Rect::from_min_size(
            rect.min,
            Vec2::new(
                (rect.width() * watched_ratio.clamp(0.0, 1.0)).max(height),
                height,
            ),
        );
        painter.rect_filled(fill_rect, cr, watched_color);
    }
}

fn render_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    // Reserve the entire badge before painting so horizontal_wrapped moves it
    // to the next row instead of squeezing the label into the remaining space.
    let size = if ui.visuals().dark_mode { 12.0 } else { 12.5 };
    let label = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
    let (rect, _) = ui.allocate_exact_size(label.size() + Vec2::new(18.0, 6.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 10, color.gamma_multiply(0.12));
        ui.painter().rect_stroke(
            rect,
            10,
            Stroke::new(1.0_f32, color.gamma_multiply(0.31)),
            StrokeKind::Inside,
        );
        ui.painter().galley(rect.center() - label.size() * 0.5, label, color);
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

// ============================================================================
// SECTION 11: VIEW 1 — NOW PLAYING (ANISTHESIA + ANITOMY + CONTINUE WATCHING)
// ============================================================================

impl TaigaApp {
    fn render_now_playing(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = self.palette;

        ui.horizontal(|ui| {
            design::heading(ui,&p,"Now playing");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut rec_on = self.state.settings.enable_recognition;
                if ui.checkbox(&mut rec_on, "Live Detection").changed() {
                    self.state.settings.enable_recognition = rec_on;
                    self.sync_detector_settings();
                    self.persist();
                }
            });
        });

        ui.collapsing("Quick Watch controls",|ui|{
            ui.label("B  Save scene     Shift+B  Jump to next saved scene     Ctrl+B  Remove nearest scene");
            ui.label("I  Toggle intro / outro skipping     Ctrl+1 / Ctrl+2  Set skip start / end     Ctrl+0  Clear custom skips");
            ui.label("N  Toggle next episode countdown. Auto-play is off by default. Skip ranges apply to this series.");
        });
        ui.add_space(16.0);

        ScrollArea::vertical().show(ui, |ui| {
            if let Some(pb) = self.active_playback.clone() {
                let matched = match_anime_in_library(
                    &pb.parsed,
                    &self.state.anime_list,
                    &self.state.anime_relations,
                )
                .map(|(a, ep, sim, redir)| (a.clone(), ep, sim, redir));

                let (cover, title_str) = match &matched {
                    Some((a, _, _, _)) => (
                        a.cover_url.clone(),
                        a.display_title(self.state.settings.title_language)
                            .to_string(),
                    ),
                    None => (String::new(), pb.parsed.anime_title.clone()),
                };

                Frame::new()
                    .fill(p.bg_surface)
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(20))
                    .stroke(Stroke::new(1.2_f32, p.accent))
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            paint_poster(ui, Vec2::new(136.0, 194.0), &cover, &title_str, &p);
                            ui.add_space(18.0);

                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    render_pill(ui, "NOW DETECTED", p.success);
                                    render_pill(ui, &pb.player_name, p.info);
                                    if !pb.parsed.release_group.is_empty() {
                                        render_pill(ui, &pb.parsed.release_group, p.accent);
                                    }
                                    if !pb.parsed.video_resolution.is_empty() {
                                        render_pill(
                                            ui,
                                            &pb.parsed.video_resolution,
                                            p.accent_secondary,
                                        );
                                    }
                                    for vt in &pb.parsed.video_terms {
                                        render_pill(ui, vt, p.text_muted);
                                    }
                                });

                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(&title_str)
                                        .size(22.0)
                                        .strong()
                                        .color(p.text_primary),
                                );

                                match &matched {
                                    Some((anime, None, _, _)) => {
                                        ui.colored_label(p.warning, "No single episode in range. Automatic progress updates are paused for this file.");
                                        if ui.button("Open Details").clicked() {
                                            actions.push(UiAction::OpenInspector(anime.id));
                                        }
                                    }
                                    Some((anime, Some(ep), sim, redirected)) => {
                                        let total_str = if anime.total_episodes == 0 {
                                            "?".into()
                                        } else {
                                            anime.total_episodes.to_string()
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "Episode {} of {}  •  Match confidence {:.0}%{}",
                                                ep,
                                                total_str,
                                                sim * 100.0,
                                                if *redirected {
                                                    "  •  Redirected via Anime Relations"
                                                } else {
                                                    ""
                                                }
                                            ))
                                            .size(14.0)
                                            .color(p.text_secondary),
                                        );

                                        ui.add_space(12.0);
                                        let delay =
                                            self.state.settings.auto_update_delay_secs.max(1);
                                        let elapsed = pb.detected_at.elapsed().as_secs();
                                        let remaining = delay.saturating_sub(elapsed);
                                        let ratio = (elapsed as f32 / delay as f32).clamp(0.0, 1.0);

                                        if self.playback_updated_already && *ep == anime.watched_episodes {
                                            render_pill(ui, "Progress up to date", p.success);
                                        } else if *ep <= anime.watched_episodes {
                                            render_pill(ui, "Already watched", p.success);
                                        } else if !self.state.settings.auto_update_enabled {
                                            render_pill(ui, "Auto-update off", p.text_secondary);
                                        } else if self.playback_updated_already {
                                            render_pill(ui, "Auto-update finished", p.text_secondary);
                                        } else if self.playback_cancelled {
                                            render_pill(
                                                ui,
                                                "Auto-update skipped for this episode",
                                                p.warning,
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Auto-updating list in {}s...",
                                                    remaining
                                                ))
                                                .size(12.5)
                                                .color(p.accent),
                                            );
                                            paint_dual_progress_bar(
                                                ui,
                                                ui.available_width().min(440.0),
                                                8.0,
                                                ratio,
                                                0.0,
                                                p.accent,
                                                &p,
                                            );
                                        }

                                        ui.add_space(12.0);
                                        ui.horizontal(|ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!(
                                                            "Update to Ep {} Now",
                                                            ep
                                                        ))
                                                        .color(contrast_text(p.success))
                                                        .strong(),
                                                    )
                                                    .fill(p.success)
                                                    .corner_radius(CornerRadius::same(8)),
                                                )
                                                .clicked()
                                            {
                                                self.playback_updated_already = true;
                                                self.update_episode_for_anime(
                                                    anime.id,
                                                    *ep,
                                                    &pb.parsed.release_group,
                                                );
                                            }

                                            if ui.button("Skip Auto-Update").clicked() {
                                                self.playback_cancelled = true;
                                            }
                                            if ui.button("Open Details").clicked() {
                                                actions.push(UiAction::OpenInspector(anime.id));
                                            }
                                        });

                                        ui.add_space(10.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Quick Score:")
                                                    .size(12.0)
                                                    .color(p.text_muted),
                                            );
                                            let cur_10 = anime.user_score / 10;
                                            for s in 1..=10 {
                                                let active = cur_10 == s;
                                                let btn = egui::Button::new(
                                                    RichText::new(s.to_string()).size(11.5).color(
                                                        if active {
                                                            contrast_text(p.warning)
                                                        } else {
                                                            p.text_secondary
                                                        },
                                                    ),
                                                )
                                                .fill(if active {
                                                    p.warning
                                                } else {
                                                    p.bg_elevated
                                                })
                                                .min_size(Vec2::new(26.0, 24.0));
                                                if ui.add(btn).clicked() {
                                                    actions
                                                        .push(UiAction::SetScore(anime.id, s * 10));
                                                }
                                            }
                                        });
                                    }
                                    None => {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "Unrecognized anime (parsed episode: {:?}). Add it via Search or add a custom synonym in Anime Details.",
                                                pb.parsed.episode_number
                                            ))
                                            .color(p.warning),
                                        );
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            if ui.button("Search AniList for this Title").clicked()
                                            {
                                                self.catalog_query = pb.parsed.anime_title.clone();
                                                self.page = NavPage::Search;
                                                self.trigger_catalog_search();
                                            }
                                            if ui.button("Dismiss").clicked() {
                                                self.active_playback = None;
                                            }
                                        });
                                    }
                                }
                            });
                        });
                    });
            } else {
                let enabled=self.state.settings.enable_recognition;
                let detail=if enabled {format!("Checking {} players every {} seconds. Start an episode in a supported player.",self.state.settings.monitored_players.len(),self.state.settings.recognition_interval_secs)}
                else {"Turn on live detection to recognize episodes playing in other apps.".into()};
                design::feature(ui,&p,&self.state.anime_list,NavPage::NowPlaying,if enabled {"Waiting for playback"}else{"Live detection is off"},&detail);
            }

            ui.add_space(18.0);

            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(16))
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.collapsing("Test a filename or simulate playback", |ui|self.recognition_tester.show(ui, &p, &self.state));
                });

            ui.add_space(20.0);

            ui.label(
                RichText::new("Continue watching")
                    .font(home::bold(ui,21.))
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);

            let mut watching: Vec<&AnimeEntry> = self
                .state
                .anime_list
                .iter()
                .filter(|a| a.list_status == ListStatus::Watching && (a.total_episodes==0 || a.watched_episodes<a.total_episodes || a.rewatching))
                .collect();

            watching.sort_by_key(|a|std::cmp::Reverse(a.last_updated));
            if watching.is_empty() {
                ui.label(
                    RichText::new("No anime currently marked as Watching.").color(p.text_muted),
                );
            } else {
                let avail_w = (ui.available_width() - 8.0).max(320.0);
                let gap = 14.0_f32;
                let cols = ((avail_w + gap) / 340.0).floor().max(1.0) as usize;
                let card_w =
                    ((avail_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).floor();

                for row in watching.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for anime in row {
                            Frame::new()
                                .fill(p.bg_surface)
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(12))
                                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                                .show(ui, |ui| {
                                    let inner_w = (card_w - 24.0).max(200.0);
                                    ui.set_width(inner_w);
                                    ui.horizontal_top(|ui| {
                                        let title = anime
                                            .display_title(self.state.settings.title_language);
                                        paint_poster(
                                            ui,
                                            Vec2::new(64.0, 92.0),
                                            &anime.cover_url,
                                            title,
                                            &p,
                                        );
                                        ui.add_space(10.0);
                                        let right_w = (inner_w - 82.0).max(110.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(right_w);
                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(title)
                                                            .size(13.5)
                                                            .strong()
                                                            .color(p.text_primary),
                                                    )
                                                    .truncate()
                                                    .sense(Sense::click()),
                                                )
                                                .on_hover_text(title)
                                                .clicked()
                                            {
                                                actions.push(UiAction::OpenInspector(anime.id));
                                            }
                                            let tot = if anime.total_episodes == 0 {
                                                "?".into()
                                            } else {
                                                anime.total_episodes.to_string()
                                            };
                                            ui.label(
                                                RichText::new(format!(
                                                    "Ep {} / {}  •  ★ {:.1}",
                                                    anime.watched_episodes,
                                                    tot,
                                                    if anime.user_score > 0 {
                                                        anime.user_score as f32 / 10.0
                                                    } else {
                                                        anime.mean_score
                                                    }
                                                ))
                                                .size(11.5)
                                                .color(p.text_secondary),
                                            );
                                            ui.add_space(4.0);
                                            paint_dual_progress_bar(
                                                ui,
                                                right_w,
                                                6.0,
                                                anime.progress_ratio(),
                                                anime.availability_ratio(),
                                                p.success,
                                                &p,
                                            );
                                            ui.add_space(8.0);
                                            ui.horizontal_wrapped(|ui| {
                                                if anime.airing_status != AiringStatus::NotYetAired {
                                                    watch::Episode::next(anime).button(ui, self.state.settings.player, &p, actions);
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("+1 Ep")
                                                                .size(11.5)
                                                                .color(p.on_accent)
                                                                .strong(),
                                                        )
                                                        .fill(p.accent),
                                                    )
                                                    .clicked()
                                                {
                                                    actions.push(UiAction::IncrementEpisode(
                                                        anime.id,
                                                    ));
                                                }
                                                if anime.next_unwatched_local_file().is_some() {
                                                    if ui
                                                        .button(
                                                            RichText::new(format!(
                                                                "Play Ep {}",
                                                                anime.watched_episodes + 1
                                                            ))
                                                            .size(11.5),
                                                        )
                                                        .clicked()
                                                    {
                                                        actions
                                                            .push(UiAction::PlayNextLocal(anime.id));
                                                    }
                                                } else if ui
                                                    .button(RichText::new("Torrents").size(11.5))
                                                    .clicked()
                                                {
                                                    actions.push(UiAction::SearchTorrentsFor(
                                                        anime.title_romaji.clone(),
                                                    ));
                                                }
                                            });
                                        });
                                    });
                                });
                        }
                    });
                    ui.add_space(gap);
                }
            }
        });
    }
}

// ============================================================================
// SECTION 12: VIEW 2 — ANIME LIST (POSTER GRID + MODERN TABLE + ADVANCED QUERY)
// ============================================================================

impl TaigaApp {
    fn render_anime_list(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = self.palette;

        if self.tools.tab!=0 {
            self.tools.show(ui,&self.state,&p,actions);
            return;
        }
        ui.horizontal(|ui| {
            design::heading(ui,&p,"Anime list");
            ui.add_space(12.0);

            ui.add(
                egui::TextEdit::singleline(&mut self.list_search)
                    .desired_width((ui.available_width() - 350.0).clamp(150.0, 300.0))
                    .hint_text("Filter title, genre:fantasy, score:>8, local:yes..."),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let grid_active = self.list_view_mode == ListViewMode::PosterGrid;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Table")
                                .size(p.label_size(12.0))
                                .strong()
                                .color(if !grid_active {
                                    p.on_accent
                                } else {
                                    p.text_secondary
                                }),
                        )
                        .fill(if !grid_active {
                            p.accent
                        } else {
                            p.bg_elevated
                        }),
                    )
                    .clicked()
                {
                    self.list_view_mode = ListViewMode::CompactTable;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Grid")
                                .size(p.label_size(12.0))
                                .strong()
                                .color(if grid_active {
                                    p.on_accent
                                } else {
                                    p.text_secondary
                                }),
                        )
                        .fill(if grid_active {
                            p.accent
                        } else {
                            p.bg_elevated
                        }),
                    )
                    .clicked()
                {
                    self.list_view_mode = ListViewMode::PosterGrid;
                }

                ui.add_space(6.0);
                if paint_sort_dir_button(ui, self.sort_ascending, &p) {
                    self.sort_ascending = !self.sort_ascending;
                }
                egui::ComboBox::from_id_salt("list_sort_combo")
                    .selected_text(self.sort_field.label())
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for sf in [
                            SortField::LastUpdated,
                            SortField::Title,
                            SortField::Score,
                            SortField::Progress,
                            SortField::MeanScore,
                        ] {
                            ui.selectable_value(&mut self.sort_field, sf, sf.label());
                        }
                    });
            });
        });

        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            if ui.button("Library tools").on_hover_text("Collections, tier list, franchises and airing calendar").clicked(){self.tools.tab=1;}
            if self.state.settings.player.selector(ui) {
                self.persist();
            }
            ui.separator();
            let total_count = self.state.anime_list.len();
            let all_selected = self.status_filter.is_none();
            if status_tab_button(
                ui,
                &format!("All  {}", total_count),
                all_selected,
                p.accent,
                &p,
            ) {
                self.status_filter = None;
            }
            for st in ListStatus::all() {
                let cnt = self
                    .state
                    .anime_list
                    .iter()
                    .filter(|a| a.list_status == st)
                    .count();
                let selected = self.status_filter == Some(st);
                if status_tab_button(
                    ui,
                    &format!("{}  {}", st.label(), cnt),
                    selected,
                    st.color(&p),
                    &p,
                ) {
                    self.status_filter = Some(st);
                }
            }
        });

        ui.add_space(14.0);

        let query = self.list_search.trim().to_lowercase();
        let lang = self.state.settings.title_language;
        let mut indices: Vec<usize> = self
            .state
            .anime_list
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                if let Some(st) = self.status_filter {
                    if a.list_status != st {
                        return false;
                    }
                }
                matches_advanced_query(a, &query)
            })
            .map(|(i, _)| i)
            .collect();

        indices.sort_by(|&ia, &ib| {
            let a = &self.state.anime_list[ia];
            let b = &self.state.anime_list[ib];
            let ord = match self.sort_field {
                SortField::Title => a
                    .display_title(lang)
                    .to_lowercase()
                    .cmp(&b.display_title(lang).to_lowercase()),
                SortField::Score => a.user_score.cmp(&b.user_score),
                SortField::Progress => a
                    .progress_ratio()
                    .partial_cmp(&b.progress_ratio())
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortField::MeanScore => a
                    .mean_score
                    .partial_cmp(&b.mean_score)
                    .unwrap_or(std::cmp::Ordering::Equal),
                SortField::LastUpdated => a.last_updated.cmp(&b.last_updated),
            };
            if self.sort_ascending {
                ord
            } else {
                ord.reverse()
            }
        });

        if indices.is_empty() {
            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(32))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No anime match this filter.")
                                .size(16.0)
                                .color(p.text_secondary),
                        );
                        ui.add_space(6.0);
                        if ui.button("Clear Filters").clicked() {
                            self.list_search.clear();
                            self.status_filter = None;
                        }
                    });
                });
            return;
        }

        ScrollArea::vertical().show(ui, |ui| match self.list_view_mode {
            ListViewMode::PosterGrid => {
                let avail_w = (ui.available_width() - 10.0).max(400.0);
                let gap = 14.0_f32;
                let cols = ((avail_w + gap) / 178.0).floor().max(2.0) as usize;
                let card_w =
                    ((avail_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).floor();

                for row in indices.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &idx in row {
                            let anime = &self.state.anime_list[idx];
                            self.render_anime_card(ui, anime, card_w, actions);
                        }
                    });
                    ui.add_space(gap);
                }
            }
            ListViewMode::CompactTable => {
                let table_w = (ui.available_width() - 8.0).max(660.0);
                let inner_w = table_w - 24.0;
                let col_prog = (table_w * 0.23 - 48.0).clamp(92.0, 190.0);
                let col_score = 54.0_f32;
                let col_type = 52.0_f32;
                let col_status = 96.0_f32;
                let col_actions = 210.0_f32;
                let spacing_total = 40.0_f32;
                let col_title = (inner_w
                    - (col_prog + col_score + col_type + col_status + col_actions + spacing_total))
                    .max(104.0);

                Frame::new()
                    .fill(p.bg_surface)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 10))
                    .stroke(Stroke::new(1.0_f32, p.border_subtle))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (caption, width) in [
                                ("TITLE", col_title),
                                ("PROGRESS", col_prog),
                                ("SCORE", col_score),
                                ("TYPE", col_type),
                                ("STATUS", col_status),
                                ("ACTIONS", col_actions),
                            ] {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(width, 22.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_width(width);
                                        ui.label(RichText::new(caption).size(p.label_size(11.0)).strong().color(p.text_muted));
                                    },
                                );
                            }
                        });
                        ui.separator();

                        for (row_i, &idx) in indices.iter().enumerate() {
                            let anime = &self.state.anime_list[idx];
                            let title = anime.display_title(lang);
                            let st_col = anime.list_status.color(&p);
                            let tot = if anime.total_episodes == 0 {
                                "?".into()
                            } else {
                                anime.total_episodes.to_string()
                            };
                            let row_bg = if row_i % 2 == 1 {
                                if p.is_dark {
                                    p.bg_elevated
                                } else {
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 6)
                                }
                            } else {
                                Color32::TRANSPARENT
                            };

                            Frame::new()
                                .fill(row_bg)
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(0, 5))
                                .show(ui, |ui| {
                                    ui.set_width(inner_w);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_title, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_title);
                                                let thumb_rect = paint_poster(
                                                    ui,
                                                    Vec2::new(28.0, 38.0),
                                                    &anime.cover_url,
                                                    title,
                                                    &p,
                                                );
                                                let thumb_resp = ui.interact(
                                                    thumb_rect,
                                                    ui.make_persistent_id(("tbl_thumb", anime.id)),
                                                    Sense::click(),
                                                );
                                                if thumb_resp.clicked() {
                                                    actions.push(UiAction::OpenInspector(anime.id));
                                                }
                                                ui.add_space(6.0);
                                                let text_w = (col_title - 50.0).max(54.0);
                                                ui.vertical(|ui| {
                                                    ui.set_width(text_w);
                                                    ui.spacing_mut().item_spacing.y = 1.0;
                                                    let title_lbl = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(title)
                                                                .size(p.label_size(13.0))
                                                                .strong()
                                                                .color(p.text_primary),
                                                        )
                                                        .truncate()
                                                        .sense(Sense::click()),
                                                    );
                                                    if title_lbl.on_hover_text(title).clicked() {
                                                        actions
                                                            .push(UiAction::OpenInspector(anime.id));
                                                    }
                                                    let sub = if anime.year > 0 {
                                                        if !anime.genres.is_empty() {
                                                            format!(
                                                                "{}  •  {}",
                                                                anime.year,
                                                                anime
                                                                    .genres
                                                                    .iter()
                                                                    .take(3)
                                                                    .cloned()
                                                                    .collect::<Vec<_>>()
                                                                    .join(", ")
                                                            )
                                                        } else {
                                                            anime.year.to_string()
                                                        }
                                                    } else {
                                                        anime
                                                            .genres
                                                            .iter()
                                                            .take(3)
                                                            .cloned()
                                                            .collect::<Vec<_>>()
                                                            .join(", ")
                                                    };
                                                    if !sub.is_empty() {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(sub)
                                                                    .size(p.label_size(11.0))
                                                                    .color(p.text_muted),
                                                            )
                                                            .truncate(),
                                                        );
                                                    }
                                                });
                                            },
                                        );

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_prog, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_prog);
                                                paint_dual_progress_bar(
                                                    ui,
                                                    col_prog - 68.0,
                                                    7.0,
                                                    anime.progress_ratio(),
                                                    anime.availability_ratio(),
                                                    st_col,
                                                    &p,
                                                );
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{}/{}",
                                                        anime.watched_episodes, tot
                                                    ))
                                                    .size(p.label_size(12.0))
                                                    .strong()
                                                    .color(p.text_secondary),
                                                );
                                            },
                                        );

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_score, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_score);
                                                let score_str = if anime.user_score > 0 {
                                                    format!(
                                                        "★ {:.1}",
                                                        anime.user_score as f32 / 10.0
                                                    )
                                                } else {
                                                    "—".into()
                                                };
                                                ui.label(
                                                    RichText::new(score_str).size(p.label_size(12.5)).color(
                                                        if anime.user_score > 0 {
                                                            p.warning
                                                        } else {
                                                            p.text_muted
                                                        },
                                                    ),
                                                );
                                            },
                                        );

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_type, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_type);
                                                ui.label(
                                                    RichText::new(anime.format.label())
                                                        .size(p.label_size(12.0))
                                                        .color(p.text_secondary),
                                                );
                                            },
                                        );

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_status, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_status);
                                                render_pill(ui, anime.list_status.label(), st_col);
                                            },
                                        );

                                        ui.allocate_ui_with_layout(
                                            Vec2::new(col_actions, 40.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(col_actions);
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.spacing_mut().button_padding.x = 7.0;
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("-").size(p.label_size(12.0)),
                                                        )
                                                        .min_size(Vec2::new(26.0, 24.0)),
                                                    )
                                                    .clicked()
                                                {
                                                    actions.push(UiAction::DecrementEpisode(
                                                        anime.id,
                                                    ));
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("+1")
                                                                .size(p.label_size(11.5))
                                                                .color(p.on_accent)
                                                                .strong(),
                                                        )
                                                        .fill(p.accent)
                                                        .min_size(Vec2::new(34.0, 24.0)),
                                                    )
                                                    .clicked()
                                                {
                                                    actions.push(UiAction::IncrementEpisode(
                                                        anime.id,
                                                    ));
                                                }
                                                if anime.airing_status != AiringStatus::NotYetAired {
                                                    watch::Episode::next(anime).button(ui, self.state.settings.player, &p, actions);
                                                }
                                                if anime.next_unwatched_local_file().is_some()
                                                    && ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("Play")
                                                                    .size(p.label_size(11.0))
                                                                    .color(contrast_text(p.success))
                                                                    .strong(),
                                                            )
                                                            .fill(p.success)
                                                            .min_size(Vec2::new(36.0, 24.0)),
                                                        )
                                                        .on_hover_text("Play next local episode")
                                                        .clicked()
                                                {
                                                    actions
                                                        .push(UiAction::PlayNextLocal(anime.id));
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("...").size(p.label_size(11.5)),
                                                        )
                                                        .min_size(Vec2::new(24.0, 24.0)),
                                                    )
                                                    .on_hover_text("Details & Edit")
                                                    .clicked()
                                                {
                                                    actions
                                                        .push(UiAction::OpenInspector(anime.id));
                                                }
                                            },
                                        );
                                    });
                                });
                        }
                    });
            }
        });
    }

    fn render_anime_card(
        &self,
        ui: &mut egui::Ui,
        anime: &AnimeEntry,
        card_w: f32,
        actions: &mut Vec<UiAction>,
    ) {
        let p = self.palette;
        home::poster(ui, anime, card_w, &self.state.settings, &p, actions);
    }
}

fn matches_advanced_query(anime: &AnimeEntry, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    for token in query.split_whitespace() {
        if let Some(rest) = token.strip_prefix("genre:") {
            if !anime
                .genres
                .iter()
                .any(|g| g.to_lowercase().contains(rest))
            {
                return false;
            }
        } else if let Some(rest) = token.strip_prefix("status:") {
            if !anime.airing_status.label().to_lowercase().contains(rest)
                && !anime.list_status.label().to_lowercase().contains(rest)
            {
                return false;
            }
        } else if let Some(rest) = token.strip_prefix("local:") {
            let has_local = !anime.local_episodes.is_empty();
            if (rest == "yes" || rest == "true") && !has_local {
                return false;
            }
            if (rest == "no" || rest == "false") && has_local {
                return false;
            }
        } else if let Some(rest) = token.strip_prefix("score:>") {
            if let Ok(v) = rest.parse::<f32>() {
                if (anime.user_score as f32 / 10.0) <= v {
                    return false;
                }
            }
        } else if let Some(rest) = token.strip_prefix("ep:>") {
            if let Ok(v) = rest.parse::<u32>() {
                if anime.watched_episodes <= v {
                    return false;
                }
            }
        } else {
            let found_title = anime
                .all_searchable_titles()
                .iter()
                .any(|t| t.to_lowercase().contains(token));
            let found_genre = anime
                .genres
                .iter()
                .any(|g| g.to_lowercase().contains(token));
            let found_studio = anime
                .studios
                .iter()
                .any(|s| s.to_lowercase().contains(token));
            if !found_title && !found_genre && !found_studio {
                return false;
            }
        }
    }
    true
}

fn status_tab_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    color: Color32,
    p: &ThemePalette,
) -> bool {
    let fill = if selected { color } else { Color32::TRANSPARENT };
    let text_col = if selected {
        contrast_text(color)
    } else {
        p.text_secondary
    };
    let stroke = Stroke::NONE;
    ui.add(
        egui::Button::new(RichText::new(label).size(p.label_size(12.0)).strong().color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(16)),
    )
    .clicked()
}

// ============================================================================
// SECTION 13: VIEW 3 — SEASONS (LIVE ANILIST SEASONAL DISCOVERY CHART)
// ============================================================================

impl TaigaApp {
    fn render_seasons(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = self.palette;

        ui.horizontal(|ui| {
            design::heading(ui,&p,"Seasons");
            if ui.button("My calendar").clicked(){self.tools.tab=4;self.page=NavPage::AnimeList;}
            ui.add_space(4.0);

            egui::ComboBox::from_id_salt("season_select")
                .selected_text(self.selected_season.label())
                .width(100.0)
                .show_ui(ui, |ui| {
                    for s in AnimeSeason::all() {
                        ui.selectable_value(&mut self.selected_season, s, s.label());
                    }
                });

            if ui.button("<").clicked() {
                self.selected_year -= 1;
            }
            ui.label(
                RichText::new(self.selected_year.to_string())
                    .size(15.0)
                    .strong(),
            );
            if ui.button(">").clicked() {
                self.selected_year += 1;
            }

            let fetch_txt = if self.busy_tasks.contains("season") {
                "Loading..."
            } else {
                "Load Season"
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(fetch_txt).color(p.on_accent).strong())
                        .fill(p.accent),
                )
                .clicked()
            {
                self.trigger_season_fetch();
            }

        });
        ui.horizontal_wrapped(|ui| {
                for fmt in [
                    None,
                    Some(AnimeFormat::Tv),
                    Some(AnimeFormat::Movie),
                    Some(AnimeFormat::Ona),
                    Some(AnimeFormat::Ova),
                ] {
                    let lbl = fmt.map(|f| f.label()).unwrap_or("All");
                    if status_tab_button(ui, lbl, self.season_format_filter == fmt, p.accent, &p) {
                        self.season_format_filter = fmt;
                    }
                }
        });

        ui.add_space(14.0);

        if self.season_results.is_empty() {
            if self.busy_tasks.contains("season") {ui.spinner();} else {
                design::feature(ui,&p,&self.state.anime_list,NavPage::Seasons,"Seasonal lineup","Choose a season and year, then select Load Season to browse releases.");
            }
            return;
        }

        let filtered: Vec<&CatalogAnime> = self
            .season_results
            .iter()
            .filter(|c| {
                self.season_format_filter
                    .map(|f| c.format == f)
                    .unwrap_or(true)
            })
            .collect();

        ScrollArea::vertical().show(ui, |ui| {
            self.render_catalog_grid(ui, &filtered, actions);
        });
    }

    fn render_catalog_grid(
        &self,
        ui: &mut egui::Ui,
        items: &[&CatalogAnime],
        actions: &mut Vec<UiAction>,
    ) {
        let p = self.palette;
        let lang = self.state.settings.title_language;
        let avail_w = (ui.available_width() - 10.0).max(360.0);
        let gap = 14.0_f32;
        let cols = ((avail_w + gap) / 430.0).floor().max(1.0) as usize;
        let card_w = ((avail_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).floor();

        for row in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for cat in row {
                    let in_list = self
                        .state
                        .anime_list
                        .iter()
                        .find(|a| a.anilist_id == Some(cat.anilist_id) || a.id == cat.anilist_id);

                    let title = match lang {
                        TitleLanguage::English => cat
                            .title_english
                            .as_deref()
                            .unwrap_or(&cat.title_romaji),
                        TitleLanguage::Native => cat
                            .title_native
                            .as_deref()
                            .unwrap_or(&cat.title_romaji),
                        TitleLanguage::Romaji => &cat.title_romaji,
                    };

                    Frame::new()
                        .fill(p.bg_surface)
                        .corner_radius(CornerRadius::same(13))
                        .inner_margin(Margin::same(12))
                        .stroke(Stroke::new(
                            1.0_f32,
                            if in_list.is_some() {
                                p.success
                            } else {
                                p.border_subtle
                            },
                        ))
                        .show(ui, |ui| {
                            let inner_w = (card_w - 26.0).max(240.0);
                            ui.set_width(inner_w);
                            ui.set_min_height(201.0);
                            ui.horizontal_top(|ui| {
                                paint_poster(
                                    ui,
                                    Vec2::new(140.0, 201.0),
                                    &cat.cover_url,
                                    title,
                                    &p,
                                );
                                ui.add_space(12.0);
                                let text_w = (inner_w - 168.0).max(120.0);
                                ui.vertical(|ui| {
                                    ui.set_width(text_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title).font(home::bold(ui,18.))
                                                .color(p.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(title);

                                    let studio = cat
                                        .studios
                                        .first()
                                        .map(|s| s.as_str())
                                        .unwrap_or("Studio TBA");
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} • {} eps • ★ {:.1} • {}",
                                                cat.format.label(),
                                                if cat.total_episodes == 0 {
                                                    "?".into()
                                                } else {
                                                    cat.total_episodes.to_string()
                                                },
                                                cat.mean_score,
                                                studio
                                            ))
                                            .size(11.5)
                                            .color(p.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(truncate_str(&cat.synopsis, 120))
                                            .size(13.)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    if cat.airing_status != AiringStatus::NotYetAired {
                                        let ep = in_list.map(watch::Episode::next).unwrap_or_else(|| watch::Episode::first(cat));
                                        ep.button(ui, self.state.settings.player, &p, actions);
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if let Some(existing) = in_list {
                                            render_pill(
                                                ui,
                                                existing.list_status.label(),
                                                existing.list_status.color(&p),
                                            );
                                            if ui.small_button("Inspect").clicked() {
                                                actions.push(UiAction::OpenInspector(existing.id));
                                            }
                                        } else {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("+ Watching")
                                                            .size(11.5)
                                                            .color(contrast_text(p.success))
                                                            .strong(),
                                                    )
                                                    .fill(p.success),
                                                )
                                                .clicked()
                                            {
                                                actions.push(UiAction::AddCatalogAnime(
                                                    (*cat).clone(),
                                                    ListStatus::Watching,
                                                ));
                                            }
                                            if ui
                                                .add(egui::Button::new(
                                                    RichText::new("+ Plan").size(11.5),
                                                ))
                                                .clicked()
                                            {
                                                actions.push(UiAction::AddCatalogAnime(
                                                    (*cat).clone(),
                                                    ListStatus::PlanToWatch,
                                                ));
                                            }
                                        }
                                    });
                                });
                            });
                        });
                }
            });
            ui.add_space(gap);
        }
    }
}

// ============================================================================
// SECTION 14: VIEW 4 — TORRENTS (LIVE RSS + ANITOMY + FILTER RULES ENGINE)
// ============================================================================

impl TaigaApp {
    fn render_torrents(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = self.palette;

        ui.horizontal(|ui| {
            design::heading(ui,&p,"Torrents");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let checked_count = self.torrents.iter().filter(|t| t.checked).count();
                if ui
                    .add_enabled(
                        checked_count > 0,
                        egui::Button::new(
                            RichText::new(format!("Download Selected ({})", checked_count))
                                .color(contrast_text(p.success))
                                .strong(),
                        )
                        .fill(p.success),
                    )
                    .clicked()
                {
                    let to_dl: Vec<usize> = self
                        .torrents
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.checked)
                        .map(|(i, _)| i)
                        .collect();
                    for idx in to_dl {
                        actions.push(UiAction::DownloadTorrent(idx));
                    }
                }

                if ui
                    .button(if self.show_filter_editor {
                        "Hide Filter Rules"
                    } else {
                        "Filter Rules"
                    })
                    .clicked()
                {
                    self.show_filter_editor = !self.show_filter_editor;
                }

                let check_lbl = if self.busy_tasks.contains("rss") {
                    "Fetching..."
                } else {
                    "Check New Torrents"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(check_lbl).color(p.on_accent).strong())
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    self.trigger_rss_fetch();
                }
            });
        });

        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("RSS feed")
                    .size(12.5)
                    .color(p.text_secondary),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.state.settings.rss_feed_url)
                    .desired_width((ui.available_width()-515.).clamp(180.,360.)),
            );
            if ui.small_button("Nyaa.si (Eng)").clicked() {
                self.state.settings.rss_feed_url = "https://nyaa.si/?page=rss&c=1_2&f=0".into();
                self.persist();
                self.trigger_rss_fetch();
            }
            if ui.small_button("SubsPlease 1080p").clicked() {
                self.state.settings.rss_feed_url = "https://subsplease.org/rss/?r=1080".into();
                self.persist();
                self.trigger_rss_fetch();
            }
            ui.add_space(10.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.torrent_search)
                    .desired_width(200.0)
                    .hint_text("Filter releases..."),
            );
        });

        if self.show_filter_editor {
            ui.add_space(10.0);
            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(14))
                .stroke(Stroke::new(1.0_f32, p.accent))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Automated Filter Rules (1:1 Taiga Filter Engine)")
                            .size(14.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);

                    let mut filters_changed = false;
                    let mut remove_idx = None;
                    for (i, flt) in self.state.torrent_filters.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut flt.enabled, "").changed() {
                                filters_changed = true;
                            }
                            let act_col = match flt.action {
                                FilterAction::Prefer => p.accent,
                                FilterAction::Select => p.success,
                                FilterAction::Discard => p.danger,
                            };
                            render_pill(ui, flt.action.label(), act_col);
                            ui.label(
                                RichText::new(format!(
                                    "{} — {}: \"{}\"",
                                    flt.name,
                                    flt.field.label(),
                                    flt.value
                                ))
                                .size(12.5)
                                .color(p.text_primary),
                            );
                            if ui.small_button("x").clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    }
                    if let Some(idx) = remove_idx {
                        self.state.torrent_filters.remove(idx);
                        filters_changed = true;
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_filter_name)
                                .desired_width(130.0)
                                .hint_text("Rule name"),
                        );
                        egui::ComboBox::from_id_salt("nf_action")
                            .selected_text(self.new_filter_action.label())
                            .width(85.0)
                            .show_ui(ui, |ui| {
                                for a in [
                                    FilterAction::Prefer,
                                    FilterAction::Select,
                                    FilterAction::Discard,
                                ] {
                                    ui.selectable_value(&mut self.new_filter_action, a, a.label());
                                }
                            });
                        egui::ComboBox::from_id_salt("nf_field")
                            .selected_text(self.new_filter_field.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for f in FilterField::all() {
                                    ui.selectable_value(&mut self.new_filter_field, f, f.label());
                                }
                            });
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_filter_value)
                                .desired_width(130.0)
                                .hint_text("Value (e.g. 1080p)"),
                        );
                        if ui.button("+ Add Rule").clicked() {
                            let fid = self.next_id_counter;
                            self.next_id_counter += 1;
                            let name = if self.new_filter_name.trim().is_empty() {
                                format!(
                                    "{} {}",
                                    self.new_filter_action.label(),
                                    self.new_filter_value
                                )
                            } else {
                                self.new_filter_name.clone()
                            };
                            self.state.torrent_filters.push(TorrentFilter {
                                id: fid,
                                name,
                                enabled: true,
                                action: self.new_filter_action,
                                field: self.new_filter_field,
                                value: self.new_filter_value.clone(),
                            });
                            self.new_filter_name.clear();
                            self.new_filter_value.clear();
                            filters_changed = true;
                        }
                    });

                    if filters_changed {
                        self.evaluate_torrent_filters();
                        self.persist();
                    }
                });
        }

        ui.add_space(12.0);

        if self.torrents.is_empty() {
            if self.busy_tasks.contains("rss") {ui.spinner();} else {
                design::feature(ui,&p,&self.state.anime_list,NavPage::Torrents,"Release feed","Choose a feed and check for new releases. Your rules apply when the feed loads.");
            }
            return;
        }

        let q = self.torrent_search.trim().to_lowercase();
        ScrollArea::vertical().show(ui, |ui| {
            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for i in 0..self.torrents.len() {
                        if !q.is_empty()
                            && !self.torrents[i].raw_title.to_lowercase().contains(&q)
                            && !self.torrents[i]
                                .parsed
                                .release_group
                                .to_lowercase()
                                .contains(&q)
                        {
                            continue;
                        }

                        let state = self.torrents[i].state;
                        let row_col = match state {
                            TorrentState::Preferred => p.accent,
                            TorrentState::Selected => p.success,
                            TorrentState::Discarded => p.text_muted,
                            TorrentState::Downloaded => p.info,
                            TorrentState::Normal => p.text_primary,
                        };

                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.torrents[i].checked, "");

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let title_text = if let Some(ref mt) =
                                        self.torrents[i].matched_anime_title
                                    {
                                        format!(
                                            "{}  •  Ep {}",
                                            mt,
                                            self.torrents[i]
                                                .parsed
                                                .episode_number
                                                .map(|e| e.to_string())
                                                .unwrap_or_else(|| "?".into())
                                        )
                                    } else {
                                        truncate_str(&self.torrents[i].parsed.anime_title, 48)
                                    };
                                    ui.label(
                                        RichText::new(title_text)
                                            .size(13.0)
                                            .strong()
                                            .color(row_col),
                                    ).on_hover_text(format!("{}\n{}", self.torrents[i].raw_title, self.torrents[i].pub_date));
                                    if !self.torrents[i].parsed.release_group.is_empty() {
                                        render_pill(
                                            ui,
                                            &self.torrents[i].parsed.release_group,
                                            p.accent,
                                        );
                                    }
                                    if !self.torrents[i].parsed.video_resolution.is_empty() {
                                        render_pill(
                                            ui,
                                            &self.torrents[i].parsed.video_resolution,
                                            p.info,
                                        );
                                    }
                                    if state == TorrentState::Discarded {
                                        render_pill(ui, "DISCARDED", p.danger);
                                    } else if state == TorrentState::Downloaded {
                                        render_pill(ui, "DOWNLOADED", p.info);
                                    }
                                });
                                ui.label(
                                    RichText::new(format!(
                                        "{}  |  {}  |  S:{} / L:{}",
                                        truncate_str(&self.torrents[i].raw_title, 78),
                                        self.torrents[i].size,
                                        self.torrents[i].seeders,
                                        self.torrents[i].leechers
                                    ))
                                    .size(11.0)
                                    .color(p.text_muted),
                                );
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Download")
                                                .size(11.5)
                                                .color(p.on_accent)
                                                .strong(),
                                        )
                                        .fill(p.accent),
                                    )
                                    .clicked()
                                {
                                    actions.push(UiAction::DownloadTorrent(i));
                                }
                                let grp = self.torrents[i].parsed.release_group.clone();
                                if !grp.is_empty() {
                                    if ui
                                        .small_button("- Group")
                                        .on_hover_text("Discard this fansub group")
                                        .clicked()
                                    {
                                        actions.push(UiAction::DiscardGroup(grp.clone()));
                                    }
                                    if ui
                                        .small_button("★ Group")
                                        .on_hover_text("Prefer this fansub group")
                                        .clicked()
                                    {
                                        actions.push(UiAction::PreferGroup(grp));
                                    }
                                }
                            });
                        });
                        ui.separator();
                    }
                });
        });
    }
}

// ============================================================================
// SECTION 15: VIEW 5 — SEARCH (LIVE ANILIST CATALOG)
// ============================================================================

impl TaigaApp {
    fn render_search(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        let p = self.palette;

        design::heading(ui,&p,"Search");
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.catalog_query)
                    .desired_width((ui.available_width()-140.).min(640.)).margin(Margin::symmetric(14,9))
                    .hint_text("Search AniList by title…"),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let searching = self.busy_tasks.contains("search");
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(if searching { "Searching..." } else { "Search" })
                            .color(p.on_accent)
                            .strong(),
                    )
                    .fill(p.accent),
                )
                .clicked()
                || enter
            {
                self.trigger_catalog_search();
            }
        });

        ui.add_space(14.0);

        let query=self.catalog_query.trim().to_lowercase();
        let mut local:Vec<_>=self.state.anime_list.iter().filter(|a|query.is_empty()||a.all_searchable_titles().iter().any(|s|s.to_lowercase().contains(&query))).collect();
        local.sort_by_key(|a|std::cmp::Reverse(a.last_updated));
        let searched=!query.is_empty() && self.catalog_result_query.to_lowercase()==query;
        let mut show_all=false;
        ScrollArea::vertical().id_salt(("search",&query)).show(ui,|ui|{
            if !local.is_empty(){
                let title=if query.is_empty(){"Recently updated".into()}else{format!("In your library  ·  {}",local.len())};
                ui.label(RichText::new(title).font(home::bold(ui,19.)).color(p.text_primary));
                ui.add_space(5.);
                let w=ui.available_width()-8.;
                let cols=((w+16.)/178.).floor().max(1.) as usize;
                let width=((w+16.)/cols as f32).floor()-16.;
                let max=if searched{cols}else{local.len()};
                for row in local[..max.min(local.len())].chunks(cols){
                    ui.horizontal_top(|ui|{
                        ui.spacing_mut().item_spacing.x=16.;
                        for a in row{self.render_anime_card(ui,a,width,actions);}
                    });
                }
                if searched && local.len()>cols && ui.link("Show all library matches").clicked(){
                    show_all=true;
                }
            }
            if self.busy_tasks.contains("search"){ui.spinner();}
            else if searched {
                ui.label(RichText::new(format!("AniList  ·  {}",self.catalog_results.len())).font(home::bold(ui,19.)));
                if self.catalog_results.is_empty(){ui.label("No matching titles. Try a shorter name.");}
                let refs: Vec<_>=self.catalog_results.iter().collect();
                self.render_catalog_grid(ui,&refs,actions);
            }else if local.is_empty(){
                design::feature(ui,&p,&self.state.anime_list,NavPage::Search,"Find a series","Press Enter to search AniList by English or original title.");
            }
        });
        if show_all{
            self.list_search=self.catalog_query.clone();
            self.status_filter=None;
            self.tools.tab=0;
            self.page=NavPage::AnimeList;
        }
    }
}

// ============================================================================
// SECTION 16: VIEW 6 — HISTORY & PENDING SYNC QUEUE
// ============================================================================

impl TaigaApp {
    fn render_history(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;

        ui.horizontal(|ui| {
            design::heading(ui,&p,"History");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.state.sync_queue.is_empty() {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!(
                                    "Push Queue ({})",
                                    self.state.sync_queue.len()
                                ))
                                .color(p.on_accent)
                                .strong(),
                            )
                            .fill(p.accent),
                        )
                        .clicked()
                    {
                        self.trigger_service_sync();
                    }
                    if ui.button("Clear Queue").clicked() {
                        self.state.sync_queue.clear();
                        self.persist();
                    }
                }
            });
        });

        ui.add_space(14.0);

        // Pending Sync Queue Section
        if self.state.sync_queue.is_empty(){
            ui.label(RichText::new("No changes waiting to sync").color(p.text_secondary));
        }else{
        Frame::new()
            .fill(p.bg_surface)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .stroke(Stroke::new(1.0_f32, p.border_subtle))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!(
                        "Waiting to sync  ·  {}",
                        self.state.sync_queue.len()
                    ))
                    .size(15.0)
                    .strong()
                    .color(p.text_primary),
                );
                ui.add_space(6.0);
                {
                    let mut remove_q = None;
                    ScrollArea::vertical()
                        .id_salt("pending_sync")
                        .max_height(138.0)
                        .show_rows(ui, 32.0, self.state.sync_queue.len(), |ui, visible| {
                            for idx in visible {
                                let q = &self.state.sync_queue[idx];
                                ui.horizontal(|ui| {
                                    ui.set_height(32.0);
                                    render_pill(ui, q.status.label(), q.status.color(&p));
                                    ui.add_sized(
                                        [ui.available_width() - 160.0, 26.0],
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{}  —  Ep {}  •  Score {:.1}",
                                                q.anime_title,
                                                q.episode,
                                                q.score as f32 / 10.0
                                            ))
                                            .size(13.0)
                                            .color(p.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&q.anime_title);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Remove").clicked() {
                                            remove_q = Some(idx);
                                        }
                                        ui.label(
                                            RichText::new(
                                                q.queued_at
                                                    .with_timezone(&Local)
                                                    .format("%H:%M:%S")
                                                    .to_string(),
                                            )
                                            .size(11.5)
                                            .color(p.text_muted),
                                        );
                                    });
                                });
                            }
                        });
                    if let Some(i) = remove_q {
                        self.state.sync_queue.remove(i);
                        self.persist();
                    }
                }
            });

        }
        ui.add_space(16.);
        if self.state.history.is_empty(){
            design::feature(ui,&p,&self.state.anime_list,NavPage::History,"No activity yet","Episode updates, score changes and list edits will appear here.");
            return;
        }
        Frame::new().fill(p.bg_surface).corner_radius(16).inner_margin(18)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.history_view.show(ui, &p, &self.state.history);
            });
    }
}

// ============================================================================
// SECTION 17: Interactive Statistics is in stats.rs

// SECTION 18: VIEW 8 — SETTINGS (1:1 TAIGA PREFERENCES SUITE)
// ============================================================================

impl TaigaApp {
    fn render_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.palette;
        let mut changed = false;

        ui.horizontal(|ui| {
            design::heading(ui,&p,"Settings");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Backup & restore").clicked() {
                    self.backup_json_buffer =
                        serde_json::to_string_pretty(&self.state).unwrap_or_default();
                    self.show_backup_modal = true;
                }
                if ui.button("Data folder").clicked() {
                    let _ = open::that(data_dir_path());
                }
            });
        });

        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("TaigaRS by a2z453", "https://github.com/a2z453/taiga-rs");
            ui.label("GPLv3 · No warranty");
            ui.hyperlink_to("License and source","https://github.com/a2z453/taiga-rs/blob/main/LICENSE");
        });
        // Settings Sub-Tabs
        ui.horizontal_wrapped(|ui| {
            for (tab, lbl) in [
                (SettingsTab::Services, "Services"),
                (SettingsTab::Library, "Library"),
                (SettingsTab::Recognition, "Recognition"),
                (SettingsTab::Torrents, "Torrents"),
                (SettingsTab::Sharing, "Sharing"),
                (SettingsTab::Appearance, "Appearance"),
            ] {
                if design::tab(ui,&p,lbl,self.settings_tab==tab) {
                    self.settings_tab = tab;
                }
            }
        });

        ui.add_space(14.0);

        ScrollArea::vertical().show(ui, |ui| {
            Frame::new()
                .fill(p.bg_surface)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(20))
                .stroke(Stroke::new(1.0_f32, p.border_subtle))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    match self.settings_tab {
                        SettingsTab::Services => {
                            let settings=&mut self.state.settings;
                            ui.label(RichText::new("Connected service").font(home::bold(ui,20.)));
                            ui.add_space(4.);
                            ui.horizontal_wrapped(|ui|{
                                for svc in SyncService::all(){
                                    if design::tab(ui,&p,svc.label(),settings.active_service==svc){
                                        settings.active_service=svc;
                                        changed=true;
                                    }
                                }
                            });
                            ui.add_space(12.);
                            let (name,token,help)=match settings.active_service{
                                // AniList
                                SyncService::AniList=>(&mut settings.anilist_username,Some(&mut settings.anilist_token),"Public lists only need a username. Add an OAuth token for write sync."),
                                // MyAnimeList
                                SyncService::MyAnimeList=>(&mut settings.mal_username,Some(&mut settings.mal_token),"Use your MyAnimeList username and OAuth bearer token."),
                                // Kitsu
                                SyncService::Kitsu=>(&mut settings.kitsu_username,None,"Enter your Kitsu username to load your list."),
                            };
                            ui.label(RichText::new(help).color(p.text_secondary));
                            ui.add_space(6.);
                            ui.label("Username");
                            let width=(ui.available_width()-32.).min(460.);
                            changed|=ui.add(egui::TextEdit::singleline(name).desired_width(width).margin(Margin::symmetric(12,9))).changed();
                            if let Some(token)=token{
                                ui.label("OAuth token");
                                changed|=ui.add(egui::TextEdit::singleline(token).password(true).desired_width(width).margin(Margin::symmetric(12,9))).changed();
                            }
                            ui.add_space(6.);
                            changed|=ui.checkbox(&mut settings.auto_sync_on_startup,"Synchronize on startup").changed();
                            ui.add_space(12.);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Synchronize now")
                                            .color(p.on_accent)
                                            .strong(),
                                    )
                                    .fill(p.accent),
                                )
                                .clicked()
                            {
                                self.persist();
                                self.trigger_service_sync();
                            }
                        }

                        SettingsTab::Library => {
                            ui.label(
                                RichText::new("Local Anime Library Folders")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new("TaigaRS scans these directories recursively and matches video files to your list via Anitomy.")
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                            ui.add_space(10.0);

                            if ui
                                .checkbox(
                                    &mut self.state.settings.auto_scan_library,
                                    "Scan library folders automatically on startup",
                                )
                                .changed()
                            {
                                changed = true;
                            }

                            ui.add_space(8.0);
                            let mut remove_folder = None;
                            for (i, folder) in
                                self.state.settings.library_folders.iter().enumerate()
                            {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(folder).color(p.text_primary));
                                    if ui.small_button("Remove").clicked() {
                                        remove_folder = Some(i);
                                    }
                                });
                            }
                            if let Some(idx) = remove_folder {
                                self.state.settings.library_folders.remove(idx);
                                changed = true;
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_folder_input)
                                        .desired_width(380.0)
                                        .hint_text("e.g. D:\\Anime or /home/user/Videos/Anime"),
                                );
                                if ui.button("+ Add Folder").clicked() {
                                    let f = self.new_folder_input.trim().to_string();
                                    if !f.is_empty()
                                        && !self.state.settings.library_folders.contains(&f)
                                    {
                                        self.state.settings.library_folders.push(f);
                                        self.new_folder_input.clear();
                                        changed = true;
                                    }
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Scan Now")
                                                .color(p.on_accent)
                                                .strong(),
                                        )
                                        .fill(p.accent),
                                    )
                                    .clicked()
                                {
                                    self.persist();
                                    self.trigger_library_scan();
                                }
                            });
                        }

                        SettingsTab::Recognition => {
                            ui.label(
                                RichText::new("Anisthesia-RS Media Player Detection")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            ui.add_space(8.0);

                            if ui
                                .checkbox(
                                    &mut self.state.settings.enable_recognition,
                                    "Enable background media player recognition",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.state.settings.auto_update_enabled,
                                    "Automatically update episode progress after watch delay",
                                )
                                .changed()
                            {
                                changed = true;
                            }

                            ui.horizontal(|ui| {
                                ui.label("Auto-update delay (seconds):");
                                if ui
                                    .add(egui::Slider::new(
                                        &mut self.state.settings.auto_update_delay_secs,
                                        5..=600,
                                    ))
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Poll interval (seconds):");
                                if ui
                                    .add(egui::Slider::new(
                                        &mut self.state.settings.recognition_interval_secs,
                                        1..=15,
                                    ))
                                    .changed()
                                {
                                    changed = true;
                                }
                            });

                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Monitored Media Players")
                                    .size(14.0)
                                    .strong(),
                            );
                            let mut rem_player = None;
                            ui.horizontal_wrapped(|ui| {
                                for (i, pl) in
                                    self.state.settings.monitored_players.iter().enumerate()
                                {
                                    if ui
                                        .button(format!("{}  x", pl))
                                        .on_hover_text("Click to remove")
                                        .clicked()
                                    {
                                        rem_player = Some(i);
                                    }
                                }
                            });
                            if let Some(i) = rem_player {
                                self.state.settings.monitored_players.remove(i);
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_player_input)
                                        .desired_width(200.0)
                                        .hint_text("Process name (e.g. haruna)"),
                                );
                                if ui.button("+ Add Player").clicked() {
                                    let pl = self.new_player_input.trim().to_lowercase();
                                    if !pl.is_empty()
                                        && !self.state.settings.monitored_players.contains(&pl)
                                    {
                                        self.state.settings.monitored_players.push(pl);
                                        self.new_player_input.clear();
                                        changed = true;
                                    }
                                }
                            });

                            ui.add_space(14.0);
                            ui.separator();
                            ui.add_space(10.0);

                            // Anime Relations Editor (1:1 erengy/anime-relations)
                            ui.label(
                                RichText::new("Anime Relations (Split-Cour Episode Redirection)")
                                    .size(15.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.add_space(6.0);
                            let mut rem_rel = None;
                            for (i, rel) in self.state.anime_relations.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut rel.enabled, "").changed() {
                                        changed = true;
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "{} [ep {}–{}]  ->  {} (offset {:+})",
                                            rel.source_title,
                                            rel.source_ep_start,
                                            rel.source_ep_end,
                                            rel.target_title,
                                            rel.target_ep_offset
                                        ))
                                        .size(12.5),
                                    );
                                    if ui.small_button("x").clicked() {
                                        rem_rel = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = rem_rel {
                                self.state.anime_relations.remove(i);
                                changed = true;
                            }
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_rel_src)
                                        .desired_width(150.0)
                                        .hint_text("Source Title"),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_rel_start)
                                        .desired_width(45.0)
                                        .hint_text("Start"),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_rel_end)
                                        .desired_width(45.0)
                                        .hint_text("End"),
                                );
                                ui.label("->");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_rel_dst)
                                        .desired_width(165.0)
                                        .hint_text("Target Season Title"),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_rel_offset)
                                        .desired_width(50.0)
                                        .hint_text("Offset"),
                                );
                                if ui.button("+ Add Rule").clicked() {
                                    if !self.new_rel_src.trim().is_empty()
                                        && !self.new_rel_dst.trim().is_empty()
                                    {
                                        self.state.anime_relations.push(AnimeRelation {
                                            source_title: self.new_rel_src.trim().into(),
                                            source_ep_start: self
                                                .new_rel_start
                                                .trim()
                                                .parse()
                                                .unwrap_or(13),
                                            source_ep_end: self
                                                .new_rel_end
                                                .trim()
                                                .parse()
                                                .unwrap_or(24),
                                            target_title: self.new_rel_dst.trim().into(),
                                            target_ep_offset: self
                                                .new_rel_offset
                                                .trim()
                                                .parse()
                                                .unwrap_or(-12),
                                            enabled: true,
                                        });
                                        self.new_rel_src.clear();
                                        self.new_rel_dst.clear();
                                        changed = true;
                                    }
                                }
                            });
                        }

                        SettingsTab::Torrents => {
                            ui.label(
                                RichText::new("RSS Discovery & Torrent Client")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            ui.add_space(8.0);
                            if ui
                                .checkbox(
                                    &mut self.state.settings.torrent_auto_download,
                                    "Automatically download filter-selected torrents on RSS check",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    "Custom client executable (leave empty for OS magnet handler):",
                                );
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(
                                            &mut self.state.settings.torrent_client_path,
                                        )
                                        .desired_width(300.0)
                                        .hint_text("e.g. qbittorrent"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Client arguments (%file% = magnet/link):");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(
                                            &mut self.state.settings.torrent_client_args,
                                        )
                                        .desired_width(260.0),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                        }

                        SettingsTab::Sharing => {
                            ui.label(
                                RichText::new("Discord Rich Presence")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            ui.add_space(6.0);
                            changed |= self.discord.settings(ui, &mut self.state.settings, &p);
                            ui.add_space(14.0);
                            ui.separator();
                            ui.add_space(10.0);

                            ui.label(
                                RichText::new("HTTP Webhook Sharing (Discord / Slack / Custom)")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            if ui
                                .checkbox(
                                    &mut self.state.settings.http_share_enabled,
                                    "POST update automatically when an episode is marked watched",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.label("Webhook URL:");
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(
                                            &mut self.state.settings.http_share_url,
                                        )
                                        .desired_width(420.0)
                                        .hint_text("https://discord.com/api/webhooks/..."),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.label(
                                RichText::new("JSON Payload Template (%title%, %episode%, %total%, %score%, %status%, %group%):")
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                            if ui
                                .add(
                                    egui::TextEdit::multiline(
                                        &mut self.state.settings.http_share_template,
                                    )
                                    .desired_rows(3)
                                    .desired_width(540.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }

                        SettingsTab::Appearance => {
                            ui.label(
                                RichText::new("Theme & Visual Design")
                                    .font(home::bold(ui,16.))
                                    .color(p.text_primary),
                            );
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui|{
                                for preset in ThemePreset::all(){
                                    let theme=ThemePalette::from_preset(preset);
                                    let (r,response)=ui.allocate_exact_size(Vec2::new(150.,88.),Sense::click());
                                    let paint=ui.painter();
                                    paint.rect_filled(r,12,theme.bg_canvas);
                                    let active=self.state.settings.theme==preset;
                                    paint.rect_stroke(r,12,Stroke::new(if active{2_f32}else{1_f32},if active||response.hovered(){p.accent}else{p.border_strong}),StrokeKind::Inside);
                                    for (i,color) in [theme.accent,theme.accent_secondary,theme.success,theme.warning].into_iter().enumerate(){
                                        paint.circle_filled(r.min+Vec2::new(24.+i as f32*27.,27.),10.,color);
                                    }
                                    paint.text(r.left_bottom()+Vec2::new(12.,-22.),Align2::LEFT_CENTER,preset.label().trim_end_matches(" (Dark)"),home::bold(ui,13.),theme.text_primary);
                                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked(){
                                        self.state.settings.theme=preset;
                                        self.palette=theme;
                                        self.palette.apply_to_ctx(ctx);
                                        changed=true;
                                    }
                                }
                            });

                            ui.add_space(14.0);
                            changed |= self.state.settings.design.edit(ui,self.state.settings.theme);
                            ui.add_space(12.);
                            ui.label(
                                RichText::new("Preferred Title Language")
                                    .size(14.5)
                                    .strong(),
                            );
                            ui.horizontal(|ui| {
                                for lang in [
                                    TitleLanguage::English,
                                    TitleLanguage::Romaji,
                                    TitleLanguage::Native,
                                ] {
                                    if ui
                                        .radio_value(
                                            &mut self.state.settings.title_language,
                                            lang,
                                            lang.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });

                            ui.add_space(14.0);
                            ui.label(
                                RichText::new("Default Anime List Layout")
                                    .size(14.5)
                                    .strong(),
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .radio_value(
                                        &mut self.state.settings.default_list_view,
                                        ListViewMode::PosterGrid,
                                        "Modern Poster Grid",
                                    )
                                    .changed()
                                {
                                    self.list_view_mode = ListViewMode::PosterGrid;
                                    changed = true;
                                }
                                if ui
                                    .radio_value(
                                        &mut self.state.settings.default_list_view,
                                        ListViewMode::CompactTable,
                                        "Compact Table (Classic Taiga)",
                                    )
                                    .changed()
                                {
                                    self.list_view_mode = ListViewMode::CompactTable;
                                    changed = true;
                                }
                            });
                        }
                    }
                });
        });

        if changed {
            self.sync_detector_settings();
            self.persist();
        }
    }
}

// ============================================================================
// SECTION 19: ANIME DETAIL INSPECTOR MODAL & BACKUP MODAL
// ============================================================================

impl TaigaApp {
    fn render_inspector_modal(&mut self, ctx: &egui::Context, actions: &mut Vec<UiAction>) {
        let Some(anime_id) = self.inspected_anime_id else {
            return;
        };
        let Some(idx) = self.state.anime_list.iter().position(|a| a.id == anime_id) else {
            self.inspected_anime_id = None;
            self.edit = None;
            return;
        };

        let p = self.palette;
        let lang = self.state.settings.title_language;
        let mut open = true;
        let mut close_requested = false;
        self.edit.get_or_insert_with(|| history::Edit::new(&self.state.anime_list[idx]));
        let mut dirty_sync = false;

        let window_title = self.state.anime_list[idx].display_title(lang).to_string();

        egui::Window::new(format!(
            "Anime Details — {}",
            truncate_str(&window_title, 44)
        ))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .frame(Frame::window(&ctx.style()).fill(p.bg_surface).inner_margin(22).corner_radius(18))
        .default_size(Vec2::new(790.0, 610.0_f32.min(ctx.screen_rect().height()-135.)))
        .max_height(ctx.screen_rect().height()-110.)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let anime = &mut self.state.anime_list[idx];
                let display_title = anime.display_title(lang).to_string();

                // Top Hero Section
                ui.horizontal_top(|ui| {
                    paint_poster(
                        ui,
                        Vec2::new(164.0, 234.0),
                        &anime.cover_url,
                        &display_title,
                        &p,
                    );
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&display_title)
                                .font(home::bold(ui,24.))
                                .strong()
                                .color(p.text_primary),
                        );
                        if anime.title_romaji != display_title {
                            ui.label(
                                RichText::new(&anime.title_romaji)
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                        }
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            render_pill(ui, anime.format.label(), p.info);
                            render_pill(ui, anime.airing_status.label(), p.success);
                            render_pill(
                                ui,
                                &format!("★ {:.1} Community", anime.mean_score),
                                p.warning,
                            );
                            if anime.year > 0 {
                                render_pill(
                                    ui,
                                    &format!("{} {}", anime.season, anime.year),
                                    p.accent_secondary,
                                );
                            }
                        });
                        ui.add_space(6.0);
                        if !anime.genres.is_empty() {
                            ui.label(
                                RichText::new(format!("Genres: {}", anime.genres.join(", ")))
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );
                        }
                        if !anime.studios.is_empty() {
                            ui.label(
                                RichText::new(format!("Studios: {}", anime.studios.join(", ")))
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(truncate_str(&anime.synopsis, 360))
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(10.0);

                // Personal Tracking Controls
                ui.label(
                    RichText::new("My List & Progress")
                        .size(15.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label("Status:");
                    egui::ComboBox::from_id_salt("insp_status")
                        .selected_text(anime.list_status.label())
                        .show_ui(ui, |ui| {
                            for st in ListStatus::all() {
                                if ui
                                    .selectable_value(&mut anime.list_status, st, st.label())
                                    .changed()
                                {
                                    dirty_sync = true;
                                }
                            }
                        });

                    ui.add_space(14.0);
                    ui.label("Episodes:");
                    let max_ep = if anime.total_episodes > 0 {
                        anime.total_episodes
                    } else {
                        2000
                    };
                    if ui
                        .add(egui::DragValue::new(&mut anime.watched_episodes).range(0..=max_ep))
                        .changed()
                    {
                        dirty_sync = true;
                    }
                    let tot = if anime.total_episodes == 0 {
                        "?".into()
                    } else {
                        anime.total_episodes.to_string()
                    };
                    ui.label(format!("/ {}", tot));

                    ui.add_space(14.0);
                    ui.label("Score (0–100):");
                    if ui
                        .add(egui::DragValue::new(&mut anime.user_score).range(0..=100))
                        .changed()
                    {
                        dirty_sync = true;
                    }
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut anime.rewatching, "Rewatching").changed() {
                        dirty_sync = true;
                    }
                    ui.label("Rewatch Count:");
                    if ui
                        .add(egui::DragValue::new(&mut anime.rewatch_count).range(0..=99))
                        .changed()
                    {
                        dirty_sync = true;
                    }
                    ui.label("Start:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut anime.start_date)
                                .desired_width(92.0)
                                .hint_text("YYYY-MM-DD"),
                        )
                        .changed()
                    {
                        dirty_sync = true;
                    }
                    ui.label("Finish:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut anime.finish_date)
                                .desired_width(92.0)
                                .hint_text("YYYY-MM-DD"),
                        )
                        .changed()
                    {
                        dirty_sync = true;
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Personal Notes:")
                        .size(12.5)
                        .color(p.text_secondary),
                );
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut anime.notes)
                            .desired_rows(3)
                            .desired_width(ui.available_width()),
                    )
                    .changed()
                {
                    dirty_sync = true;
                }

                ui.add_space(12.0);
                // Custom User Synonyms (for Anitomy recognition matching)
                ui.label(
                    RichText::new("Custom Recognition Synonyms (Anitomy)")
                        .size(14.0)
                        .strong(),
                );
                let mut rem_syn = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, syn) in anime.user_synonyms.iter().enumerate() {
                        if ui.small_button(format!("{}  x", syn)).clicked() {
                            rem_syn = Some(i);
                        }
                    }
                });
                if let Some(i) = rem_syn {
                    anime.user_synonyms.remove(i);
                    dirty_sync = true;
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_synonym_input)
                            .desired_width(240.0)
                            .hint_text("Alternative filename title..."),
                    );
                    if ui.button("+ Add Synonym").clicked() {
                        let s = self.new_synonym_input.trim().to_string();
                        if !s.is_empty() && !anime.user_synonyms.contains(&s) {
                            anime.user_synonyms.push(s);
                            self.new_synonym_input.clear();
                            dirty_sync = true;
                        }
                    }
                });

                // Local Files Section
                if !anime.local_episodes.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(format!(
                            "Local Episode Files ({})",
                            anime.local_episodes.len()
                        ))
                        .size(14.0)
                        .strong(),
                    );
                    for (&ep, path) in &anime.local_episodes {
                        ui.horizontal(|ui| {
                            if ui.small_button(format!("Play Ep {:02}", ep)).clicked() {
                                actions.push(UiAction::PlayFile(path.clone()));
                            }
                            ui.label(
                                RichText::new(
                                    Path::new(path)
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or(path),
                                )
                                .size(11.5)
                                .color(p.text_muted),
                            );
                        });
                    }
                }

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);

                if anime.airing_status != AiringStatus::NotYetAired {
                    ui.horizontal(|ui| {
                        watch::Episode::next(anime).button(ui, self.state.settings.player, &p, actions);
                        ui.hyperlink_to("Search Anikoto", watch::search(anime.display_title(TitleLanguage::English)));
                    });
                }
                // Footer Quick Actions
                ui.horizontal(|ui| {
                    if ui.button("Open on Service").clicked() {
                        actions.push(UiAction::OpenServicePage(anime_id));
                    }
                    if ui.button("Find Torrents").clicked() {
                        actions.push(UiAction::SearchTorrentsFor(anime.title_romaji.clone()));
                        close_requested = true;
                    }
                    if anime.next_unwatched_local_file().is_some()
                        && ui.button("Play Next Local Episode").clicked()
                    {
                        actions.push(UiAction::PlayNextLocal(anime_id));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Remove from List")
                                        .color(contrast_text(p.danger))
                                        .strong(),
                                )
                                .fill(p.danger),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::DeleteAnime(anime_id));
                            close_requested = true;
                        }
                    });
                });
            });
        });

        if dirty_sync {
            if let Some(edit) = &mut self.edit {
                edit.changed(Instant::now());
            }
        }
        self.flush_edits(!open || close_requested);
        if !open || close_requested {
            self.inspected_anime_id = None;
        }
    }

    fn render_backup_modal(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let mut open = self.show_backup_modal;
        let mut close_requested = false;

        egui::Window::new("Backup & Restore (JSON)")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(620.0, 440.0))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Copy this JSON to back up your entire TaigaRS library & settings, or paste a backup and click Restore.")
                        .size(12.5)
                        .color(p.text_secondary),
                );
                ui.add_space(8.0);
                ScrollArea::vertical().max_height(310.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.backup_json_buffer)
                            .code_editor()
                            .desired_width(ui.available_width())
                            .desired_rows(16),
                    );
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Copy to Clipboard").clicked() {
                        ctx.copy_text(self.backup_json_buffer.clone());
                        self.push_toast(ToastKind::Success, "Backup JSON copied to clipboard.");
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Restore from JSON")
                                    .color(p.on_accent)
                                    .strong(),
                            )
                            .fill(p.accent),
                        )
                        .clicked()
                    {
                        match serde_json::from_str::<PersistedState>(&self.backup_json_buffer) {
                            Ok(restored) => {
                                self.edit = None;
                                self.inspected_anime_id = None;
                                self.state = restored;
                                self.next_id_counter = self.state.sync_queue.iter().map(|q| q.id).max().unwrap_or(100) + 1;
                                self.palette =
                                    ThemePalette::from_preset(self.state.settings.theme);
                                self.palette.apply_to_ctx(ctx);
                                self.sync_detector_settings();
                                self.persist();
                                self.push_toast(
                                    ToastKind::Success,
                                    "Successfully restored TaigaRS state from JSON!",
                                );
                                close_requested = true;
                            }
                            Err(e) => {
                                self.push_toast(
                                    ToastKind::Error,
                                    format!("Invalid backup JSON: {}", e),
                                );
                            }
                        }
                    }
                });
            });

        self.show_backup_modal = open && !close_requested;
    }
}

// ============================================================================
// SECTION 20: ENTRY POINT
// ============================================================================

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TaigaRS — Anime Tracker")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/taiga.png"))).expect("built-in TaigaRS icon"))
            .with_inner_size([1340.0, 840.0])
            .with_min_inner_size([980.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "TaigaRS — Anime Tracker",
        options,
        Box::new(|cc| Ok(Box::new(TaigaApp::new(cc)))),
    )
}
use super::*;

pub(super) fn fonts(ctx: &egui::Context) {
    let Some(root) = std::env::var_os("WINDIR") else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    let base = egui::FontFamily::Proportional;
    for (file, name) in [("segoeui.ttf", "Segoe"), ("segoeuib.ttf", "Bold")] {
        if let Ok(bytes) = fs::read(PathBuf::from(&root).join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
            let mut names = fonts.families[&base].clone();
            names.insert(0, name.into());
            fonts.families.insert(
                if name == "Bold" {
                    egui::FontFamily::Name(name.into())
                } else {
                    base.clone()
                },
                names,
            );
        }
    }
    ctx.set_fonts(fonts);
}

pub(super) fn bold(ui: &egui::Ui, size: f32) -> FontId {
    let family = egui::FontFamily::Name("Bold".into());
    if ui.fonts(|f| f.families().contains(&family)) {
        FontId::new(size, family)
    } else {
        FontId::proportional(size)
    }
}

fn upcoming(a: &AnimeEntry) -> bool {
    a.list_status == ListStatus::Watching
        && a.airing_status != AiringStatus::NotYetAired
        && (a.total_episodes == 0 || a.watched_episodes < a.total_episodes)
}

fn shade(ui: &egui::Ui, r: Rect, radius: f32) {
    let mut mesh = egui::Mesh::default();
    let rows = [
        (0., radius, 255),
        (radius * 0.08, radius * 0.61, 254),
        (radius * 0.29, radius * 0.29, 250),
        (radius * 0.62, radius * 0.08, 246),
        (radius, 0., 237),
        (r.height() * 0.32, 0., 218),
        (r.height() * 0.7, 0., 35),
        (r.height(), 0., 0),
    ];
    for (i, (height, inset, alpha)) in rows.into_iter().enumerate() {
        let color = Color32::from_rgba_unmultiplied(12, 12, 21, alpha);
        for x in [r.left() + inset, r.right() - inset] {
            mesh.colored_vertex(Pos2::new(x, r.bottom() - height), color);
        }
        let n = i as u32 * 2;
        if n > 0 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n + 1, n);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

pub(super) fn poster(
    ui: &mut egui::Ui,
    a: &AnimeEntry,
    w: f32,
    settings: &AppSettings,
    p: &ThemePalette,
    actions: &mut Vec<UiAction>,
) {
    let title = a.display_title(settings.title_language);
    let (bounds, _) =
        ui.allocate_exact_size(Vec2::new(w, (w * 1.39).round() + 75.), Sense::hover());
    if !ui.is_rect_visible(bounds) {
        return;
    }
    let mut card = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bounds)
            .layout(Layout::top_down(Align::Min)),
    );
    let r = paint_poster(
        &mut card,
        Vec2::new(w, bounds.height() - 75.),
        &a.cover_url,
        title,
        p,
    );
    let hover = ui.rect_contains_pointer(r);
    let mut hit = r;
    hit.max.y -= 50.;
    let response = ui
        .interact(hit, ui.auto_id_with("cover"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        actions.push(UiAction::OpenInspector(a.id));
    }
    let painter = ui.painter().clone();
    let score = if a.user_score > 0 {
        a.user_score as f32 / 10.
    } else {
        a.mean_score
    };
    if score > 0. && (!upcoming(a) || hover) {
        let badge = Rect::from_min_size(r.right_top() + Vec2::new(-56., 9.), Vec2::new(47., 23.));
        painter.rect_filled(badge, 7, Color32::from_black_alpha(205));
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            format!("★ {score:.1}"),
            bold(ui, 12.),
            Color32::from_rgb(255, 221, 142),
        );
    }
    if a.airing_status == AiringStatus::Airing {
        painter.circle_filled(r.min + Vec2::splat(16.), 6., Color32::BLACK);
        painter.circle_filled(
            r.min + Vec2::splat(16.),
            4.,
            Color32::from_rgb(72, 242, 167),
        );
    }
    if upcoming(a) && !hover {
        shade(
            ui,
            Rect::from_min_max(r.left_bottom() - Vec2::new(0., 62.), r.max),
            10.,
        );
        let c = r.left_bottom() + Vec2::new(20., -24.);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + Vec2::new(-4., -5.),
                c + Vec2::new(5., 0.),
                c + Vec2::new(-4., 5.),
            ],
            Color32::WHITE,
            Stroke::NONE,
        ));
        painter.text(
            c + Vec2::new(12., 0.),
            Align2::LEFT_CENTER,
            format!("Episode {}", a.watched_episodes.saturating_add(1)),
            bold(ui, 13.),
            Color32::WHITE,
        );
    }
    if hover {
        shade(
            ui,
            Rect::from_min_max(r.left_bottom() - Vec2::new(0., 95.), r.max),
            10.,
        );
        painter.rect_stroke(r, 10, Stroke::new(2_f32, p.accent), StrokeKind::Inside);
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    r.left_bottom() + Vec2::new(6., -47.),
                    r.max - Vec2::splat(6.),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        tools.spacing_mut().button_padding = Vec2::new(4., 5.);
        tools.spacing_mut().item_spacing.x = 4.;
        if a.next_unwatched_local_file().is_some() && !tools.input(|i| i.modifiers.shift) {
            if tools
                .button("Play local")
                .on_hover_text("Hold Shift for Quick watch")
                .clicked()
            {
                actions.push(UiAction::PlayNextLocal(a.id));
            }
        } else if a.airing_status != AiringStatus::NotYetAired {
            watch::Episode::next(a).button(&mut tools, settings.player, p, actions);
        }
        if tools
            .button("−1")
            .on_hover_text("Undo one episode")
            .clicked()
        {
            actions.push(UiAction::DecrementEpisode(a.id));
        }
        if tools
            .button("+1")
            .on_hover_text("Mark one episode watched")
            .clicked()
        {
            actions.push(UiAction::IncrementEpisode(a.id));
        }
    }
    let color = if upcoming(a) {
        p.accent_secondary
    } else {
        a.list_status.color(p)
    };
    let track = Rect::from_min_size(r.left_bottom() + Vec2::new(6., -7.), Vec2::new(w - 12., 3.));
    painter.rect_filled(track, 2, Color32::from_black_alpha(180));
    if a.progress_ratio() > 0. {
        painter.rect_filled(
            Rect::from_min_size(track.min, Vec2::new(track.width() * a.progress_ratio(), 3.)),
            2,
            color,
        );
    }
    card.spacing_mut().item_spacing.y = 2.;
    let mut job = egui::text::LayoutJob::simple(title.into(), bold(ui, 14.5), p.text_primary, w);
    job.wrap.max_rows = 2;
    let galley = ui.fonts(|f| f.layout_job(job));
    let (title_rect, click) = card.allocate_exact_size(Vec2::new(w, 39.), Sense::click());
    painter.galley(title_rect.min, galley, p.text_primary);
    if click
        .on_hover_text(format!("{} • {} • {}", title, a.format.label(), a.year))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        actions.push(UiAction::OpenInspector(a.id));
    }
    let total = if a.total_episodes == 0 {
        "?".into()
    } else {
        a.total_episodes.to_string()
    };
    card.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{}  /  {} eps", a.watched_episodes, total))
                .size(13.)
                .color(p.text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if upcoming(a) {
                a.format.label()
            } else {
                a.list_status.label()
            };
            ui.label(RichText::new(label).size(12.).color(if upcoming(a) {
                p.text_muted
            } else {
                color
            }));
        });
    });
}

#[test]
fn home_skips_finished_and_unreleased() {
    let mut a = default_starter_state().anime_list.remove(0);
    assert!(upcoming(&a));
    a.watched_episodes = a.total_episodes;
    assert!(!upcoming(&a));
    a.total_episodes = 0;
    assert!(upcoming(&a));
    a.airing_status = AiringStatus::NotYetAired;
    assert!(!upcoming(&a));
}

#[derive(Default)]
pub(super) struct Home {
    feed: Feed,
    loading: bool,
    failed: bool,
    updated: Option<Instant>,
    offsets: [usize; 4],
    detail: Option<CatalogAnime>,
}

#[derive(Default)]
pub(super) struct Feed {
    banners: HashMap<u64, Option<String>>,
    shows: Vec<Show>,
    schedule: Vec<Show>,
}

struct Show {
    anime: CatalogAnime,
    next: Option<(i64, u32)>,
}

const QUERY: &str = r#"
query($ids:[Int],$art:Boolean!,$discover:Boolean!,$now:Int!) {
    covers:Page(perPage:30) @include(if:$art) {
        media(id_in:$ids,type:ANIME) {id bannerImage}
    }
    charts:Page(perPage:30) @include(if:$discover) {
        media(type:ANIME,isAdult:false,sort:TRENDING_DESC) {...Card nextAiringEpisode{episode airingAt}}
    }
    schedule:Page(perPage:32) @include(if:$discover) {
        airingSchedules(airingAt_greater:$now,sort:TIME) {
            episode airingAt media{...Card isAdult}
        }
    }
}
fragment Card on Media {
    id idMal title{romaji english native} format status episodes duration season seasonYear
    averageScore genres studios(isMain:true){nodes{name}}
    description(asHtml:false) coverImage{large}
}"#;

pub(super) fn fetch(
    client: &reqwest::blocking::Client,
    ids: Vec<u64>,
    discover: bool,
) -> Result<Feed, String> {
    let body = serde_json::json!({"query":QUERY,"variables":{"ids":ids,"art":!ids.is_empty(),"discover":discover,"now":Utc::now().timestamp()}});
    let value: serde_json::Value = client
        .post("https://graphql.anilist.co")
        .timeout(Duration::from_secs(8))
        .json(&body)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|e| e.to_string())?;
    let mut feed = Feed::default();
    let data = &value["data"];
    if discover {
        let mut seen = HashSet::new();
        if let Some(slots) = data["schedule"]["airingSchedules"].as_array() {
            for slot in slots {
                let m = &slot["media"];
                if m["isAdult"].as_bool() != Some(false) {
                    continue;
                }
                if let (Some(anime), Some(time), Some(ep)) = (
                    catalog_anime(m),
                    slot["airingAt"].as_i64(),
                    slot["episode"].as_u64(),
                ) {
                    if seen.insert(anime.anilist_id) {
                        feed.schedule.push(Show {
                            anime,
                            next: Some((time, ep as u32)),
                        });
                    }
                }
            }
        }
        let results = data["charts"]["media"].as_array().ok_or("No chart data")?;
        feed.shows = results
            .iter()
            .filter_map(|m| {
                let episode = &m["nextAiringEpisode"];
                let next = episode["airingAt"]
                    .as_i64()
                    .zip(episode["episode"].as_u64())
                    .map(|(time, n)| (time, n as u32));
                Some(Show {
                    anime: catalog_anime(m)?,
                    next,
                })
            })
            .collect();
    }
    for id in ids {
        feed.banners.insert(id, None);
    }
    if let Some(covers) = data["covers"]["media"].as_array() {
        for m in covers {
            if let (Some(id), Some(url)) = (
                m["id"].as_u64(),
                m["bannerImage"]
                    .as_str()
                    .filter(|s| s.starts_with("https://")),
            ) {
                feed.banners.insert(id, Some(url.to_owned()));
            }
        }
    }
    Ok(feed)
}

impl Home {
    pub(super) fn receive(&mut self, result: Result<Feed, String>) {
        self.loading = false;
        self.failed = result.is_err();
        if let Ok(feed) = result {
            self.feed.banners.extend(feed.banners);
            if !feed.shows.is_empty() {
                self.feed.shows = feed.shows;
                self.feed.schedule = feed.schedule;
                self.updated = Some(Instant::now());
            } else if self.updated.is_none() {
                self.failed = true;
            }
        }
    }
}

fn title(a: &CatalogAnime, lang: TitleLanguage) -> &str {
    match lang {
        TitleLanguage::English => a.title_english.as_deref(),
        TitleLanguage::Native => a.title_native.as_deref(),
        TitleLanguage::Romaji => None,
    }
    .unwrap_or(&a.title_romaji)
}

fn line(ui: &egui::Ui, pos: Pos2, w: f32, text: &str, font: FontId, color: Color32, rows: usize) {
    let mut job = egui::text::LayoutJob::simple(text.into(), font, color, w);
    job.wrap.max_rows = rows;
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(pos, galley, color);
}

fn header(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    label: &str,
    offset: &mut usize,
    len: usize,
    cols: usize,
    extra: impl FnOnce(&mut egui::Ui),
) {
    let last = len.saturating_sub(cols);
    *offset = (*offset).min(last);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(bold(ui, 23.))
                .color(p.text_primary),
        );
        extra(ui);
        if last > 0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().button_padding = Vec2::new(11., 2.);
                if ui
                    .add_enabled(
                        *offset < last,
                        egui::Button::new(RichText::new("›").size(18.)),
                    )
                    .on_hover_text("Next titles")
                    .clicked()
                {
                    *offset = (*offset + cols).min(last);
                }
                if ui
                    .add_enabled(*offset > 0, egui::Button::new(RichText::new("‹").size(18.)))
                    .on_hover_text("Previous titles")
                    .clicked()
                {
                    *offset = offset.saturating_sub(cols);
                }
            });
        }
    });
    ui.add_space(3.);
}

fn artwork(ui: &egui::Ui, r: Rect, url: &str) -> bool {
    if url.is_empty() {
        return false;
    }
    let Ok(egui::load::TexturePoll::Ready { texture }) = ui.ctx().try_load_texture(
        url,
        egui::TextureOptions::LINEAR,
        egui::load::SizeHint::default(),
    ) else {
        return false;
    };
    let ratio = r.aspect_ratio() / (texture.size.x / texture.size.y);
    let span = Vec2::new(ratio.min(1.), (1. / ratio).min(1.));
    let uv = Rect::from_center_size(Pos2::new(0.5, 0.37_f32.max(span.y * 0.5)), span);
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(13)
        .paint_at(ui, r);
    true
}

fn resume(
    ui: &mut egui::Ui,
    a: &AnimeEntry,
    w: f32,
    banner: Option<&str>,
    settings: &AppSettings,
    p: &ThemePalette,
    actions: &mut Vec<UiAction>,
) {
    let name = a.display_title(settings.title_language);
    let (r, response) = ui.allocate_exact_size(Vec2::new(w, (w * 0.58).round()), Sense::click());
    let paint = ui.painter();
    paint.rect_filled(r, 13, p.bg_surface);
    if !banner.is_some_and(|url| artwork(ui, r, url)) {
        artwork(ui, r, &a.cover_url);
    }
    let mut overlay = r;
    overlay.min.y += r.height() * 0.12;
    shade(ui, overlay, 13.);
    let ep = a.watched_episodes.saturating_add(1);
    let label = if a.total_episodes == 0 {
        format!("EP {ep}")
    } else {
        format!("EP {ep} / {}", a.total_episodes)
    };
    let badge = Rect::from_min_size(r.min + Vec2::splat(12.), Vec2::new(88., 24.));
    paint.rect_filled(badge, 7, Color32::from_black_alpha(190));
    paint.text(
        badge.center(),
        Align2::CENTER_CENTER,
        label,
        bold(ui, 12.),
        Color32::WHITE,
    );
    let c = r.left_bottom() + Vec2::new(33., -44.);
    paint.circle_filled(
        c,
        18.,
        if response.hovered() {
            p.accent
        } else {
            Color32::WHITE
        },
    );
    paint.add(egui::Shape::convex_polygon(
        vec![
            c + Vec2::new(-4., -7.),
            c + Vec2::new(7., 0.),
            c + Vec2::new(-4., 7.),
        ],
        if response.hovered() {
            p.on_accent
        } else {
            Color32::BLACK
        },
        Stroke::NONE,
    ));
    line(
        ui,
        c + Vec2::new(29., -20.),
        w - 76.,
        name,
        bold(ui, 15.5),
        Color32::WHITE,
        2,
    );
    let track = Rect::from_min_size(
        r.left_bottom() + Vec2::new(14., -13.),
        Vec2::new(w - 28., 3.),
    );
    paint.rect_filled(track, 2, Color32::from_white_alpha(65));
    paint.rect_filled(
        Rect::from_min_size(track.min, Vec2::new(track.width() * a.progress_ratio(), 3.)),
        2,
        p.accent_secondary,
    );
    let local = a.next_unwatched_local_file().is_some();
    if response.hovered() {
        paint.rect_stroke(r, 13, Stroke::new(2_f32, p.accent), StrokeKind::Inside);
    }
    let player = if local {
        "Local player"
    } else {
        settings.player.name()
    };
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{name}\n{player}  ·  Episode {ep}\nRight-click for details and progress"
        ));
    if response.clicked() {
        actions.push(if local {
            UiAction::PlayNextLocal(a.id)
        } else {
            UiAction::Watch(watch::Episode::next(a))
        });
    }
    response.context_menu(|ui| {
        if ui.button("Details").clicked() {
            actions.push(UiAction::OpenInspector(a.id));
            ui.close_menu();
        }
        if ui.button("Mark episode watched").clicked() {
            actions.push(UiAction::IncrementEpisode(a.id));
            ui.close_menu();
        }
        if ui.button("Undo one episode").clicked() {
            actions.push(UiAction::DecrementEpisode(a.id));
            ui.close_menu();
        }
        let before = actions.len();
        watch::Episode::next(a).button(ui, settings.player, p, actions);
        if actions.len() != before {
            ui.close_menu();
        }
    });
}

fn countdown(seconds: i64) -> String {
    let m = (seconds.max(1) + 59) / 60;
    if m >= 1440 {
        format!("{}d {}h", m / 1440, (m % 1440) / 60)
    } else if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

fn discovery_card(
    ui: &mut egui::Ui,
    show: &Show,
    w: f32,
    lang: TitleLanguage,
    p: &ThemePalette,
    now: i64,
    airing: bool,
) -> bool {
    let a = &show.anime;
    let name = title(a, lang);
    let h = (w * 1.4).round();
    let (bounds, hit) = ui.allocate_exact_size(Vec2::new(w, h + 72.), Sense::click());
    if !ui.is_rect_visible(bounds) {
        return false;
    }
    let r = Rect::from_min_size(bounds.min, Vec2::new(w, h));
    let paint = ui.painter();
    paint.rect_filled(r, 13, p.bg_surface);
    artwork(ui, r, &a.cover_url);
    if hit.hovered() {
        paint.rect_stroke(r, 13, Stroke::new(2_f32, p.accent), StrokeKind::Inside);
    }
    let sub = if let Some((at, ep)) = show.next.filter(|_| airing) {
        let badge = Rect::from_min_size(r.min + Vec2::splat(9.), Vec2::new(67., 24.));
        paint.rect_filled(badge, 7, Color32::from_black_alpha(208));
        paint.text(
            badge.center(),
            Align2::CENTER_CENTER,
            countdown(at - now),
            bold(ui, 12.),
            Color32::WHITE,
        );
        format!("Episode {ep}   ·   {}", a.format.label())
    } else {
        let year = if a.year > 0 {
            format!("   ·   {}", a.year)
        } else {
            String::new()
        };
        format!("{}{year}", a.format.label())
    };
    line(
        ui,
        r.left_bottom() + Vec2::new(0., 8.),
        w,
        name,
        bold(ui, 15.),
        if hit.hovered() {
            p.accent
        } else {
            p.text_primary
        },
        2,
    );
    paint.text(
        r.left_bottom() + Vec2::new(0., 53.),
        Align2::LEFT_TOP,
        sub,
        FontId::proportional(13.),
        p.text_secondary,
    );
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.set_max_width(305.);
            ui.label(
                RichText::new(name)
                    .font(bold(ui, 17.))
                    .color(p.text_primary),
            );
            let mut meta = vec![a.format.label().to_owned()];
            if a.year > 0 {
                meta.push(a.year.to_string());
            }
            if a.mean_score > 0. {
                meta.push(format!("★ {:.1}", a.mean_score));
            }
            ui.label(RichText::new(meta.join("   ·   ")).color(p.accent));
            if let Some((at, ep)) = show.next {
                if let Some(date) = DateTime::from_timestamp(at, 0) {
                    ui.label(format!(
                        "Episode {ep}   ·   {}",
                        date.with_timezone(&Local).format("%a, %b %e at %H:%M")
                    ));
                }
            }
            if !a.synopsis.is_empty() {
                ui.label(RichText::new(truncate_str(&a.synopsis, 185)).color(p.text_secondary));
            }
        })
        .clicked()
}
impl TaigaApp {
    fn home_nav(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.allocate_ui(Vec2::new(158., 46.), |ui| design::brand(ui, &p));
            ui.add_space(12.);
            for (nav, label) in [
                (NavPage::Home, "Home"),
                (NavPage::AnimeList, "Library"),
                (NavPage::ForYou, "For you"),
                (NavPage::Seasons, "Seasons"),
            ] {
                if design::tab(ui, &p, label, nav == NavPage::Home) {
                    self.page = nav;
                    self.tools.tab = 0;
                    if nav == NavPage::Seasons && self.season_results.is_empty() {
                        self.trigger_season_fetch();
                    }
                }
            }
            ui.menu_button("More …", |ui| {
                for nav in [
                    NavPage::NowPlaying,
                    NavPage::Torrents,
                    NavPage::History,
                    NavPage::Statistics,
                    NavPage::Settings,
                ] {
                    if ui.button(nav.label()).clicked() {
                        self.page = nav;
                        ui.close_menu();
                    }
                }
                ui.separator();
                if self.state.settings.player.selector(ui) {
                    self.persist();
                }
                if let Some(url) = crate::profile::profile_link("feed") {
                    ui.hyperlink_to("Following and updates", url);
                }
                if ui.button("Refresh Home").clicked() {
                    self.home.updated = None;
                    self.home.failed = false;
                    ui.close_menu();
                }
                if ui.button("Synchronize").clicked() {
                    self.trigger_service_sync();
                    ui.close_menu();
                }
                if ui.button("Scan folders").clicked() {
                    self.trigger_library_scan();
                    ui.close_menu();
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, hit) = ui.allocate_exact_size(Vec2::splat(38.), Sense::click());
                ui.painter().circle_filled(r.center(), 18., p.accent_soft);
                paint_nav_icon(ui.painter(), r.center(), NavPage::Profile, p.accent);
                if hit.on_hover_text("My profile").clicked() {
                    self.page = NavPage::Profile;
                }
                let (r, hit) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                paint_nav_icon(ui.painter(), r.center(), NavPage::Search, p.text_primary);
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.catalog_query)
                        .desired_width((ui.available_width() - 24.).clamp(100., 280.))
                        .margin(Margin::symmetric(13, 8))
                        .hint_text("Search your library and AniList…"),
                );
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::K)) {
                    field.request_focus();
                }
                if hit.on_hover_text("Search (Ctrl+K)").clicked()
                    || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.page = NavPage::Search;
                    self.trigger_catalog_search();
                }
            });
        });
        ui.add_space(5.);
        ui.separator();
        if self.home.failed {
            ui.horizontal(|ui| {
                ui.label("Couldn’t refresh Home. Your library is still available.");
                if ui.button("Retry AniList").clicked() {
                    self.home.failed = false;
                    self.home.updated = None;
                }
            });
        } else {
            ui.add_space(6.);
        }
    }

    pub(super) fn render_home(&mut self, ui: &mut egui::Ui, actions: &mut Vec<UiAction>) {
        self.home_nav(ui);
        let p = self.palette;
        let settings = &self.state.settings;
        let mut player = settings.player;
        let lang = settings.title_language;
        let mut library: Vec<_> = self.state.anime_list.iter().collect();
        library.sort_by_key(|a| std::cmp::Reverse(a.last_updated));
        let queue: Vec<_> = library.iter().copied().filter(|a| upcoming(a)).collect();
        let planned: Vec<_> = library
            .iter()
            .copied()
            .filter(|a| a.list_status == ListStatus::PlanToWatch)
            .collect();
        let width = ui.available_width() - 8.;
        let cols = ((width + 16.) / 295.).floor().clamp(2., 6.) as usize;
        let posters = ((width + 16.) / 164.).floor().max(3.) as usize;
        let poster_w = ((width + 16.) / posters as f32).floor() - 16.;
        let now = Utc::now().timestamp();
        ScrollArea::vertical().id_salt("discovery").show(ui, |ui| {
            ui.set_width(width);
            if !queue.is_empty() {
                header(
                    ui,
                    &p,
                    "Continue watching",
                    &mut self.home.offsets[0],
                    queue.len(),
                    cols,
                    |ui| {
                        ui.add_space(6.);
                        player.player_menu(ui);
                    },
                );
                let first = self.home.offsets[0];
                let w = ((width + 16.) / cols as f32).floor() - 16.;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    for a in queue.iter().skip(first).take(cols) {
                        let art = a
                            .anilist_id
                            .and_then(|id| self.home.feed.banners.get(&id))
                            .and_then(|url| url.as_deref());
                        resume(ui, a, w, art, settings, &p, actions);
                    }
                });
                ui.add_space(15.);
            }
            if self.home.loading && self.home.feed.shows.is_empty() {
                ui.spinner();
            }
            if !self.home.loading && !self.home.failed {
                let discover = self
                    .home
                    .updated
                    .is_none_or(|t| t.elapsed() > Duration::from_secs(900));
                let ids: Vec<_> = queue
                    .iter()
                    .skip(self.home.offsets[0])
                    .take(cols * 2)
                    .filter_map(|a| a.anilist_id)
                    .filter(|id| !self.home.feed.banners.contains_key(id))
                    .collect();
                if discover || !ids.is_empty() {
                    self.home.loading = self
                        .cmd_tx
                        .send(WorkerCommand::HomeFeed(ids, discover))
                        .is_ok();
                    self.home.failed = !self.home.loading;
                }
            }
            let mut airing: Vec<_> = self
                .home
                .feed
                .schedule
                .iter()
                .filter(|s| s.next.is_some_and(|(at, _)| at > now))
                .collect();
            airing.sort_by_key(|s| s.next);
            let trending: Vec<_> = self
                .home
                .feed
                .shows
                .iter()
                .filter(|s| {
                    !airing
                        .iter()
                        .take(posters)
                        .any(|a| a.anime.anilist_id == s.anime.anilist_id)
                })
                .collect();
            for (index, label, list) in [(1, "Airing soon", airing), (2, "Trending now", trending)]
            {
                if list.is_empty() {
                    continue;
                }
                header(
                    ui,
                    &p,
                    label,
                    &mut self.home.offsets[index],
                    list.len(),
                    posters,
                    |_| {},
                );
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    for show in list.iter().skip(self.home.offsets[index]).take(posters) {
                        if discovery_card(ui, show, poster_w, lang, &p, now, index == 1) {
                            self.home.detail = Some(show.anime.clone());
                        }
                    }
                });
                ui.add_space(14.);
            }
            let (label, list) = if !planned.is_empty() {
                ("Plan to watch", &planned)
            } else {
                ("Your library", &library)
            };
            if !list.is_empty() {
                header(
                    ui,
                    &p,
                    label,
                    &mut self.home.offsets[3],
                    list.len(),
                    posters,
                    |_| {},
                );
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    for a in list.iter().skip(self.home.offsets[3]).take(posters) {
                        poster(ui, a, poster_w, settings, &p, actions);
                    }
                });
            } else if ui.button("Connect a list").clicked() {
                self.page = NavPage::Settings;
                self.settings_tab = SettingsTab::Services;
            }
        });
        if let Some(a) = &self.home.detail {
            let mut open = true;
            let mut close = false;
            egui::Window::new("Series details")
                .frame(
                    Frame::window(&ui.ctx().style())
                        .fill(p.bg_surface)
                        .inner_margin(20)
                        .corner_radius(17),
                )
                .id(egui::Id::new("home_detail"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.horizontal_top(|ui| {
                        paint_poster(ui, Vec2::new(195., 276.), &a.cover_url, title(a, lang), &p);
                        ui.add_space(10.);
                        ui.vertical(|ui| {
                            ui.set_width(410.);
                            ui.label(
                                RichText::new(title(a, lang))
                                    .font(bold(ui, 23.))
                                    .color(p.text_primary),
                            );
                            ui.label(RichText::new(a.genres.join("   ·   ")).color(p.accent));
                            if let Some((at, ep)) = self
                                .home
                                .feed
                                .schedule
                                .iter()
                                .chain(self.home.feed.shows.iter())
                                .find(|s| s.anime.anilist_id == a.anilist_id)
                                .and_then(|s| s.next)
                            {
                                if let Some(date) = DateTime::from_timestamp(at, 0) {
                                    ui.label(format!(
                                        "Episode {ep}   ·   {}",
                                        date.with_timezone(&Local).format("%a, %b %e at %H:%M %Z")
                                    ));
                                }
                            }
                            ScrollArea::vertical().max_height(142.).show(ui, |ui| {
                                ui.label(RichText::new(&a.synopsis).color(p.text_secondary));
                            });
                            ui.horizontal_wrapped(|ui| {
                                let existing =
                                    library.iter().find(|e| e.anilist_id == Some(a.anilist_id));
                                if a.airing_status != AiringStatus::NotYetAired {
                                    let ep = existing
                                        .map(|e| watch::Episode::next(e))
                                        .unwrap_or_else(|| watch::Episode::first(a));
                                    let before = actions.len();
                                    ep.button(ui, settings.player, &p, actions);
                                    close = actions.len() > before;
                                }
                                if let Some(e) = existing {
                                    if ui.button("Edit in library").clicked() {
                                        actions.push(UiAction::OpenInspector(e.id));
                                        close = true;
                                    }
                                } else if ui.button("+ Plan to watch").clicked() {
                                    actions.push(UiAction::AddCatalogAnime(
                                        a.clone(),
                                        ListStatus::PlanToWatch,
                                    ));
                                    close = true;
                                }
                                ui.hyperlink_to(
                                    "AniList",
                                    format!("https://anilist.co/anime/{}", a.anilist_id),
                                );
                            });
                        });
                    });
                });
            if !open || close || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.home.detail = None;
            }
        }
        if player != settings.player {
            self.state.settings.player = player;
            self.persist();
        }
    }
}

#[test]
fn release_countdown_rounds_up() {
    assert_eq!(countdown(30), "1m");
    assert_eq!(countdown(3601), "1h 1m");
    assert_eq!(countdown(90000), "1d 1h");
}

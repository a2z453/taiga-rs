use super::*;

pub(super) fn heading(ui: &mut egui::Ui, p: &ThemePalette, title: &str) {
    ui.label(
        RichText::new(title)
            .font(home::bold(ui, 29.))
            .color(p.text_primary),
    );
}

pub(super) fn tab(ui: &mut egui::Ui, p: &ThemePalette, label: &str, active: bool) -> bool {
    let ink = if active {
        p.text_primary
    } else {
        p.text_secondary
    };
    let response = ui.add(
        egui::Button::new(RichText::new(label).font(home::bold(ui, 14.)).color(ink))
            .fill(if active {
                p.accent_soft
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::NONE)
            .corner_radius(9),
    );
    if active {
        let r = response.rect;
        ui.painter().rect_filled(
            Rect::from_center_size(r.center_bottom(), Vec2::new(r.width() - 18., 2.)),
            1,
            p.accent,
        );
    }
    response.clicked()
}

pub(super) fn brand(ui: &mut egui::Ui, p: &ThemePalette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.), Sense::hover());
    let pt = |x, y| r.left_center() + Vec2::new(x, y);
    let paint = ui.painter();
    paint.add(egui::Shape::convex_polygon(
        vec![pt(10., -14.), pt(42., -14.), pt(36., -5.), pt(4., -5.)],
        p.accent,
        Stroke::NONE,
    ));
    paint.add(egui::Shape::convex_polygon(
        vec![pt(19., -2.), pt(29., -2.), pt(19., 15.), pt(9., 15.)],
        p.accent,
        Stroke::NONE,
    ));
    paint.add(egui::Shape::convex_polygon(
        vec![pt(32., -2.), pt(39., -2.), pt(29., 15.), pt(22., 15.)],
        p.accent_secondary,
        Stroke::NONE,
    ));
    let name = paint.text(
        pt(48., -1.),
        Align2::LEFT_CENTER,
        "Taiga",
        home::bold(ui, 26.),
        p.text_primary,
    );
    paint.text(
        name.right_center(),
        Align2::LEFT_CENTER,
        "RS",
        home::bold(ui, 26.),
        p.accent,
    );
}

pub(super) fn feature(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    library: &[AnimeEntry],
    nav: NavPage,
    title: &str,
    detail: &str,
) {
    let w = ui.available_width() - 2.;
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 166.), Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(r, 18, p.bg_surface.lerp_to_gamma(p.accent, 0.065));
    let paint = paint.with_clip_rect(r.shrink(1.).intersect(ui.clip_rect()));
    let center = r.right_center() - Vec2::new(146., 0.);
    for i in 0..9 {
        paint.circle_stroke(
            center,
            96. + i as f32 * 12.,
            Stroke::new(1_f32, p.accent.gamma_multiply(0.15)),
        );
    }
    let mut covers: Vec<_> = library.iter().filter(|a| !a.cover_url.is_empty()).collect();
    match nav {
        NavPage::NowPlaying => covers.sort_by_key(|a| a.list_status != ListStatus::Watching),
        NavPage::ForYou => covers.sort_by_key(|a| std::cmp::Reverse(a.user_score)),
        NavPage::Seasons => covers.sort_by_key(|a| std::cmp::Reverse(a.year)),
        NavPage::History => covers.sort_by_key(|a| std::cmp::Reverse(a.last_updated)),
        NavPage::Torrents => covers.sort_by_key(|a| a.airing_status != AiringStatus::Airing),
        _ => {}
    }
    let arrangement: &[(f32, f32, f32)] = match covers.len() {
        0 => &[],
        1 => &[(0., 0., 0.)],
        2 => &[(-42., 5., -0.09), (42., -4., 0.09)],
        _ => &[(-76., 9., -0.09), (76., 9., 0.09), (0., -6., 0.)],
    };
    let mut art = covers.into_iter();
    for &(x, y, angle) in arrangement {
        let Some(a) = art.next() else { break };
        let cover = Rect::from_center_size(center + Vec2::new(x, y), Vec2::new(96., 136.));
        if !ui.is_rect_visible(cover) {
            continue;
        }
        if x == 0. {
            paint.rect_filled(cover.expand(4.), 12, p.bg_surface);
        }
        egui::Image::new(&a.cover_url)
            .rotate(angle, Vec2::splat(0.5))
            .corner_radius(9)
            .paint_at(ui, cover);
    }
    let start = r.min + Vec2::new(26., 24.);
    paint.circle_filled(start + Vec2::splat(16.), 17., p.accent_soft);
    paint_nav_icon(&paint, start + Vec2::splat(16.), nav, p.accent);
    let width = (w - 315.).max(100.);
    for (t, y, font, c) in [
        (title, 41., home::bold(ui, 21.), p.text_primary),
        (detail, 76., FontId::proportional(14.), p.text_secondary),
    ] {
        let mut job = egui::text::LayoutJob::simple(t.into(), font, c, width);
        job.wrap.max_rows = if y < 50. { 1 } else { 3 };
        let galley = ui.fonts(|f| f.layout_job(job));
        paint.galley(start + Vec2::new(0., y), galley, c);
    }
}

impl TaigaApp {
    pub(super) fn account(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let svc = self.state.settings.active_service;
        let user = match svc {
            SyncService::AniList => &self.state.settings.anilist_username,
            SyncService::MyAnimeList => &self.state.settings.mal_username,
            SyncService::Kitsu => &self.state.settings.kitsu_username,
        };
        let name = if user.trim().is_empty() {
            "Local library"
        } else {
            user.trim()
        };
        let pending = self.state.sync_queue.len();
        let label = if self.busy_tasks.contains("sync") {
            "Syncing…".into()
        } else if pending > 0 {
            format!("Synchronize  ·  {pending}")
        } else {
            "Synchronize".into()
        };
        let sync = ui
            .add_sized(
                [ui.available_width(), 32.],
                egui::Button::new(
                    RichText::new(label)
                        .font(home::bold(ui, 13.))
                        .color(p.text_primary),
                )
                .fill(p.bg_elevated),
            )
            .clicked();
        let (r, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.), Sense::click());
        let c = r.left_center() + Vec2::new(21., 0.);
        let paint = ui.painter();
        if response.hovered() {
            paint.rect_filled(r, 10, p.bg_surface);
        }
        paint.circle_filled(c, 18., p.accent_soft);
        paint.text(
            c,
            Align2::CENTER_CENTER,
            name.chars().next().unwrap_or('T').to_uppercase(),
            home::bold(ui, 16.),
            p.accent,
        );
        paint.text(
            c + Vec2::new(28., -9.),
            Align2::LEFT_CENTER,
            truncate_str(name, 14),
            home::bold(ui, 14.),
            p.text_primary,
        );
        paint.text(
            c + Vec2::new(28., 10.),
            Align2::LEFT_CENTER,
            svc.label(),
            FontId::proportional(12.),
            p.text_secondary,
        );
        if sync {
            self.trigger_service_sync();
        }
        if response.on_hover_text("Open profile").clicked() {
            self.page = NavPage::Profile;
        }
    }
}

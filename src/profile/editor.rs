use super::*;
pub(super) const ACHIEVEMENTS_TAB: usize = 6;
fn order<T>(ui: &mut egui::Ui, items: &mut Vec<T>, i: usize) -> bool {
    if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
        items.swap(i, i - 1);
    }
    if ui
        .add_enabled(i + 1 < items.len(), egui::Button::new("↓"))
        .clicked()
    {
        items.swap(i, i + 1);
    }
    if ui.small_button("Remove").clicked() {
        items.remove(i);
        return true;
    }
    false
}
fn choose(
    ui: &mut egui::Ui,
    ids: &mut Vec<u64>,
    s: &PersistedState,
    search: &mut String,
    single: bool,
    imported: Option<&BTreeMap<u64, import::Favorite>>,
) {
    let lang = s.settings.title_language;
    for i in 0..ids.len() {
        let title = s
            .anime_list
            .iter()
            .find(|a| a.id == ids[i])
            .map(|a| a.display_title(lang))
            .or_else(|| imported?.get(&ids[i]).map(|a| a.title.as_str()))
            .unwrap_or("Unavailable");
        if ui
            .horizontal(|ui| {
                let removed = order(ui, ids, i);
                ui.add(egui::Label::new(title).truncate());
                removed
            })
            .inner
        {
            break;
        }
    }
    ui.add(
        egui::TextEdit::singleline(search)
            .hint_text("Find a title in your library")
            .desired_width(f32::INFINITY),
    );
    let q = search.to_lowercase();
    ScrollArea::vertical()
        .id_salt("choices")
        .max_height(185.)
        .show(ui, |ui| {
            for a in &s.anime_list {
                if !ids.contains(&a.id)
                    && (q.is_empty()
                        || a.all_searchable_titles()
                            .iter()
                            .any(|t| t.to_lowercase().contains(&q)))
                {
                    if ui.button(format!("+  {}", a.display_title(lang))).clicked() {
                        if single {
                            ids.clear();
                        }
                        ids.push(a.id);
                        search.clear();
                    }
                }
            }
        });
}

pub(super) fn edit(
    ui: &mut egui::Ui,
    v: &mut Profile,
    s: &PersistedState,
    p: &ThemePalette,
    tab: &mut usize,
    search: &mut String,
    progress: &achievements::Progress,
) {
    ui.add_space(12.);
    ui.horizontal_wrapped(|ui| {
        for (i, name) in [
            "Identity",
            "Design & music",
            "Showcase",
            "Characters",
            "Collections",
            "Reviews",
            "Achievements",
            "Wardrobe",
            "Layout",
            "Privacy",
        ]
        .iter()
        .enumerate()
        {
            if ui.selectable_value(tab, i, *name).clicked() {
                search.clear();
            }
        }
    });
    ui.push_id(*tab,|ui| { match *tab{
        0=>section(ui,"Identity",p,|ui|{
            ui.label("Display name");
            ui.add(egui::TextEdit::singleline(&mut v.name).char_limit(40));
            ui.label("Bio  ·  Markdown supported");
            ui.add(egui::TextEdit::multiline(&mut v.bio).desired_rows(5).desired_width(f32::INFINITY).char_limit(4000).hint_text("Favorite genres, current obsessions, **hot takes**…"));
            ui.label("Social links  ·  HTTPS only");
            v.links.resize(4,String::new());
            for url in &mut v.links{ui.add(egui::TextEdit::singleline(url).desired_width(400.).hint_text("https://…"));}
        }),
        1=>section(ui,"Appearance",p,|ui|{
            ui.small("PNG, JPEG, WebP or animated GIF. Keep your files on this PC.");
            v.avatar.pick(ui,"Choose avatar");v.banner.pick(ui,"Choose banner"); if !v.banner.path.is_empty(){ui.add(egui::Slider::new(&mut v.focus,0.0..=1.0).show_value(false).text("Banner position  ·  top to bottom"));}
            ui.add_space(9.);
            ui.horizontal_wrapped(|ui|{
                for (name,a,b,c) in [
                    ("Orchid",[44,35,107],[143,74,152],[197,174,255]),
                    ("Lagoon",[7,58,79],[11,139,133],[97,231,215]),
                    ("Sunset",[116,36,79],[229,121,67],[255,182,123]),
                    ("Graphite",[15,18,28],[63,71,93],[193,208,238])
                ]{if ui.button(name).clicked(){v.start=a;v.end=b;v.accent=c;}}
            });
            ui.horizontal_wrapped(|ui|{
                ui.label("Gradient");ui.color_edit_button_srgb(&mut v.start);ui.color_edit_button_srgb(&mut v.end);
                ui.label("Accent");ui.color_edit_button_srgb(&mut v.accent);
            });
            ui.separator();
            studio::design(ui,v,s);
            ui.separator();
            ui.label("Profile music  ·  plays on request");
            ui.horizontal(|ui|{
                if ui.button("Choose track").clicked(){
                    if let Some(path)=rfd::FileDialog::new().add_filter("Audio",&["mp3","flac","wav","ogg"]).pick_file(){v.music=path.to_string_lossy().into_owned();}
                }
                if !v.music.is_empty(){ui.label(filename(&v.music));if ui.button("Remove").clicked(){v.music.clear();}}
            });
        }),
        2=>{
            section(ui,"Pinned anime",p,|ui|{
                let mut ids=v.pin.into_iter().collect();
                ui.push_id("pin",|ui|choose(ui,&mut ids,s,search,true,None));
                v.pin=ids.first().copied();
            });
            section(ui,"Favorites in display order",p,|ui|{ui.push_id("favorites",|ui|choose(ui,&mut v.favorites,s,search,false,Some(&v.imported)));});
        }
        3=>section(ui,"Character showcase",p,|ui|{
            if ui.button("+ Add character").clicked(){v.characters.push(Character::default());}
            for i in 0..v.characters.len(){
                if ui.push_id(i,|ui|{
                    ui.separator();
                    ui.horizontal_wrapped(|ui|{
                        ui.add(egui::TextEdit::singleline(&mut v.characters[i].name).hint_text("Character name").char_limit(64));
                        order(ui,&mut v.characters,i)
                    }).inner
                }).inner{break;}
                v.characters[i].art.pick(ui,"Choose portrait");
            }
        }),
        4=>section(ui,"Custom collections",p,|ui|{
            if ui.button("+ New collection").clicked(){v.lists.push(Collection{name:format!("Collection {}",v.lists.len()+1),..Default::default()});}
            for i in 0..v.lists.len(){
                if ui.horizontal(|ui|{ui.text_edit_singleline(&mut v.lists[i].name);order(ui,&mut v.lists,i)}).inner{break;}
                let list=&mut v.lists[i];
                ui.push_id(i,|ui|{
                    ui.checkbox(&mut list.visible,"Include when collections are visible");
                    egui::CollapsingHeader::new(format!("Manage titles ({})",list.ids.len())).id_salt("titles").show(ui,|ui|choose(ui,&mut list.ids,s,search,false,None));
                });
                ui.separator();
            }
        }),
        5=>section(ui,"Profile reviews",p,|ui|{
            ui.small("Private library notes stay separate. Enable Reviews in Privacy to include these in the visitor preview.");
            ui.add(egui::TextEdit::singleline(search).hint_text("Find an anime to review").desired_width(f32::INFINITY));
            let q=search.to_lowercase();
            ScrollArea::vertical().max_height(115.).show(ui,|ui|{
                for a in &s.anime_list{
                    if !v.reviews.iter().any(|(id,_)|*id==a.id) && (q.is_empty()||a.all_searchable_titles().iter().any(|t|t.to_lowercase().contains(&q))){
                        if ui.button(format!("+  {}",a.display_title(s.settings.title_language))).clicked(){
                            v.reviews.insert(0,(a.id,String::new()));search.clear();
                        }
                    }
                }
            });
            for i in 0..v.reviews.len(){
                let title=s.anime_list.iter().find(|a|a.id==v.reviews[i].0).map_or("Unavailable",|a|a.display_title(s.settings.title_language));
                if ui.horizontal(|ui|{ui.strong(title);order(ui,&mut v.reviews,i)}).inner{break;}
                ui.add(egui::TextEdit::multiline(&mut v.reviews[i].1).char_limit(4000).hint_text("What did you think?").desired_width(f32::INFINITY));
            }
        }),
        ACHIEVEMENTS_TAB=>achievements::edit(ui,v,s,p,progress),
        7=>v.studio.outfit(ui,p,progress),
        8=>v.studio.order(ui,p),
        _=>section(ui,"Visitor visibility",p,|ui|{
            ui.checkbox(&mut v.private,"Hide my entire profile");
            ui.small("Only checked sections appear in the preview. Collections also need their own visibility switch.");
            ui.add_enabled_ui(!v.private,|ui|{
                for name in SECTIONS{
                    let mut on=v.public.contains(name);
                    if ui.checkbox(&mut on,name).changed(){if on{v.public.insert(name.into());}else{v.public.remove(name);}}
                }
            });
        })
    }});
}

fn progress(e: &HistoryEvent) -> Option<u32> {
    for part in e.detail.split(" · ").flat_map(|v| v.split(", ")) {
        let part = part.trim();
        if let Some(pair) = part
            .strip_prefix("Episode ")
            .or_else(|| part.strip_prefix("Ep "))
            .or_else(|| part.strip_prefix("Progress "))
        {
            if let Some((a, b)) = pair.split_once(" -> ").or_else(|| pair.split_once(" → ")) {
                let n = b.split_whitespace().next()?.parse::<u32>().ok()?;
                if n > a.parse::<u32>().ok()? {
                    return Some(n);
                }
            }
        }
    }
    None
}

pub(super) fn details(
    ui: &mut egui::Ui,
    s: &PersistedState,
    v: &Profile,
    p: &ThemePalette,
    visitor: bool,
    genre: &mut String,
    id: usize,
) {
    let accent = rgb(v.accent);
    let watched: Vec<_> = s
        .anime_list
        .iter()
        .filter(|a| a.watched_episodes > 0 || a.list_status == ListStatus::Completed)
        .collect();
    if id == 7 {
        let mut genres = BTreeMap::<&str, usize>::new();
        for a in &watched {
            for g in &a.genres {
                *genres.entry(g).or_default() += 1;
            }
        }
        section(ui, "Taste DNA", p, |ui| {
            let mut sorted: Vec<_> = genres.into_iter().collect();
            sorted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            for (g, n) in sorted.into_iter().take(8) {
                let fraction = n as f32 / watched.len().max(1) as f32;
                let (r, res) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.), Sense::click());
                let paint = ui.painter();
                let track = Rect::from_center_size(
                    r.center() + Vec2::new(13., 0.),
                    Vec2::new((r.width() - 213.).max(4.), 7.),
                );
                paint.rect_filled(track, 4, p.bg_elevated);
                paint.rect_filled(
                    Rect::from_min_size(track.min, Vec2::new(track.width() * fraction, 7.)),
                    4,
                    accent,
                );
                paint.text(
                    r.left_center(),
                    Align2::LEFT_CENTER,
                    g,
                    FontId::proportional(14.),
                    if res.hovered() || genre == g {
                        p.profile_ink(accent)
                    } else {
                        p.text_primary
                    },
                );
                paint.text(
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    format!("{n}   ·   {:.0}%", fraction * 100.),
                    FontId::proportional(13.),
                    p.text_secondary,
                );
                if res.clicked() {
                    if genre == g {
                        genre.clear();
                    } else {
                        *genre = g.to_owned();
                    }
                }
            }
            if !genre.is_empty() {
                if visitor {
                    ui.small(format!(
                        "{genre}  ·  Share of watched titles with this genre"
                    ));
                } else {
                    ui.label(
                        watched
                            .iter()
                            .filter(|a| a.genres.contains(genre))
                            .map(|a| a.display_title(s.settings.title_language))
                            .collect::<Vec<_>>()
                            .join("  /  "),
                    );
                }
            }
        });
    }
    if id == 7 {
        return;
    }
    let mut events = s.history.as_slice();
    if events.len() >= 2 && history::demo_pair(&events[events.len() - 2..]) {
        events = &events[..events.len() - 2];
    }
    let log: Vec<_> = events
        .iter()
        .filter_map(|e| {
            Some((
                e,
                progress(e)?,
                e.timestamp.with_timezone(&Local).date_naive(),
            ))
        })
        .collect();
    if id == 9 {
        section(ui, "Watch streak", p, |ui| {
            let days: BTreeSet<_> = log.iter().map(|x| x.2).collect();
            let today = Local::now().date_naive();
            let mut date = if days.contains(&today) {
                today
            } else {
                today - chrono::Duration::days(1)
            };
            let mut run = 0;
            while days.contains(&date) {
                run += 1;
                date -= chrono::Duration::days(1);
            }
            ui.strong(format!(
                "{run} {}   ·   Last 28 days",
                if run == 1 { "day" } else { "days" }
            ));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let width = ((ui.available_width() - 84.) / 28.).clamp(4., 24.);
                for i in (0..28).rev() {
                    let d = today - chrono::Duration::days(i);
                    let (r, res) = ui.allocate_exact_size(Vec2::splat(width), Sense::hover());
                    ui.painter().rect_filled(
                        r,
                        3,
                        if days.contains(&d) {
                            accent
                        } else {
                            p.bg_elevated
                        },
                    );
                    res.on_hover_text(format!(
                        "{}   ·   {} progress updates",
                        d,
                        log.iter().filter(|x| x.2 == d).count()
                    ));
                }
            });
            ui.small("Based on episode increases recorded in local history.");
        });
    }
    if id == 8 {
        section(ui, "Recent activity", p, |ui| {
            if log.is_empty() {
                ui.small("No episode updates recorded yet.");
            }
            for (e, n, d) in log.iter().take(8) {
                ui.horizontal_wrapped(|ui| {
                    ui.small(d.format("%b %d").to_string());
                    ui.strong(&e.anime_title);
                    ui.label(format!("Episode {n}"));
                });
            }
            ui.add_space(5.);
            let mut rated: Vec<_> = watched.iter().filter(|a| a.user_score > 0).collect();
            rated.sort_by_key(|a| std::cmp::Reverse(a.last_updated));
            if !rated.is_empty() {
                ui.strong("Recently updated ratings");
            }
            for a in rated.iter().take(5) {
                ui.label(format!(
                    "{:.1}/10   ·   {}",
                    a.user_score as f32 / 10.,
                    a.display_title(s.settings.title_language)
                ));
            }
        });
    }
}

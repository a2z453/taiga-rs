use super::*;
use serde_json::{json, Value};

fn server_link(base: &str, path: &str) -> Option<String> {
    let url = reqwest::Url::parse(base).ok()?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    Some(format!("{}/{}", url.origin().ascii_serialization(), path))
}

pub(crate) fn profile_link(path: &str) -> Option<String> {
    server_link(&std::env::var("TAIGARS_PROFILE_SERVER").ok()?, path)
}

#[test]
fn profile_links_require_a_secure_origin() {
    assert_eq!(server_link("https://profiles.example/", "feed").as_deref(), Some("https://profiles.example/feed"));
    assert!(server_link("http://profiles.example", "manage").is_none());
    assert!(server_link("https://user@profiles.example", "manage").is_none());
    assert!(server_link("file:///private", "feed").is_none());
}

fn art(url: &str) -> &str {
    if url.starts_with("https://s4.anilist.co/file/anilistcdn/") && !url.contains(['?', '#']) {
        url
    } else {
        ""
    }
}

fn snapshot(v: &Profile, s: &PersistedState) -> Result<Value, &'static str> {
    if v.private {
        return Err("Profile is private. Unpublish existing copies on your profile server.");
    }
    let visible = |i: usize| v.public.contains(SECTIONS[i]);
    let card = |id: &u64| {
        let (name, url) = if let Some(a) = s.anime_list.iter().find(|a| a.id == *id) {
            (
                a.display_title(s.settings.title_language),
                a.cover_url.as_str(),
            )
        } else {
            let a = v.imported.get(id)?;
            (a.title.as_str(), a.cover.as_str())
        };
        Some(json!({"name":truncate_str(name,160),"image":art(url)}))
    };
    let mut data = json!({"format":"taigars-profile-1","name":truncate_str(if v.name.trim().is_empty(){"Anime fan"}else{v.name.trim()},60),"accent":v.accent,"start":v.start,"end":v.end});
    if visible(0) {
        data["avatar"] = json!(art(&v.avatar.path));
        data["banner"] = json!(art(&v.banner.path));
    }
    if visible(1) {
        data["bio"] = json!(truncate_str(&v.bio, 2500));
    }
    if visible(3) {
        if let Some(pin) = v.pin.as_ref().and_then(card) {
            data["pin"] = pin;
        }
    }
    if visible(4) {
        data["favorites"] = json!(v
            .favorites
            .iter()
            .filter_map(card)
            .take(24)
            .collect::<Vec<_>>());
    }
    if visible(5) {
        data["characters"] = json!(v
            .characters
            .iter()
            .take(16)
            .map(|a| json!({"name":truncate_str(&a.name,160),"image":art(&a.art.path)}))
            .collect::<Vec<_>>());
    }
    if visible(7) {
        let mut genres = BTreeMap::new();
        let mut watched = 0u64;
        let mut episodes = 0u64;
        for a in s
            .anime_list
            .iter()
            .filter(|a| a.watched_episodes > 0 || a.list_status == ListStatus::Completed)
        {
            watched += 1;
            episodes += u64::from(a.watched_episodes);
            for g in &a.genres {
                *genres.entry(g).or_insert(0u64) += 1;
            }
        }
        let mut genres: Vec<_> = genres.into_iter().collect();
        genres.sort_by_key(|g| std::cmp::Reverse(g.1));
        genres.truncate(6);
        data["taste"] = json!({"titles":watched,"episodes":episodes,"genres":genres});
    }
    if visible(10) {
        data["collections"]=json!(v.lists.iter().filter(|l|l.visible).take(6).map(|l|json!({"name":truncate_str(&l.name,80),"items":l.ids.iter().filter_map(card).take(12).collect::<Vec<_>>()})).collect::<Vec<_>>());
    }
    Ok(data)
}

pub(super) fn controls(ui: &mut egui::Ui, v: &Profile, s: &PersistedState, notice: &mut String) {
    ui.menu_button("Share profile",|ui|{
        ui.set_max_width(340.);
        ui.label("Export your saved display name, colors and selected visitor sections. Review the file before sharing.");
        ui.small("Supports AniList artwork, bio, pinned anime, favorites, characters, Taste DNA and visible collections. Local images, music and other sections stay on this device.");
        ui.small("Changing local privacy does not remove a published snapshot. Unpublish it on your profile server.");
        if ui.add_enabled(!v.private,egui::Button::new("Export for web…")).clicked(){
            ui.close_menu();
            if let Some(path)=rfd::FileDialog::new().set_file_name("TaigaRS-profile.json").add_filter("Profile",&["json"]).save_file(){
                let result=snapshot(v,s).map_err(str::to_owned).and_then(|data|{
                    let bytes=serde_json::to_vec_pretty(&data).map_err(|e|e.to_string())?;
                    fs::write(path,bytes).map_err(|e|e.to_string())
                });
                *notice=match result{
                    Ok(())=>"Profile file saved. Only share it with people or servers you trust.".into(),
                    Err(e)=>format!("Could not export profile. {e}")
                };
            }
        }
        if let Some(url) = profile_link("manage") { ui.hyperlink_to("Manage online", url); }
    });
}

#[test]
fn snapshot_is_allowlisted() {
    let mut state = default_starter_state();
    state.settings.anilist_token = "NEVER_SHARE".into();
    state.anime_list[0].notes = "NEVER_SHARE".into();
    let mut v = Profile::default();
    v.bio = "NEVER_SHARE".into();
    v.avatar.path = r"C:\NEVER_SHARE.png".into();
    v.music = "NEVER_SHARE".into();
    v.favorites.push(state.anime_list[0].id);
    v.lists.push(Collection {
        name: "NEVER_SHARE".into(),
        ..Default::default()
    });
    v.public.insert(SECTIONS[10].into());
    v.public.remove(SECTIONS[1]);
    let data = snapshot(&v, &state).unwrap();
    assert!(!data.to_string().contains("NEVER_SHARE"));
    assert_eq!(data["favorites"].as_array().unwrap().len(), 1);
    assert!(data.get("taste").is_none());
    v.private = true;
    assert!(snapshot(&v, &state).is_err());
}

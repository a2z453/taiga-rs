use super::*;
use serde_json::Value;

const QUERY: &str = r#"query($name:String!,$page:Int!){
 User(name:$name){
  name about(asHtml:false) avatar{large} bannerImage
  favourites{
   anime(page:$page,perPage:25){pageInfo{hasNextPage} nodes{id title{english romaji native} coverImage{large}}}
   characters(page:$page,perPage:25){pageInfo{hasNextPage} nodes{name{full} image{large}}}
  }
 }
}"#;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Favorite {
    pub title: String,
    pub cover: String,
}
#[derive(Default)]
struct Data {
    name: String,
    avatar: Art,
    banner: Art,
    bio: String,
    anime: Vec<(u64, Favorite)>,
    characters: Vec<Character>,
}

fn cdn(v: &Value) -> String {
    v.as_str()
        .filter(|s| {
            s.starts_with("https://")
                && s.split('/')
                    .nth(2)
                    .is_some_and(|host| host.ends_with(".anilist.co"))
        })
        .unwrap_or_default()
        .to_owned()
}
fn art(v: &Value, ratio: f32) -> Art {
    Art {
        path: cdn(v),
        ratio,
    }
}

fn fetch(name: String) -> Result<Data, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let mut out = Data::default();
    for page in 1..=100 {
        let response = client
            .post("https://graphql.anilist.co")
            .json(&serde_json::json!({"query":QUERY,"variables":{"name":name,"page":page}}))
            .send()
            .map_err(|_| "Could not reach AniList. Check your connection.")?;
        match response.status().as_u16() {
            429 => return Err("AniList is rate limiting requests. Try again in a minute.".into()),
            404 => return Err("No public profile found for this username.".into()),
            _ => {}
        }
        let data: Value = response
            .json()
            .map_err(|_| "Could not read AniList's response.")?;
        if let Some(message) = data["errors"][0]["message"].as_str() {
            return Err(message.into());
        }
        let user = &data["data"]["User"];
        if page == 1 {
            out.name = user["name"].as_str().ok_or("Profile unavailable.")?.into();
            out.avatar = art(&user["avatar"]["large"], 1.);
            out.banner = art(&user["bannerImage"], 4.);
            out.bio = user["about"].as_str().unwrap_or("").trim().to_owned();
        }
        let f = &user["favourites"];
        for item in f["anime"]["nodes"].as_array().into_iter().flatten() {
            if let Some(id) = item["id"].as_u64() {
                let title = ["english", "romaji", "native"]
                    .iter()
                    .find_map(|k| item["title"][*k].as_str())
                    .unwrap_or("Untitled")
                    .to_owned();
                out.anime.push((
                    id,
                    Favorite {
                        title,
                        cover: cdn(&item["coverImage"]["large"]),
                    },
                ));
            }
        }
        for item in f["characters"]["nodes"].as_array().into_iter().flatten() {
            if let Some(name) = item["name"]["full"].as_str() {
                out.characters.push(Character {
                    name: name.into(),
                    art: art(&item["image"]["large"], 0.7),
                });
            }
        }
        if ["anime", "characters"]
            .iter()
            .all(|key| f[*key]["pageInfo"]["hasNextPage"] != true)
        {
            return Ok(out);
        }
    }
    Err("AniList did not return a complete favorites list.".into())
}

#[derive(Default)]
pub(super) struct Import {
    open: bool,
    username: String,
    pending: Option<Receiver<Result<Data, String>>>,
    data: Option<Data>,
    error: String,
    selected: [bool; 5],
    replace: bool,
}
impl Import {
    pub(super) fn start(&mut self, s: &PersistedState) {
        *self = Self {
            open: true,
            username: s.settings.anilist_username.clone(),
            ..Default::default()
        };
        if !self.username.trim().is_empty() {
            self.lookup();
        }
    }
    fn lookup(&mut self) {
        self.error.clear();
        self.data = None;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let name = self.username.trim().to_owned();
        thread::spawn(move || {
            let _ = tx.send(fetch(name));
        });
    }
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        s: &PersistedState,
        base: &Profile,
    ) -> Option<Profile> {
        if !self.open {
            return None;
        }
        if let Some(rx) = &self.pending {
            ctx.request_repaint_after(Duration::from_millis(120));
            match rx.try_recv() {
                Ok(Ok(d)) => {
                    self.selected = [
                        !d.avatar.path.is_empty(),
                        !d.banner.path.is_empty(),
                        !d.bio.is_empty(),
                        !d.anime.is_empty(),
                        !d.characters.is_empty(),
                    ];
                    self.data = Some(d);
                    self.pending = None;
                }
                Ok(Err(e)) => {
                    self.error = e;
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = "Import interrupted.".into();
                    self.pending = None;
                }
                _ => {}
            }
        }
        let mut apply = false;
        let mut cancel = false;
        let result=egui::Modal::new(egui::Id::new("import_anilist")).show(ctx,|ui|{
            ui.set_width(430.);
            ui.heading("Import from AniList");
            ui.label("Choose what to copy from a public profile. Empty fields stay unchanged.");
            ui.add_space(8.);
            ui.horizontal(|ui|{
                let edit=ui.add_enabled(self.pending.is_none(),egui::TextEdit::singleline(&mut self.username).desired_width(294.).hint_text("AniList username"));
                if edit.changed(){self.data=None;self.error.clear();}
                if ui.add_enabled(self.pending.is_none()&&!self.username.trim().is_empty(),egui::Button::new("Load profile")).clicked(){self.lookup();}
            });
            if self.pending.is_some(){ui.spinner();}
            if !self.error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&self.error);}
            if let Some(d)=&self.data{
                ui.add_space(10.);
                let (r,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),92.),Sense::hover());
                ui.painter().rect_filled(r,10,Color32::from_rgb(49,58,92));
                d.banner.paint(ui,r,10);
                d.avatar.paint(ui,Rect::from_min_size(r.min+Vec2::splat(10.),Vec2::splat(72.)),12);
                ui.strong(format!("@{}",d.name));
                for (i,(label,has)) in [
                    ("Profile picture".to_owned(),!d.avatar.path.is_empty()),("Banner".to_owned(),!d.banner.path.is_empty()),
                    (format!("Bio   ·   {}",truncate_str(&d.bio.replace('\n'," "),44)),!d.bio.is_empty()),
                    (format!("Favorite anime   ·   {}",d.anime.len()),!d.anime.is_empty()),
                    (format!("Favorite characters   ·   {}",d.characters.len()),!d.characters.is_empty())
                ].into_iter().enumerate(){
                    ui.add_enabled(has,egui::Checkbox::new(&mut self.selected[i],label));
                }
                if self.selected[3]||self.selected[4]{
                    ui.checkbox(&mut self.replace,"Replace selected favorites instead of merging");
                }
                ui.small("Review the draft before saving. Your watch list and AniList account stay unchanged.");
            }
            ui.add_space(8.);
            ui.horizontal(|ui|{
                apply=ui.add_enabled(self.data.is_some()&&self.selected.contains(&true),egui::Button::new("Preview import")).clicked();
                cancel=ui.button("Cancel").clicked();
            });
        });
        if cancel || result.should_close() {
            self.open = false;
            return None;
        }
        if !apply {
            return None;
        }
        let d = self.data.take()?;
        self.open = false;
        let mut v = base.clone();
        if self.selected[0] {
            v.avatar = d.avatar;
        }
        if self.selected[1] {
            v.banner = d.banner;
            v.focus = 0.5;
        }
        if self.selected[2] {
            v.bio = d.bio;
        }
        if self.selected[3] {
            if self.replace {
                v.favorites.clear();
                v.imported.clear();
            }
            for (id, item) in d.anime {
                let key = s
                    .anime_list
                    .iter()
                    .find(|a| a.anilist_id == Some(id))
                    .map_or(id | (1u64 << 63), |a| a.id);
                let offline = id | (1u64 << 63);
                if key != offline && v.favorites.contains(&offline) {
                    v.favorites.retain(|k| *k != offline);
                    v.imported.remove(&offline);
                }
                if !v.favorites.contains(&key) {
                    v.favorites.push(key);
                }
                v.imported.insert(key, item);
            }
        }
        if self.selected[4] {
            if self.replace {
                v.characters.clear();
            }
            for c in d.characters {
                if !v.characters.iter().any(|x| {
                    x.name.eq_ignore_ascii_case(&c.name)
                        || (!c.art.path.is_empty() && x.art.path == c.art.path)
                }) {
                    v.characters.push(c);
                }
            }
        }
        Some(v)
    }
}

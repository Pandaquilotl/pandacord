use std::cell::RefCell;

use sunbird::plugin::{
   discord,
   json::Value,
   log::{
      Level,
      write,
   },
   stores::{
      Cell,
      sql,
   },
   tweaks::{
      Held,
      take,
   },
   ui::{
      Action,
      Choice,
      MenuAction,
      MenuTarget,
      add_menu_action,
      open_url,
      toast,
   },
};
use sunbird_sdk::Tweak;

// Like Vencord's ViewIcons. A profile's avatar opens in Discord's media viewer
// without the copy and save its menu and buttons offer for an attachment.
// The unlock gives them back for as long as the plugin is on. The menus open
// the pictures Discord shows small, or not at all, in the browser.

const CDN: &str = "https://cdn.discordapp.com";

/// A picture of a server: its row, its field in the cache and its CDN folder.
const SERVER: [(&str, &str, &str); 3] = [
   ("Icon", "icon", "icons"),
   ("Banner", "banner", "banners"),
   ("Invite background", "splash", "splashes"),
];
/// The same for a person, whose fields are in Discord's answer.
const PERSON: [(&str, &str, &str); 2] = [
   ("Avatar", "avatar", "avatars"),
   ("Banner", "banner", "banners"),
];

#[derive(Default)]
struct State {
   _viewer: Option<Held>,
   _rows:   Vec<Action>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::default();
}

fn row(target: MenuTarget, pictures: &[(&str, &str, &str)]) -> Option<Action> {
   let choice = |label: &str| {
      Choice {
         label:  label.to_owned(),
         icon:   None,
         danger: false,
      }
   };
   let action = MenuAction {
      row:         choice("View Images"),
      priority:    0,
      conditional: false,
      children:    pictures.iter().map(|(label, ..)| choice(label)).collect(),
   };
   add_menu_action(0, target, &action)
      .inspect_err(|err| write(Level::Warn, &format!("no View Images row: {}", err.name())))
      .ok()
}

fn open(url: &str) {
   if let Err(err) = open_url(url) {
      write(Level::Warn, &format!("opening a picture: {}", err.name()));
      toast("Could not open the picture");
   }
}

fn picture(folder: &str, id: u64, hash: &str) -> String {
   let ending = if hash.starts_with("a_") { "gif" } else { "png" };
   format!("{CDN}/{folder}/{id}/{hash}.{ending}?size=4096")
}

async fn show_person(id: u64, field: &str, folder: &str) {
   let user = match discord::get(format!("/users/{id}")).await {
      Ok(response) if (200..300).contains(&response.status) => Value::parse(&response.body),
      _ => None,
   };
   let Some(user) = user else {
      toast("Could not load this person");
      return;
   };
   match user.get(field).and_then(|hash| hash.text()) {
      Some(hash) => open(&picture(folder, id, &hash)),
      // The one Discord gives everyone without their own.
      None if field == "avatar" => open(&format!("{CDN}/embed/avatars/{}.png", (id >> 22) % 6)),
      None => toast("There is none"),
   }
}

async fn show_server(id: u64, field: &str, folder: &str) {
   let query = format!(
      "SELECT json_extract(CAST(v AS TEXT), '$.properties.{field}') FROM guilds WHERE k = ?"
   );
   // Cache keys hold ids padded to 20 digits.
   match sql(query, vec![format!("{id:020}")]).await {
      Ok(found) => {
         match found.rows.first().and_then(|row| row.first()) {
            Some(Cell::Text(hash)) => open(&picture(folder, id, hash)),
            _ => toast("There is none"),
         }
      },
      Err(err) => {
         write(Level::Warn, &format!("reading a server's pictures: {err}"));
         toast("Could not load this server");
      },
   }
}

struct ViewIcons;

#[sunbird_sdk::plugin(
   platform: "desktop",
   grants: [gateway, discord_read],
   description: "Opens avatars, banners and server icons in full size, and lets you copy and save avatars in the media viewer (Desktop)",
   version: "1.2.0",
   author: "acasamit",
)]
impl Plugin for ViewIcons {
   async fn init() -> Result<(), String> {
      let viewer = take(Tweak::SaveAvatars.name())
         .inspect_err(|err| {
            write(
               Level::Warn,
               &format!(
                  "the avatar viewer is unavailable on this build of Phoenix: {}",
                  err.name()
               ),
            )
         })
         .ok();
      let rows = [
         row(MenuTarget::User, &PERSON),
         row(MenuTarget::Guild, &SERVER),
      ];
      STATE.set(State {
         _viewer: viewer,
         _rows:   rows.into_iter().flatten().collect(),
      });
      Ok(())
   }

   async fn menu_action(_tag: u32, child: Option<u32>, target: MenuTarget, id: u64) {
      let pictures: &[_] = match target {
         MenuTarget::User => &PERSON,
         MenuTarget::Guild => &SERVER,
         MenuTarget::Channel => return,
      };
      let Some(&(_, field, folder)) = child.and_then(|at| pictures.get(at as usize)) else {
         return;
      };
      if target == MenuTarget::User {
         show_person(id, field, folder).await;
      } else {
         show_server(id, field, folder).await;
      }
   }
}

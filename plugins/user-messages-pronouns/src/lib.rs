// Original authors: Tyman (487443883127472129), TheKodeToad
// (706152404072267788), V (343383572805058560), Elvyra (708275751816003615)
//
// UserMessagesPronouns for Pandacord, a port of UserMessagesPronouns
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/userMessagesPronouns
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It follows the original's description, but none of the original's code
// is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::keep;
use sunbird::plugin::{
   discord::{
      Request,
      Route,
      observe,
   },
   entities::Body,
   json::Value,
   ui::{
      Decorator,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::{
   Api,
   Decoration,
};

thread_local! {
   static KNOWN: RefCell<HashMap<u64, String>> = RefCell::default();
   static NAMES: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

/// The pronouns in `profile`, those for the server it was opened in first.
fn pronouns(profile: &Value) -> String {
   ["guild_member_profile", "user_profile"]
      .into_iter()
      .filter_map(|part| base::text(&profile.get(part)?, "pronouns"))
      .find(|pronouns| !pronouns.is_empty())
      .unwrap_or_default()
      .trim()
      .to_lowercase()
}

struct UserMessagesPronouns;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Shows people's pronouns next to their name in chat, once you have opened their profile.",
   version: "0.2.0",
   author: "Tyman, TheKodeToad, V, Elvyra",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for UserMessagesPronouns {
   async fn init() -> Result<(), String> {
      let known = base::saved("pronouns")
         .into_iter()
         .filter_map(|(user, pronouns)| Some((user.parse().ok()?, pronouns.text()?)))
         .collect();
      KNOWN.set(known);
      NAMES.set(Some(decorate(0, Decoration::AuthorName.name(), 0)?));
      // Asking Discord for every profile in a chat would be far too many
      // requests, so this only reads the profiles you open.
      keep(observe(0, &Route {
         method:   Some(sunbird::plugin::discord::Method::Get),
         endpoint: Api::Profile.into(),
      }));
      Ok(())
   }

   fn render(_tag: u32, user: u64) -> Option<Rendered> {
      let pronouns = KNOWN.with_borrow(|known| known.get(&user).cloned())?;
      Some(notes::colored(pronouns, Some(0xFF94_9BA4)))
   }

   async fn discord_response(_tag: u32, _request: Request, status: u16, body: &Body) {
      let Some(profile) = body.json().filter(|_| status == 200) else {
         return;
      };
      let Some(user) = profile.get("user").and_then(|user| base::id(&user, "id")) else {
         return;
      };
      let pronouns = pronouns(&profile);
      let changed = KNOWN.with_borrow_mut(|known| {
         let before = if pronouns.is_empty() {
            known.remove(&user)
         } else {
            known.insert(user, pronouns.clone())
         };
         (before.unwrap_or_default() != pronouns).then(|| {
            base::object(
               known
                  .iter()
                  .map(|(user, text)| (user.to_string(), text.to_json())),
            )
         })
      });
      let Some(fields) = changed else {
         return;
      };
      base::save("pronouns", &fields);
      NAMES.with_borrow(|names| {
         if let Some(names) = names {
            names.invalidate(Some(user));
         }
      });
   }
}

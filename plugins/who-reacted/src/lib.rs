// Original authors: V (343383572805058560), Kanna (317728561106518019),
// newwares (421405303951851520), paige (1375697625864601650), BioTomateDE
// (1383525574508679228)
//
// WhoReacted for Pandacord, a port of WhoReacted
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/whoReacted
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;

use base::{
   encode,
   items,
   message_row,
   name_of,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   entities::Message,
   host::sleep,
   json::Value,
   types::Place,
};

/// The names of those who reacted to message `path` with `reaction`, under it.
async fn section(path: &str, reaction: &Value) -> Option<String> {
   let emoji = reaction.get("emoji")?;
   let name = base::text(&emoji, "name").unwrap_or_default();
   let count = usize::try_from(base::id(reaction, "count")?).ok()?;
   let (key, shown) = match base::id(&emoji, "id") {
      Some(id) => (format!("{name}:{id}"), format!(":{name}:")),
      None => (name.clone(), name),
   };
   let people = discord::read(&format!("{path}/reactions/{}?limit=100", encode(&key))).await;
   let mut names = people.map_or_else(
      |_| Vec::new(),
      |people| {
         people
            .items()
            .iter()
            .filter_map(name_of)
            .collect::<Vec<_>>()
      },
   );
   if names.is_empty() && count > 0 {
      names.push("(could not load)".to_owned());
   } else if names.len() < count {
      names.push(format!("and {} more", count - names.len()));
   }
   Some(format!("{shown} ({count})\n{}", names.join(", ")))
}

struct WhoReacted;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Lists everyone who reacted to a message.",
   version: "0.2.0",
   author: "V, Kanna, newwares, paige, BioTomateDE",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for WhoReacted {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Who Reacted", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !items(&message.json(), "reactions").is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(channel)) = (message.id(), message.channel()) else {
         return;
      };
      let path = format!("/channels/{channel}/messages/{id}");
      let mut parts = Vec::new();
      for reaction in items(&message.json(), "reactions").iter().take(20) {
         if !parts.is_empty() {
            sleep(300).await;
         }
         parts.extend(section(&path, reaction).await);
      }
      sheet::show("Reactions", &parts.join("\n\n"), false);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

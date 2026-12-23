// Original authors: Suffocate (772601756776923187)
//
// ShowMessageEmbeds for Pandacord, a port of ShowMessageEmbeds
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/showMessageEmbeds
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use base::{
   Regex,
   message_row,
};
use sunbird::plugin::{
   discord_write::WriteMethod,
   entities::Message,
   messages::update_local,
   ui::toast,
};

fn links(message: &Message) -> Vec<String> {
   let link = Regex::new(r#"https?:\/\/[^\s<>]*[^\s<>.,:;"')|\]]"#, "g");
   let content = message.content().unwrap_or_default();
   let mut links = Vec::new();
   for found in link.find(&content) {
      let url = found.whole().to_owned();
      if !links.contains(&url) {
         links.push(url);
      }
   }
   links.truncate(5);
   links
}

struct ShowMessageEmbeds;

#[sunbird_sdk::plugin(
   grants: [messages, discord_write],
   description: "Shows the embed of a link that was sent without one, only for you.",
   version: "0.2.0",
   author: "Suffocate",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ShowMessageEmbeds {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Show Embeds", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      message.embeds().is_empty() && !links(message).is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(channel)) = (message.id(), message.channel()) else {
         return;
      };
      let body = base::object([("urls", links(message).to_json())]);
      let Ok(answer) = writes::call(WriteMethod::Post, "/unfurler/embed-urls", Some(&body)).await
      else {
         return toast("Discord could not load the embeds");
      };
      let embeds = answer
         .get("embeds")
         .filter(|embeds| !embeds.items().is_empty());
      let Some(embeds) = embeds else {
         return toast("These links have no embeds");
      };
      update_local(&base::object([
         ("id", format!("\"{id}\"")),
         ("channel_id", format!("\"{channel}\"")),
         ("embeds", embeds.to_text()),
      ]));
   }
}

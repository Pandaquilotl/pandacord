// Original authors: Vei (239414094799699968), sadan (521819891141967883),
// justjxke (852558183087472640), i am me (984392761929256980)
//
// Ghosted for Pandacord, a port of Ghosted
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/ghosted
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::{
   DAY,
   made_at,
   pad,
   truthy,
};
use sunbird::plugin::{
   commands::Outcome,
   host::{
      current_user,
      now,
      sleep,
   },
   json::Value,
   types::Place,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "days", title = "Look back this many days", default = 30.0)]
   days: f64,
}

/// The most DMs looked into, newest first.
const MOST: usize = 30;
const CHATS: &str = "SELECT json_extract(CAST(v AS TEXT), '$.id'), json_extract(CAST(v AS TEXT), \
                     '$.last_message_id') FROM channels WHERE k LIKE '00000000000000000000:%' AND \
                     json_extract(CAST(v AS TEXT), '$.type') = 1";

/// The newest message of DM `channel`, from the cache when it has it.
async fn newest(channel: u64, last: u64) -> Option<Value> {
   let key = format!("{}:{}", pad(channel), pad(last));
   if let Some(message) = stores::read("messages", &key).await {
      return Some(message);
   }
   let path = format!("/channels/{channel}/messages?limit=1");
   let page = discord::read(&path).await;
   sleep(300).await;
   page.ok()?.items().into_iter().next()
}

struct Ghosted;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway, discord_read],
   description: "Lists the DMs in which you have not answered yet, with /ghosted.",
   version: "0.2.0",
   author: "Vei, sadan, justjxke, i am me",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for Ghosted {
   async fn init() -> Result<(), String> {
      slash::add(
         0_u32,
         "ghosted",
         "Lists the DMs in which you have not answered yet",
         Vec::new(),
      )
   }

   async fn command(_tag: u32, _args: String, _place: Place) -> Outcome {
      let Some(me) = current_user() else {
         return Outcome::None;
      };
      #[expect(
         clippy::cast_possible_truncation,
         clippy::cast_sign_loss,
         reason = "casts saturate"
      )]
      let days = Options::load().days as u64;
      let since = now().saturating_sub(days.saturating_mul(DAY));
      let mut chats = stores::rows(CHATS, &[])
         .await
         .iter()
         .filter_map(|row| Some((stores::id(row.first()?)?, stores::id(row.get(1)?)?)))
         .filter(|&(_, last)| made_at(last) > since)
         .collect::<Vec<_>>();
      chats.sort_by_key(|&(_, last)| std::cmp::Reverse(last));
      let mut waiting = Vec::new();
      for (channel, last) in chats.into_iter().take(MOST) {
         let Some(message) = newest(channel, last).await else {
            continue;
         };
         let author = message
            .get("author")
            .filter(|author| !truthy(author, "bot"));
         if let (Some(id), Some(author)) = (
            base::id(&message, "id"),
            author.and_then(|author| base::id(&author, "id")),
         ) && author != me
         {
            waiting.push(format!(
               "<@{author}> <t:{}:R> in <#{channel}>",
               made_at(id) / 1000
            ));
         }
      }
      Outcome::Reply(if waiting.is_empty() {
         "You have answered everyone.".to_owned()
      } else {
         format!("Waiting for your answer:\n{}", waiting.join("\n"))
      })
   }
}

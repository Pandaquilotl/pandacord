// Original authors: newwares (421405303951851520)
//
// FindReply for Pandacord, a port of FindReply
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/findReply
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::{
   choice,
   cut,
   message_row,
   name_of,
   warn,
};
use sunbird::plugin::{
   entities::Message,
   json::Value,
   ui::{
      choose,
      toast,
   },
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "pages",
      title = "How far to look, in hundreds of messages",
      default = 5.0
   )]
   pages: f64,
}

/// The number Discord gives a reference that forwards its message.
const FORWARD: u64 = 1;
const PAGE: usize = 100;

/// The replies to `id` among the messages after it, oldest first.
async fn replies(channel: u64, id: u64) -> Result<Vec<Value>, u16> {
   let mut found = Vec::new();
   let mut after = id;
   #[expect(
      clippy::cast_possible_truncation,
      clippy::cast_sign_loss,
      reason = "clamped to 20"
   )]
   let pages = Options::load().pages.clamp(1.0, 20.0) as u32;
   for _ in 0..pages {
      let path = format!("/channels/{channel}/messages?after={after}&limit={PAGE}");
      // Newest first.
      let messages = discord::read(&path).await?.items();
      let newest = messages.first().and_then(|message| base::id(message, "id"));
      let full = messages.len() == PAGE;
      found.extend(messages.into_iter().rev().filter(|message| {
         message.get("message_reference").is_some_and(|to| {
            base::id(&to, "message_id") == Some(id) && base::id(&to, "type") != Some(FORWARD)
         })
      }));
      let Some(newest) = newest.filter(|_| full) else {
         break;
      };
      after = newest;
   }
   Ok(found)
}

fn preview(message: &Value) -> String {
   let author = message
      .get("author")
      .and_then(|author| name_of(&author))
      .unwrap_or_default();
   let content = base::text(message, "content").unwrap_or_else(|| "(no text)".to_owned());
   format!("{author}: {}", cut(&content, 60))
}

struct FindReply;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway, discord_read],
   description: "Jumps from a message to the replies it got.",
   version: "0.2.0",
   author: "newwares",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for FindReply {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Find Replies", false)
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(channel)) = (message.id(), message.channel()) else {
         return;
      };
      let found = match replies(channel, id).await {
         Ok(found) => found,
         Err(status) => {
            warn(&format!("Discord answered {status}"));
            return toast("Could not look for replies");
         },
      };
      let pick = match found.len() {
         0 => return toast("No replies found"),
         1 => Some(0),
         count => {
            let rows = found
               .iter()
               .take(25)
               .map(|reply| choice(&preview(reply)))
               .collect();
            choose(Some(format!("{count} replies")), None, rows).await
         },
      };
      let reply = pick.and_then(|pick| found.get(pick as usize));
      let Some(reply) = reply.and_then(|reply| base::id(reply, "id")) else {
         return;
      };
      stores::jump(channel, reply).await;
   }
}

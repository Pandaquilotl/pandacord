// Original authors: sunnie (406028027768733696), V (343383572805058560),
// RyanCaoDev (952235800110694471)
//
// MessageLinkEmbeds for Pandacord, a port of MessageLinkEmbeds
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/messageLinkEmbeds
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/recent.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod recent;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::cell::{
   Cell,
   RefCell,
};

use base::{
   Regex,
   cut,
   items,
   name_of,
   pad,
};
use recent::Recent;
use sunbird::plugin::{
   gateway::Payload,
   host::{
      now,
      sleep,
   },
   json::Value,
   ui::Rendered,
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Preview,
   Changed,
}

/// Milliseconds between two requests, so a channel full of links does not send
/// a burst.
const APART: u64 = 500;

thread_local! {
   /// The previews by linked message, `None` for one that can't be read.
   static PREVIEWS: RefCell<Recent<Option<String>>> = RefCell::new(Recent::new(200));
   /// When the next request may go out.
   static NEXT: Cell<u64> = const { Cell::new(0) };
}

fn draw(message: &Value) -> String {
   let name = message.get("author").and_then(|author| name_of(&author));
   let content = base::text(message, "content").unwrap_or_default();
   let content = content.trim();
   let mut text = cut(content, 300).to_owned();
   if text.len() < content.len() {
      text.push_str("...");
   }
   let files = items(message, "attachments").len();
   if files > 0 {
      let gap = if text.is_empty() { "" } else { "\n" };
      text.push_str(&format!("{gap}({})", base::count(files, "file")));
   }
   let text = if text.is_empty() { "(no text)" } else { &text };
   format!(
      "> **{}**\n> {}",
      name.as_deref().unwrap_or("Someone"),
      text.replace('\n', "\n> ")
   )
}

/// The preview of message `id`, or the status Discord refused it with.
async fn load(channel: u64, id: u64) -> Result<Option<String>, u16> {
   if let Some(known) = PREVIEWS.with_borrow(|previews| previews.get(id).cloned()) {
      return Ok(known);
   }
   let key = format!("{}:{}", pad(channel), pad(id));
   if let Some(message) = stores::read("messages", &key).await {
      return Ok(Some(draw(&message)));
   }
   let now = now();
   let turn = NEXT.get().max(now);
   NEXT.set(turn + APART);
   sleep(u32::try_from(turn - now).unwrap_or(u32::MAX)).await;
   match discord::read(&format!("/channels/{channel}/messages?limit=1&around={id}")).await {
      Ok(page) => {
         let found = page.items();
         let found = found
            .first()
            .filter(|message| base::id(message, "id") == Some(id));
         Ok(found.map(draw))
      },
      // A message you may not see or that is gone stays so.
      Err(403 | 404) => Ok(None),
      Err(status) => Err(status),
   }
}

async fn show(id: u64, content: &str) {
   let link = Regex::new(
      r"https:\/\/(?:ptb\.|canary\.)?discord(?:app)?\.com\/channels\/(?:\d+|@me)\/(\d+)\/(\d+)",
      "",
   );
   let target = link.first(content).and_then(|link| {
      Some((
         link.group(1)?.parse::<u64>().ok()?,
         link.group(2)?.parse::<u64>().ok()?,
      ))
   });
   let Some((channel, linked)) = target else {
      return notes::set(Hook::Preview, id, None);
   };
   let text = loop {
      match load(channel, linked).await {
         Ok(text) => break text,
         Err(_) => sleep(60_000).await,
      }
   };
   PREVIEWS.with_borrow_mut(|previews| previews.insert(linked, text.clone()));
   notes::set(Hook::Preview, id, text.map(notes::line));
}

struct MessageLinkEmbeds;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway, discord_read],
   description: "Shows a preview of the linked message under messages that link to one.",
   version: "0.2.0",
   author: "sunnie, V, RyanCaoDev",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for MessageLinkEmbeds {
   async fn init() -> Result<(), String> {
      notes::add(Hook::Preview, Decoration::MessageContentMarkup, 0)?;
      events::on(Hook::Changed, Event::MessageUpdate.name())
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(_tag: Hook, id: u64) {
      let content = stores::message(id)
         .await
         .and_then(|message| base::text(&message, "content"));
      if let Some(content) = content {
         show(id, &content).await;
      }
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      if let (Some(id), Some(content)) = (payload.id(), payload.content()) {
         show(id, &content).await;
      }
   }
}

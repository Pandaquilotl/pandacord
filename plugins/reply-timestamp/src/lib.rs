// Original authors: Kyuuhachi (236588665420251137)
//
// ReplyTimestamp for Pandacord, a port of ReplyTimestamp
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/replyTimestamp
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::made_at;
use sunbird::plugin::{
   json::Value,
   ui::Rendered,
};
use sunbird_sdk::Decoration;
use time::Date;

/// The number Discord gives a message that is a reply.
const REPLY: u64 = 19;

fn describe(message: &Value, id: u64) -> Option<String> {
   if base::id(message, "type") != Some(REPLY) {
      return None;
   }
   let to = base::id(&message.get("message_reference")?, "message_id")?;
   let (at, answered) = (Date::local(made_at(to)), Date::local(made_at(id)));
   Some(if at.iso_day() == answered.iso_day() {
      format!("replying to {}", at.clock())
   } else {
      format!("replying to {} {}", at.iso_day(), at.clock())
   })
}

struct ReplyTimestamp;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Shows when the message someone replies to was sent.",
   version: "0.2.0",
   author: "Kyuuhachi",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ReplyTimestamp {
   async fn init() -> Result<(), String> {
      notes::add(0_u32, Decoration::MessageHeader, 0)
   }

   fn render(tag: u32, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: u32, id: u64) {
      let text = stores::message(id)
         .await
         .and_then(|message| describe(&message, id));
      notes::set(tag, id, text.map(notes::line));
   }
}

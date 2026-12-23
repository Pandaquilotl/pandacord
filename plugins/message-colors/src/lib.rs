// Original authors: Hen (279266228151779329)
//
// MessageColors for Pandacord, a port of MessageColors
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageColors
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::Regex;
use sunbird::plugin::{
   gateway::Payload,
   ui::Rendered,
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Sample,
   Changed,
}

/// A sample of the first color code in `content`.
fn sample(content: &str) -> Option<Rendered> {
   let codes = Regex::new(r"(?<![\w#&/<])#([0-9a-f]{6}|[0-9a-f]{3})(?![\w>])", "i");
   let code = codes.first(content)?.group(1)?;
   // Three plain digits are more often a number than a color.
   if code.len() == 3 && code.bytes().all(|digit| digit.is_ascii_digit()) {
      return None;
   }
   let full = if code.len() == 3 {
      code.chars().flat_map(|digit| [digit, digit]).collect()
   } else {
      code.to_owned()
   };
   let color = 0xFF00_0000 | u32::from_str_radix(&full, 16).ok()?;
   Some(notes::colored(
      format!("■■■ #{}", full.to_uppercase()),
      Some(color),
   ))
}

struct MessageColors;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway],
   description: "Shows a sample of a color code like #FF0042 under the message. It shows the first color in each message.",
   version: "0.2.0",
   author: "Hen",
   platform: "desktop",
)]
impl Plugin for MessageColors {
   async fn init() -> Result<(), String> {
      notes::add(Hook::Sample, Decoration::MessageContent, 0)?;
      events::on(Hook::Changed, Event::MessageUpdate.name())
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: Hook, id: u64) {
      let content = stores::message(id)
         .await
         .and_then(|message| base::text(&message, "content"));
      notes::set(tag, id, content.and_then(|content| sample(&content)));
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      if let (Some(id), Some(content)) = (payload.id(), payload.content()) {
         notes::set(Hook::Sample, id, sample(&content));
      }
   }
}

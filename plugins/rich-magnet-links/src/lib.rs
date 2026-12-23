// Original authors: cassie (280411966126948353), mochie (1043599230247374869),
// secp192k1 (477497542205243392)
//
// RichMagnetLinks for Pandacord, a port of RichMagnetLinks
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/richMagnetLinks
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
   Magnet,
   Changed,
}

/// `text` out of a URL's query, or as it is when its escapes make no text.
fn decode(text: &str) -> String {
   let mut out = Vec::with_capacity(text.len());
   let mut bytes = text.bytes();
   while let Some(byte) = bytes.next() {
      out.push(match byte {
         b'+' => b' ',
         b'%' => {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let value = digit()
               .zip(digit())
               .and_then(|(high, low)| u8::try_from(high * 16 + low).ok());
            let Some(value) = value else {
               return text.to_owned();
            };
            value
         },
         other => other,
      });
   }
   String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

fn size(bytes: u64) -> String {
   #[expect(
      clippy::cast_precision_loss,
      reason = "shown with one digit after the point"
   )]
   let mut size = bytes as f64;
   let mut units = ["B", "KB", "MB", "GB", "TB"].into_iter().peekable();
   while let Some(unit) = units.next() {
      if size < 1024.0 || units.peek().is_none() {
         return if unit == "B" {
            format!("{size} B")
         } else {
            format!("{size:.1} {unit}")
         };
      }
      size /= 1024.0;
   }
   String::new()
}

fn describe(content: &str) -> Option<String> {
   let link = Regex::new(r"magnet:\?([^\s<>`]+)", "")
      .first(content)?
      .group(1)?;
   let parts = link
      .split('&')
      .filter_map(|part| part.split_once('='))
      .collect::<Vec<_>>();
   let value = |key| {
      parts
         .iter()
         .find(|(name, _)| *name == key)
         .map(|(_, value)| *value)
   };
   let mut text = format!(
      "Magnet link: {}",
      value("dn").map_or("no name".to_owned(), decode)
   );
   if let Some(bytes) = value("xl")
      .and_then(|bytes| bytes.parse().ok())
      .filter(|&bytes| bytes > 0)
   {
      text.push_str(&format!(", {}", size(bytes)));
   }
   match parts.iter().filter(|(name, _)| *name == "tr").count() {
      0 => {},
      trackers => text.push_str(&format!(", {trackers} trackers")),
   }
   Some(text)
}

struct RichMagnetLinks;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway],
   description: "Shows the name and size of what a magnet link points to.",
   version: "0.2.0",
   author: "cassie, mochie, secp192k1",
   platform: "desktop",
)]
impl Plugin for RichMagnetLinks {
   async fn init() -> Result<(), String> {
      notes::add(Hook::Magnet, Decoration::MessageContent, 0)?;
      events::on(Hook::Changed, Event::MessageUpdate.name())
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: Hook, id: u64) {
      let content = stores::message(id)
         .await
         .and_then(|message| base::text(&message, "content"));
      notes::set(
         tag,
         id,
         content
            .and_then(|content| describe(&content))
            .map(notes::line),
      );
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      if let (Some(id), Some(content)) = (payload.id(), payload.content()) {
         notes::set(Hook::Magnet, id, describe(&content).map(notes::line));
      }
   }
}

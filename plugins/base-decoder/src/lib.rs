// Original authors: ThePirateStoner (1196220620376121381)
//
// BaseDecoder for Pandacord, a port of BaseDecoder
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/baseDecoder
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;

use base::{
   Regex,
   message_row,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   entities::Message,
   types::Place,
};

/// The text `code` holds, or `None` when it is no Base64 of readable text.
fn decode(code: &str) -> Option<String> {
   let plain = code.trim_end_matches('=');
   if plain.len() % 4 == 1 {
      return None;
   }
   let (mut held, mut bits, mut bytes) = (0_u32, 0, Vec::new());
   for letter in plain.bytes() {
      let value = match letter {
         b'A'..=b'Z' => letter - b'A',
         b'a'..=b'z' => letter - b'a' + 26,
         b'0'..=b'9' => letter - b'0' + 52,
         b'+' | b'-' => 62,
         _ => 63,
      };
      held = (held << 6) | u32::from(value);
      bits += 6;
      if bits >= 8 {
         bits -= 8;
         bytes.push(held.to_be_bytes()[3 - bits / 8] >> (bits % 8));
         held &= (1 << bits) - 1;
      }
   }
   let text = String::from_utf8(bytes).ok()?;
   let binary = |c: char| matches!(c, '\0'..='\x08' | '\x0e'..='\x1f' | '\x7f');
   (!text.contains(binary) && !text.trim().is_empty()).then_some(text)
}

fn decoded(message: &Message) -> Vec<String> {
   let found = Regex::new(
      r"(?<![A-Za-z0-9+/_=-])[A-Za-z0-9+/_-]{8,}={0,2}(?![A-Za-z0-9+/_=-])",
      "g",
   );
   let content = message.content().unwrap_or_default();
   found
      .find(&content)
      .iter()
      .filter_map(|found| decode(found.whole()))
      .collect()
}

struct BaseDecoder;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Adds Decode Base64 to the menu of messages that contain Base64 text.",
   version: "0.2.0",
   author: "ThePirateStoner",
   platform: "desktop",
)]
impl Plugin for BaseDecoder {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Decode Base64", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !decoded(message).is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      sheet::show("Decoded Base64", &decoded(message).join("\n\n"), true);
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

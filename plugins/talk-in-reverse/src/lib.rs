// Original authors: ✨Tolgchu✨ (329671025312923648)
//
// TalkInReverse for Pandacord, a port of TalkInReverse
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/talkInReverse
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Changed in December 2026: rewritten for Pandacord, and converted to Rust
// later that month. It does what the original's description says, but none of
// the original's code is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;

use base::{
   Regex,
   keep,
   map_between,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   messages::hook_send,
   types::Place,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "words",
      title = "Reverse the order of the words instead of the letters",
      default = false
   )]
   words: bool,
}

fn reversed(text: &str, words: bool) -> String {
   if words {
      let spaces = Regex::new(r"\s+", "g");
      let mut parts = Vec::new();
      let mut done = 0;
      for found in spaces.find(text) {
         parts.push(&text[done..found.before().len()]);
         parts.push(found.whole());
         done = found.before().len() + found.whole().len();
      }
      parts.push(&text[done..]);
      return parts.into_iter().rev().collect();
   }
   let body = text.trim();
   let (lead, tail) = text.split_once(body).unwrap_or_default();
   format!("{lead}{}{tail}", body.chars().rev().collect::<String>())
}

struct TalkInReverse;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Sends your messages backwards. Off until you turn it on.",
   version: "0.2.0",
   author: "✨Tolgchu✨",
   platform: "desktop",
)]
impl Plugin for TalkInReverse {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let words = Options::load().words;
      // Code, links, mentions and emojis stay as they are.
      let kept = Regex::new(
         r"```[\s\S]*?```|`[^`\n]*`|https?:\/\/\S+|<[^>\s]+>|:\w+:",
         "g",
      );
      let out = map_between(&kept, &text, |part| reversed(part, words));
      if out == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(out)
      }
   }
}

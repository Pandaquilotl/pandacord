// Original authors: zyqunix (1201415921802170388), BioTomateDE
// (553499669226061844)
//
// Ingtoninator for Pandacord, a port of Ingtoninator
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/ingtoninator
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

use base::{
   Regex,
   keep,
   random,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   messages::hook_send,
   types::Place,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "on", title = "Change my messages", default = false)]
   on:     bool,
   #[setting(
      key = "chance",
      title = "Chance for each message, in percent",
      default = 100.0
   )]
   chance: f64,
}

/// `text` with "ington" on one of its words, unless it has none to put it on.
fn change(text: &str) -> Option<String> {
   if Regex::new(r"`|https?:\/\/", "").test(text) {
      return None;
   }
   let words = Regex::new(r"(?<![\w<@#:&/'’])[a-z]{3,}(?![\w>:'’])", "gi");
   let found = words.find(text);
   let word = found.get(random(found.len()))?;
   let ending = if word
      .whole()
      .bytes()
      .all(|letter| letter.is_ascii_uppercase())
   {
      "INGTON"
   } else {
      "ington"
   };
   Some(format!(
      "{}{}{ending}{}",
      word.before(),
      word.whole(),
      word.after()
   ))
}

struct Ingtoninator;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Adds \"ington\" to a random word in your messages. Off until you turn it on.",
   version: "0.2.0",
   author: "zyqunix, BioTomateDE",
   platform: "desktop",
)]
impl Plugin for Ingtoninator {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let options = Options::load();
      #[expect(clippy::cast_precision_loss, reason = "below 100")]
      let rolled = random(100) as f64;
      if !options.on || rolled >= options.chance {
         return SendVerdict::Keep;
      }
      change(&text).map_or(SendVerdict::Keep, SendVerdict::Replace)
   }
}

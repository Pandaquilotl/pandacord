// Original authors: Samwich (976176454511509554), krystalskullofficial
// (929208515883569182)
//
// WriteUpperCase for Pandacord, a port of WriteUpperCase
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/writeUpperCase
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
      key = "sentences",
      title = "Capitalize every sentence",
      description = "Also capitalizes the first letter after a full stop, ! or ?",
      default = false
   )]
   sentences: bool,
}

/// The capital of `letter`, or `letter` when its capital is more than one
/// letter, like the SS of ß.
fn capital(letter: char) -> char {
   let mut upper = letter.to_uppercase();
   match (upper.next(), upper.next()) {
      (Some(upper), None) => upper,
      _ => letter,
   }
}

/// `text` with capitals after each full stop, ! or ? and a space when
/// `sentences`, and at the start when `first`.
fn capitals(text: &str, first: bool, sentences: bool) -> String {
   let (mut starts, mut ended) = (first, false);
   text
      .chars()
      .map(|letter| {
         if letter.is_whitespace() {
            starts |= ended;
            return letter;
         }
         let start = std::mem::replace(&mut starts, false);
         ended = sentences && matches!(letter, '.' | '!' | '?');
         if start { capital(letter) } else { letter }
      })
      .collect()
}

struct WriteUpperCase;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Starts your messages, and optionally every sentence, with a capital letter.",
   version: "0.2.0",
   author: "Samwich, krystalskullofficial",
   platform: "desktop",
)]
impl Plugin for WriteUpperCase {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let sentences = Options::load().sentences;
      // Code, links, mentions and emojis stay as they are.
      let kept = Regex::new(
         r"```[\s\S]*?```|`[^`\n]*`|https?:\/\/\S+|<[^>\s]+>|:\w+:",
         "g",
      );
      let mut first = kept
         .first(&text)
         .is_none_or(|found| !found.before().is_empty());
      let out = map_between(&kept, &text, |part| {
         capitals(part, std::mem::replace(&mut first, false), sentences)
      });
      if out == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(out)
      }
   }
}

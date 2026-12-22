// Original authors: Samwich (976176454511509554), WKoA (724416180097384498)
//
// PolishWording for Pandacord, a port of PolishWording
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/polishWording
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
      key = "apostrophes",
      title = "Add missing apostrophes",
      description = "dont becomes don't",
      default = true
   )]
   apostrophes: bool,
   #[setting(key = "pronoun", title = "Capitalize I", default = true)]
   pronoun:     bool,
   #[setting(key = "period", title = "End messages with a period", default = false)]
   period:      bool,
}

/// Only words that mean nothing else without the apostrophe, so no "its",
/// "were", "well" or "ill".
const WORDS: [(&str, &str); 30] = [
   ("im", "I'm"),
   ("ive", "I've"),
   ("dont", "don't"),
   ("doesnt", "doesn't"),
   ("didnt", "didn't"),
   ("cant", "can't"),
   ("isnt", "isn't"),
   ("arent", "aren't"),
   ("wasnt", "wasn't"),
   ("werent", "weren't"),
   ("hasnt", "hasn't"),
   ("havent", "haven't"),
   ("hadnt", "hadn't"),
   ("wouldnt", "wouldn't"),
   ("couldnt", "couldn't"),
   ("shouldnt", "shouldn't"),
   ("youre", "you're"),
   ("youve", "you've"),
   ("youll", "you'll"),
   ("theyre", "they're"),
   ("theyve", "they've"),
   ("theyll", "they'll"),
   ("weve", "we've"),
   ("thats", "that's"),
   ("whats", "what's"),
   ("theres", "there's"),
   ("heres", "here's"),
   ("wheres", "where's"),
   ("hes", "he's"),
   ("shes", "she's"),
];

fn apostrophe(word: &str) -> Option<String> {
   let lower = word.to_ascii_lowercase();
   let (_, fixed) = WORDS.iter().find(|(plain, _)| *plain == lower)?;
   let capital = word.starts_with(|c: char| c.is_ascii_uppercase());
   Some(if word.bytes().all(|letter| letter.is_ascii_uppercase()) {
      fixed.to_uppercase()
   } else if capital {
      format!("{}{}", fixed[..1].to_uppercase(), &fixed[1..])
   } else {
      (*fixed).to_owned()
   })
}

struct PolishWording;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Fixes small mistakes in messages you send, such as \"dont\" and a lowercase \"i\".",
   version: "0.2.0",
   author: "Samwich, WKoA",
   platform: "desktop",
)]
impl Plugin for PolishWording {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let options = Options::load();
      // Code, links, mentions and emojis stay as they are.
      let kept = Regex::new(
         r"```[\s\S]*?```|`[^`]*`|https?:\/\/\S+|<[^>\s]+>|:\w+:",
         "g",
      );
      let word = Regex::new(r"(?<![\w'’])[a-z]+(?![\w'’])", "gi");
      let pronoun = Regex::new(r"(?<![\w.'’/-])i(?=['’]|[\s,!?;]|$)", "g");
      let mut out = map_between(&kept, &text, |part| {
         let mut out = part.to_owned();
         if options.apostrophes {
            out = word.replace(&out, |found| apostrophe(found.whole()));
         }
         if options.pronoun {
            out = pronoun.swap(&out, "I");
         }
         out
      });
      if options.period
         && out.ends_with(char::is_alphanumeric)
         && !Regex::new(r"https?:\/\/\S+$", "").test(&out)
      {
         out.push('.');
      }
      if out == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(out)
      }
   }
}

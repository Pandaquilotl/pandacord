// Original authors: camila314 (738592270617542716)
//
// ContentWarning for Pandacord, a port of ContentWarning
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/contentWarning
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
#[path = "../../shared/rewrites.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod rewrites;

use base::warn;
use exports::sunbird::plugin::rewrite_handler::Verdict;
use sunbird::plugin::{
   discord::{
      Request,
      Response,
   },
   entities::{
      Body,
      Message,
   },
   gateway::Payload,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "words",
      title = "Words",
      description = "One word or phrase per line. Capital letters make no difference.",
      default = "",
      multiline
   )]
   words: String,
}

/// Covers `message` like a spoiler when it has one of the words.
fn cover(message: &Message, words: &str) {
   let Some(content) = message.content().filter(|content| !content.is_empty()) else {
      return;
   };
   let inner = content
      .strip_prefix("||")
      .and_then(|rest| rest.strip_suffix("||"))
      .filter(|inner| !inner.is_empty());
   if inner.is_some_and(|inner| !inner.contains("||")) {
      return;
   }
   let lower = content.to_lowercase();
   if base::lines(words).any(|word| lower.contains(&word.to_lowercase())) {
      // Spoilers inside would end the outer one early.
      let covered = format!("||{}||", content.replace("||", ""));
      if let Err(err) = message.set_content(&covered) {
         warn(&format!("could not cover a message: {}", err.name()));
      }
   }
}

struct ContentWarning;

#[sunbird_sdk::plugin(
   settings: Options, grants: [rewrite, discord_write],
   description: "Covers messages that contain words you choose. Click one to read it.",
   version: "0.2.0",
   author: "camila314",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ContentWarning {
   async fn init() -> Result<(), String> {
      rewrites::before(0_u32, Event::MessageCreate)?;
      rewrites::before(0_u32, Event::MessageUpdate)?;
      rewrites::history(0_u32);
      Ok(())
   }

   fn rewrite(_tag: u32, payload: &Payload) -> Verdict {
      if let Some(message) = payload.message() {
         cover(&message, &Options::load().words);
      }
      Verdict::Keep
   }

   async fn discord_rewrite_response(
      _tag: u32,
      _request: Request,
      _status: u16,
      body: &Body,
   ) -> Option<Response> {
      let words = Options::load().words;
      for message in body.messages() {
         cover(&message, &words);
      }
      None
   }
}

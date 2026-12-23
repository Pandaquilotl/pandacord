// Original authors: camila314 (738592270617542716), x3rt (131602100332396544),
// benjas333 (456577284464443394)
//
// KeywordNotify for Pandacord, a port of KeywordNotify
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/keywordNotify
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;

use base::{
   Regex,
   cut,
};
use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   ui::notify,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "keywords",
      title = "Keywords",
      description = "One word or phrase per line. A message that contains one notifies you.",
      default = "",
      multiline
   )]
   keywords:       String,
   #[setting(key = "ignoreBots", title = "Ignore bots", default = true)]
   ignore_bots:    bool,
   #[setting(key = "caseSensitive", title = "Match case", default = false)]
   case_sensitive: bool,
}

fn has(content: &str, keyword: &str, case: bool) -> bool {
   let literal = Regex::new(r"[.*+?^${}()|[\]\\]", "g").swap(keyword, r"\$&");
   let pattern = format!(r"(?<![\p{{L}}\p{{N}}]){literal}(?![\p{{L}}\p{{N}}])");
   Regex::new(&pattern, if case { "u" } else { "iu" }).test(content)
}

struct KeywordNotify;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway],
   description: "Notifies you when a message contains one of your keywords.",
   version: "0.2.0",
   author: "camila314, x3rt, benjas333",
   platform: "desktop",
)]
impl Plugin for KeywordNotify {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::MessageCreate.name())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let options = Options::load();
      let author = payload.message().and_then(|message| message.author());
      let (Some(author), Some(content)) = (author, payload.content()) else {
         return;
      };
      if author.id() == current_user() || (options.ignore_bots && author.bot()) {
         return;
      }
      let found = base::lines(&options.keywords)
         .find(|keyword| has(&content, keyword, options.case_sensitive));
      if let Some(keyword) = found {
         let name = author.username().unwrap_or_default();
         notify(
            &format!("{name} said \"{keyword}\""),
            Some(cut(&content, 200)),
            false,
         );
      }
   }
}

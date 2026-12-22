// Original authors: bb010g (72791153467990016)
//
// NormalizeMessageLinks for Pandacord, a port of NormalizeMessageLinks
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/normalizeMessageLinks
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
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   messages::hook_send,
   types::Place,
};

struct NormalizeMessageLinks;

#[sunbird_sdk::plugin(
   grants: [messages],
   description: "Turns PTB, Canary and discordapp.com message links into normal discord.com links when you send them.",
   version: "0.2.0",
   author: "bb010g",
   platform: "desktop",
)]
impl Plugin for NormalizeMessageLinks {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let link = Regex::new(
         r"https?:\/\/(?:ptb\.|canary\.)?discord(?:app)?\.com\/channels\/",
         "gi",
      );
      let out = link.swap(&text, "https://discord.com/channels/");
      if out == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(out)
      }
   }
}

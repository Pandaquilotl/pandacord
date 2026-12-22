// Original authors: DKA (119386840624005121)
//
// SilenceUsers for Pandacord, a port of SilenceUsers
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/silenceUsers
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

use base::lists;
use exports::sunbird::plugin::rewrite_handler::Verdict;
use sunbird::plugin::gateway::Payload;
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "users",
      title = "User IDs to silence",
      description = "One user ID per line or separated by commas. Turn on Developer Mode in \
                     Discord's settings to copy an ID.",
      default = "",
      multiline
   )]
   users: String,
}

struct SilenceUsers;

#[sunbird_sdk::plugin(
   settings: Options, grants: [rewrite, discord_write],
   description: "Stops mentions from people you choose from pinging you. You still see their messages.",
   version: "0.2.0",
   author: "DKA",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for SilenceUsers {
   async fn init() -> Result<(), String> {
      rewrites::before(0_u32, Event::MessageCreate)?;
      rewrites::before(0_u32, Event::MessageUpdate)
   }

   fn rewrite(_tag: u32, payload: &Payload) -> Verdict {
      if payload
         .author()
         .is_some_and(|author| lists(&Options::load().users, author))
      {
         let json = payload.json();
         json.set("mention_everyone", "false");
         json.set("mention_roles", "[]");
         json.set("mentions", "[]");
      }
      Verdict::Keep
   }
}

// Original authors: Samwich (976176454511509554), krystalskullofficial
// (929208515883569182)
//
// GoogleThat for Pandacord, a port of GoogleThat
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/googleThat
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
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;

use base::encode;
use sunbird::plugin::{
   commands::Outcome,
   types::Place,
};

struct GoogleThat;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Adds /google, which sends a Google search link for whatever you type.",
   version: "0.2.0",
   author: "Samwich, krystalskullofficial",
   platform: "desktop",
)]
impl Plugin for GoogleThat {
   async fn init() -> Result<(), String> {
      slash::add(
         0_u32,
         "google",
         "Sends a Google search link for what you type",
         vec![slash::typed("search", "What to search for", true)],
      )
   }

   async fn command(_tag: u32, args: String, _place: Place) -> Outcome {
      match args.trim() {
         "" => {
            Outcome::Reply("Type what to search for, like /google how do magnets work".to_owned())
         },
         query => Outcome::Send(format!("https://www.google.com/search?q={}", encode(query))),
      }
   }
}

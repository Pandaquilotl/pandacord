// Original authors: ArjixWasTaken (674710789138939916), Amy
// (603229858612510720), Samu (702973430449832038), zyqunix
// (1201415921802170388), Shady Goat (376079696489742338), thororen
// (848339671629299742), Korbo (455856406420258827), verticalsync.
// (1207087393929171095), Samwich (976176454511509554), Fafa
// (428188716641812481), Jacob.Tm (302872992097107991), voidbbg
// (117126234588184582)
//
// MoreCommands for Pandacord, a port of MoreCommands
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moreCommands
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

use sunbird::plugin::{
   commands::Outcome,
   types::Place,
};

const FACES: [(&str, &str, &str); 7] = [
   ("lenny", "( ͡° ͜ʖ ͡°)", "Adds a lenny face"),
   ("dissatisfaction", "＞﹏＜", "Adds a dissatisfied face"),
   ("smug", "ಠ_ಠ", "Adds a smug face"),
   ("happy", "(｡◕‿◕｡)", "Adds a happy face"),
   ("sad", "(╥﹏╥)", "Adds a sad face"),
   ("bear", "ʕ•ᴥ•ʔ", "Adds a bear"),
   ("angry", "(╬ Ò﹏Ó)", "Adds an angry face"),
];

struct MoreCommands;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Adds kaomoji commands such as /lenny, /smug and /happy.",
   version: "0.2.0",
   author: "ArjixWasTaken, Amy, Samu, zyqunix, Shady Goat, thororen, Korbo, verticalsync., Samwich, Fafa, Jacob.Tm, voidbbg",
   platform: "desktop",
)]
impl Plugin for MoreCommands {
   async fn init() -> Result<(), String> {
      for (tag, (name, _, description)) in (0_u32..).zip(FACES) {
         slash::add(tag, name, description, vec![slash::typed(
            "message",
            "Text to put before the face",
            false,
         )])?;
      }
      Ok(())
   }

   async fn command(tag: u32, args: String, _place: Place) -> Outcome {
      let Some((_, face, _)) = FACES.get(tag as usize) else {
         return Outcome::None;
      };
      Outcome::Send(match args.trim() {
         "" => (*face).to_owned(),
         text => format!("{text} {face}"),
      })
   }
}

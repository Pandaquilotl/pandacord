// Original authors: Samwich (976176454511509554), luca.beyer
// (405090676771127317)
//
// FriendshipRanks for Pandacord, a port of FriendshipRanks
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/friendshipRanks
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::DAY;
use sunbird::plugin::{
   host::{
      defer,
      now,
      sleep,
   },
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::Decoration;

/// Days, rank and color, longest first.
const RANKS: [(u64, &str, u32); 7] = [
   (1826, "Bestie", 0xFFEB_459E),
   (730, "Royal", 0xFFA9_70FF),
   (365, "Star", 0xFFF0_B232),
   (182, "Fighter", 0xFFF2_3F43),
   (90, "Burning", 0xFFFF_7A33),
   (30, "Blooming", 0xFF5E_B3FF),
   (0, "Sprout", 0xFF3B_A55D),
];
/// The number Discord gives a friend among relationships.
const FRIEND: u64 = 1;

thread_local! {
   /// When each friend was added.
   static SINCE: RefCell<HashMap<u64, u64>> = RefCell::default();
   static DECORATOR: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

struct FriendshipRanks;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Shows a rank next to your friends in the member list, based on how long you have been friends.",
   version: "0.2.0",
   author: "Samwich, luca.beyer",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for FriendshipRanks {
   async fn init() -> Result<(), String> {
      DECORATOR.set(Some(decorate(0, Decoration::MemberName.name(), 0)?));
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      // Requests fail until Discord has made one of its own.
      let all = loop {
         match discord::read("/users/@me/relationships").await {
            Ok(all) => break all.items(),
            Err(_) => sleep(60_000).await,
         }
      };
      let since = all
         .iter()
         .filter(|other| base::id(other, "type") == Some(FRIEND))
         .filter_map(|friend| {
            Some((
               base::id(friend, "id")?,
               time::parse(&base::text(friend, "since")?)?,
            ))
         })
         .collect();
      SINCE.set(since);
      DECORATOR.with_borrow(|decorator| {
         if let Some(decorator) = decorator {
            decorator.invalidate(None);
         }
      });
   }

   async fn account_switched(_user: u64) {
      SINCE.take();
      defer(0, 0);
   }

   fn render(_tag: u32, user: u64) -> Option<Rendered> {
      let added = SINCE.with_borrow(|since| since.get(&user).copied())?;
      let days = now().saturating_sub(added) / DAY;
      let (_, rank, color) = RANKS.into_iter().find(|(least, ..)| days >= *least)?;
      Some(Rendered {
         pieces: vec![Piece {
            text:  rank.to_owned(),
            color: Some(color),
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }
}

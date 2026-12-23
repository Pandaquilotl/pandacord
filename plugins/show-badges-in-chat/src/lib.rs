// Original authors: Inbestigator (761777382041714690), krystalskullofficial
// (929208515883569182)
//
// ShowBadgesInChat for Pandacord, a port of ShowBadgesInChat
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/showBadgesInChat
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It follows the original's description, but none of the original's code
// is used.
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
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::pad;
use sunbird::plugin::{
   gateway::Payload,
   ui::{
      Glyph,
      GlyphArt,
      Piece,
      Rendered,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
};

/// The bit in a user's public flags and the badge's image.
const BADGES: [(u32, &str); 12] = [
   // Staff
   (0, "5e74e9b61934fc1f67c65515d1f7e60d"),
   // Partner
   (1, "3f9748e53446a137a052f3454e2de41e"),
   // Moderator Alumni
   (18, "fee1624003e2fee35cb398e125dc479b"),
   // HypeSquad Events
   (2, "bf01d1073931f921909045f3a39fd264"),
   // HypeSquad Bravery
   (6, "8a88d63823d8a71cd5e390baa45efa02"),
   // HypeSquad Brilliance
   (7, "011940fd013da3f7fb926e4a1cd2e618"),
   // HypeSquad Balance
   (8, "3aa41de486fa12454c3761e8e223442e"),
   // Bug Hunter
   (3, "2717692c7dca7289b35297368a940dd0"),
   // Bug Hunter Gold
   (14, "848f79194d4be5ff5f81505cbd0ce1e6"),
   // Active Developer
   (22, "6bdc42827a38498929a4920da12695d9"),
   // Early Verified Bot Developer
   (17, "6df5892e0f35b051f8b61eace34f4967"),
   // Early Supporter
   (9, "7060786766c9c840eb3019e725d2b358"),
];
/// Drawn where the badge's image cannot be.
const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="m12 2 3 7h7l-5.500 4.500L18.500 21 12 16.500 5.500 21l2-7.500L2 9h7z"/></svg>"#;

thread_local! {
   static FLAGS: RefCell<HashMap<u64, u64>> = RefCell::default();
}

fn set(user: u64, flags: u64) {
   if FLAGS.with_borrow_mut(|known| known.insert(user, flags)) == Some(flags) {
      return;
   }
   let icons = BADGES
      .iter()
      .filter(|(bit, _)| flags & (1 << bit) != 0)
      .map(|(_, image)| {
         Glyph {
            art:   GlyphArt::Svg(STAR.to_owned()),
            color: Some(0xFF58_65F2),
            uri:   Some(format!(
               "https://cdn.discordapp.com/badge-icons/{image}.png"
            )),
         }
      })
      .collect::<Vec<_>>();
   let shown = (!icons.is_empty()).then(|| {
      Rendered {
         pieces: vec![Piece {
            text: String::new(),
            color: None,
            icons,
         }],
         tint:   None,
      }
   });
   notes::set(0_u32, user, shown);
}

struct ShowBadgesInChat;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Shows people's Discord badges next to their name in chat.",
   version: "0.2.0",
   author: "Inbestigator, krystalskullofficial",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ShowBadgesInChat {
   async fn init() -> Result<(), String> {
      notes::add(0_u32, Decoration::AuthorName, 0)?;
      events::on(0_u32, Event::MessageCreate.name())
   }

   fn render(tag: u32, user: u64) -> Option<Rendered> {
      notes::render(tag, user)
   }

   async fn deferred(_tag: u32, user: u64) {
      let held = stores::read("users", &pad(user)).await;
      let flags = held.and_then(|user| base::id(&user, "public_flags"));
      FLAGS.with_borrow_mut(|known| known.remove(&user));
      set(user, flags.unwrap_or(0));
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      if base::text(&json, "webhook_id").is_some() {
         return;
      }
      let Some(author) = json.get("author") else {
         return;
      };
      if let (Some(user), Some(flags)) =
         (base::id(&author, "id"), base::id(&author, "public_flags"))
      {
         set(user, flags);
      }
   }
}

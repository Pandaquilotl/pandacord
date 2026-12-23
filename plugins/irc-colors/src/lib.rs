// Original authors: Grzesiek11 (368475654662127616), jamesbt365
// (158567567487795200)
//
// IrcColors for Pandacord, a port of IrcColors
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/ircColors
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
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
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use sunbird::plugin::ui::Rendered;
use sunbird_sdk::Decoration;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "lightness",
      title = "Lightness, in percent",
      description = "Lower it if the colors are too bright, as in a light theme",
      default = 70.0
   )]
   lightness: f64,
}

/// The same color for the same person every time.
fn color_of(user: u64) -> u32 {
   let hash = user.to_string().bytes().fold(0_u32, |hash, digit| {
      (hash * 31 + u32::from(digit)) % 360_007
   });
   let hue = f64::from(hash % 360);
   let light = Options::load().lightness.clamp(0.0, 100.0) / 100.0;
   let strength = 0.75 * light.min(1.0 - light);
   let part = |offset: f64| {
      let at = (offset + hue / 30.0) % 12.0;
      let part = 255.0 * strength.mul_add(-(at - 3.0).min(9.0 - at).clamp(-1.0, 1.0), light);
      #[expect(
         clippy::cast_possible_truncation,
         clippy::cast_sign_loss,
         reason = "a color part from 0 to 255"
      )]
      let part = part.round() as u8;
      part
   };
   u32::from_be_bytes([0xFF, part(0.0), part(8.0), part(4.0)])
}

struct IrcColors;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway],
   description: "Gives every person their own color in chat, for their name and messages.",
   version: "0.2.0",
   author: "Grzesiek11, jamesbt365",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for IrcColors {
   async fn init() -> Result<(), String> {
      notes::add(0_u32, Decoration::MessageContent, 0)
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      notes::refresh(0_u32, None);
   }

   fn render(tag: u32, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: u32, id: u64) {
      let author = stores::message(id)
         .await
         .and_then(|message| message.get("author"));
      let author = author.and_then(|author| base::id(&author, "id"));
      notes::set(
         tag,
         id,
         author.map(|author| {
            Rendered {
               pieces: Vec::new(),
               tint:   Some(color_of(author)),
            }
         }),
      );
   }
}

// Original authors: Cortex (913205935319691335), Samwich (976176454511509554),
// synthxcx (1116836557396119613), thororen (848339671629299742)
//
// GuildPickerDumper for Pandacord, a port of GuildPickerDumper
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/guildPickerDumper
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::{
   items,
   menu_submenu,
   pad,
   truthy,
};
use sunbird::plugin::{
   json::Value,
   ui::{
      MenuTarget,
      copy,
      toast,
   },
};

/// The number Discord gives a sticker that is a GIF. Animated PNGs end in png
/// like still ones.
const GIF: u64 = 4;

fn link(item: &Value, emoji: bool) -> Option<String> {
   let (id, name) = (base::id(item, "id")?, base::text(item, "name")?);
   Some(if emoji {
      let kind = if truthy(item, "animated") {
         "gif"
      } else {
         "png"
      };
      format!("{name}: https://cdn.discordapp.com/emojis/{id}.{kind}")
   } else {
      let kind = if base::id(item, "format_type") == Some(GIF) {
         "gif"
      } else {
         "png"
      };
      format!("{name}: https://media.discordapp.net/stickers/{id}.{kind}")
   })
}

struct GuildPickerDumper;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Copies links to all of a server's emojis or stickers.",
   version: "0.2.0",
   author: "Cortex, Samwich, synthxcx, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for GuildPickerDumper {
   async fn init() -> Result<(), String> {
      menu_submenu(0_u32, MenuTarget::Guild, "Copy Links To", &[
         "Emojis", "Stickers",
      ])
   }

   async fn menu_action(_tag: u32, child: Option<u32>, _target: MenuTarget, server: u64) {
      let emojis = child == Some(0);
      let found = if emojis {
         let server = stores::read("guilds", &pad(server)).await;
         server.map(|server| items(&server, "emojis"))
      } else {
         let list = stores::read("guild_stickers", &pad(server)).await;
         list.map(|list| list.items())
      };
      let links = found
         .unwrap_or_default()
         .iter()
         .filter_map(|item| link(item, emojis))
         .collect::<Vec<_>>();
      let what = if emojis { "emojis" } else { "stickers" };
      if links.is_empty() {
         toast(&format!("This server has no {what}"));
      } else {
         copy(&links.join("\n"));
         toast(&format!("Copied links to {} {what}", links.len()));
      }
   }
}

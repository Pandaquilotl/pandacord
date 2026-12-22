// Original authors: Crxa (711604934201704469), Cortex (913205935319691335),
// gir0fa (1282734265955520545)
//
// CopyProfileColors for Pandacord, a port of CopyProfileColors
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/copyProfileColors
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;

use base::{
   items,
   menu_row,
};
use sunbird::plugin::ui::{
   MenuTarget,
   copy,
   toast,
};

async fn colors(user: u64) -> Option<Vec<String>> {
   let path = format!("/users/{user}/profile?with_mutual_guilds=false");
   let answer = discord::read(&path).await.ok()?;
   let Some(profile) = answer.get("user_profile") else {
      return Some(Vec::new());
   };
   let mut colors = items(&profile, "theme_colors");
   if colors.is_empty() {
      colors.extend(profile.get("accent_color"));
   }
   Some(
      colors
         .iter()
         .filter_map(|color| Some(format!("#{:06x}", color.unsigned()?)))
         .collect(),
   )
}

struct CopyProfileColors;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Copies the colors of someone's profile from their menu.",
   version: "0.2.0",
   author: "Crxa, Cortex, gir0fa",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for CopyProfileColors {
   async fn init() -> Result<(), String> {
      menu_row(0_u32, MenuTarget::User, "Copy Profile Colors", false)
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, user: u64) {
      match colors(user).await {
         None => toast("Could not load this profile"),
         Some(colors) if colors.is_empty() => toast("Their profile has no colors"),
         Some(colors) => {
            let text = colors.join(", ");
            copy(&text);
            toast(&format!("Copied {text}"));
         },
      }
   }
}

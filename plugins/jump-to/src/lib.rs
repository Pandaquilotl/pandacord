// Original authors: Samwich (976176454511509554), thororen (848339671629299742)
//
// JumpTo for Pandacord, a port of JumpTo
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/jumpTo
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use base::menu_submenu;
use sunbird::plugin::ui::{
   MenuTarget,
   toast,
};

struct JumpTo;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_read],
   description: "Jumps to the very first or the newest message of a channel.",
   version: "0.2.0",
   author: "Samwich, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for JumpTo {
   async fn init() -> Result<(), String> {
      menu_submenu(0_u32, MenuTarget::Channel, "Jump To", &[
         "First message",
         "Newest message",
      ])
   }

   async fn menu_action(_tag: u32, child: Option<u32>, _target: MenuTarget, channel: u64) {
      let first = if child == Some(0) { "after=0&" } else { "" };
      let path = format!("/channels/{channel}/messages?{first}limit=1");
      let Ok(page) = discord::read(&path).await else {
         return toast("Could not read this channel");
      };
      match page
         .items()
         .first()
         .and_then(|message| base::id(message, "id"))
      {
         Some(message) => stores::jump(channel, message).await,
         None => toast("This channel has no messages"),
      }
   }
}

// Original authors: thororen (848339671629299742)
//
// AutoDNDWhilePlaying for Pandacord, a port of AutoDNDWhilePlaying
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/autoDndWhilePlaying.discordDesktop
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

use base::{
   items,
   keep,
};
use exports::sunbird::plugin::gateway_send_handler::Verdict as FrameVerdict;
use sunbird::plugin::json::Value;
use sunbird_sdk::SendOp;

#[derive(Clone, Copy, sunbird_sdk::Choice)]
enum Status {
   #[choice(value = "dnd", label = "Do Not Disturb")]
   Dnd,
   #[choice(value = "idle", label = "Idle")]
   Idle,
   #[choice(value = "invisible", label = "Invisible")]
   Invisible,
   #[choice(value = "online", label = "Online")]
   Online,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "status",
      title = "Status while playing",
      description = "This changes what others see. Your own notifications stay as they are.",
      default = Status::Dnd
   )]
   status: Status,
}

/// The number Discord gives an activity that is a game.
const PLAYING: u64 = 0;

struct AutoDndWhilePlaying;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway_send],
   description: "Shows you as Do Not Disturb to others while you play a game.",
   version: "0.2.0",
   author: "thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for AutoDndWhilePlaying {
   async fn init() -> Result<(), String> {
      keep(sunbird::plugin::gateway_send::intercept(
         0,
         SendOp::PresenceUpdate.op(),
      )?);
      Ok(())
   }

   fn gateway_send(_tag: u32, _op: u32, presence: String) -> FrameVerdict {
      let Some(presence) = Value::parse(&presence) else {
         return FrameVerdict::Keep;
      };
      let playing = items(&presence, "activities")
         .iter()
         .any(|activity| base::id(activity, "type") == Some(PLAYING));
      if !playing || base::text(&presence, "status").as_deref() == Some("invisible") {
         return FrameVerdict::Keep;
      }
      presence.set("status", &Options::load().status.as_str().to_json());
      FrameVerdict::Replace(presence.to_text())
   }
}

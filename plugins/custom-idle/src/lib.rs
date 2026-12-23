// Original authors: newwares (421405303951851520)
//
// CustomIdle for Pandacord, a port of CustomIdle
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/customIdle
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
   keep,
   truthy,
};
use exports::sunbird::plugin::gateway_send_handler::Verdict as FrameVerdict;
use sunbird::plugin::json::Value;
use sunbird_sdk::SendOp;

struct CustomIdle;

#[sunbird_sdk::plugin(
   grants: [gateway_send],
   description: "Keeps you shown as online when Discord would mark you as idle for being away.",
   version: "0.2.0",
   author: "newwares",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for CustomIdle {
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
      // Discord says when you went away only if it noticed by itself, so an
      // idle status you picked stays.
      let away = truthy(&presence, "afk") || base::id(&presence, "since").is_some_and(|at| at > 0);
      if !away || base::text(&presence, "status").as_deref() != Some("idle") {
         return FrameVerdict::Keep;
      }
      presence.set("status", r#""online""#);
      presence.set("since", "null");
      presence.set("afk", "false");
      FrameVerdict::Replace(presence.to_text())
   }
}

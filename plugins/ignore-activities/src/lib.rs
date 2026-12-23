// Original authors: Nuckyz (235834946571337729), Cookie (721853658941227088)
//
// IgnoreActivities for Pandacord, a port of IgnoreActivities
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/ignoreActivities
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

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "names",
      title = "Hide these",
      description = "One name per line, as it shows on your profile. Upper and lower case do not \
                     matter.",
      default = "",
      multiline
   )]
   names: String,
   #[setting(
      key = "only",
      title = "Show only these instead",
      description = "Turns the list around, so everything not on it is hidden",
      default = false
   )]
   only:  bool,
   #[setting(key = "all", title = "Hide every activity", default = false)]
   all:   bool,
}

/// The number Discord gives a custom status, which always stays.
const CUSTOM: u64 = 4;

struct IgnoreActivities;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway_send],
   description: "Hides games and other activities you choose from your status.",
   version: "0.2.0",
   author: "Nuckyz, Cookie",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for IgnoreActivities {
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
      let options = Options::load();
      let names = base::lines(&options.names)
         .map(str::to_lowercase)
         .collect::<Vec<_>>();
      let activities = items(&presence, "activities");
      let count = activities.len();
      let shown = activities
         .into_iter()
         .filter(|activity| {
            if base::id(activity, "type") == Some(CUSTOM) {
               return true;
            }
            let name = base::text(activity, "name").unwrap_or_default();
            !options.all && names.contains(&name.trim().to_lowercase()) == options.only
         })
         .map(|activity| activity.to_text())
         .collect::<Vec<_>>();
      if shown.len() == count {
         return FrameVerdict::Keep;
      }
      presence.set("activities", &format!("[{}]", shown.join(",")));
      FrameVerdict::Replace(presence.to_text())
   }
}

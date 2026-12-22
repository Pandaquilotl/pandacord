// Original authors: HypedDomi (354191516979429376)
//
// FriendCodes for Pandacord, a port of FriendCodes
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/friendCodes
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use sunbird::plugin::{
   commands::Outcome,
   discord_write::WriteMethod,
   json::Value,
   types::Place,
};

const INVITES: &str = "/users/@me/invites";

fn link(invite: &Value) -> String {
   format!(
      "https://discord.gg/{}",
      base::text(invite, "code").unwrap_or_default()
   )
}

async fn run(action: &str) -> Result<String, u16> {
   Ok(match action {
      "create" => {
         let made = writes::call(WriteMethod::Post, INVITES, Some("{}")).await?;
         format!("Your friend invite: {}", link(&made))
      },
      "list" => {
         let lines = discord::read(INVITES)
            .await?
            .items()
            .iter()
            .map(|invite| {
               let uses = base::id(invite, "uses").unwrap_or(0);
               format!("{} (used {uses} times)", link(invite))
            })
            .collect::<Vec<_>>();
         if lines.is_empty() {
            "You have no friend invites".to_owned()
         } else {
            lines.join("\n")
         }
      },
      "revoke-all" => {
         // Discord answers 404 to deleting a single friend invite; only
         // clearing them all works.
         writes::call(WriteMethod::Delete, INVITES, None).await?;
         "Revoked all your friend invites".to_owned()
      },
      _ => "Use /friendcode create, /friendcode list or /friendcode revoke-all".to_owned(),
   })
}

struct FriendCodes;

#[sunbird_sdk::plugin(
   grants: [discord_write],
   description: "Adds /friendcode to create, list and revoke all of your friend invite links, so people can add you without your username.",
   version: "0.2.0",
   author: "HypedDomi",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for FriendCodes {
   async fn init() -> Result<(), String> {
      let actions = ["create", "list", "revoke-all"];
      slash::add(
         0_u32,
         "friendcode",
         "Create, list or revoke all of your friend invite links",
         vec![slash::picked("action", "What to do", true, &actions)],
      )
   }

   async fn command(_tag: u32, args: String, _place: Place) -> Outcome {
      Outcome::Reply(
         run(args.trim())
            .await
            .unwrap_or_else(|status| format!("Friend invites failed: Discord answered {status}")),
      )
   }
}

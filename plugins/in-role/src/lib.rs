// Original authors: nin0dev (1395533040914141235)
//
// InRole for Pandacord, a port of InRole
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/inRole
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   commands::{
      CommandOption,
      Invocation,
      OptionKind,
      OptionValue,
      Outcome,
   },
   types::Place,
};

/// The most members Discord lists here.
const MOST: usize = 100;

async fn list(server: Option<u64>, role: Option<u64>) -> Result<String, &'static str> {
   let (Some(server), Some(role)) = (server, role) else {
      return Err("This works only in a server.");
   };
   if role == server {
      return Err("Everyone has that role.");
   }
   let ids = discord::read(&format!("/guilds/{server}/roles/{role}/member-ids"))
      .await
      .map_err(|_| "Discord did not say who has this role.")?
      .items()
      .iter()
      .filter_map(|id| id.unsigned())
      .collect::<Vec<_>>();
   if ids.is_empty() {
      return Err("Nobody has this role.");
   }
   let names = stores::usernames(&ids[..ids.len().min(MOST)]).await;
   let known = ids
      .iter()
      .filter_map(|id| Some(format!("@{}", names.get(id)?)))
      .collect::<Vec<_>>();
   let more = if ids.len() >= MOST { " or more" } else { "" };
   let mut parts = vec![format!("{}{more} with this role", ids.len())];
   if !known.is_empty() {
      parts.push(known.join("\n"));
   }
   if known.len() < ids.len() {
      parts.push(format!(
         "{} of them are people Discord has not loaded yet.",
         ids.len() - known.len()
      ));
   }
   Ok(parts.join("\n\n"))
}

struct InRole;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_read],
   description: "Lists who has a role with the /inrole command.",
   version: "0.2.0",
   author: "nin0dev",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for InRole {
   async fn init() -> Result<(), String> {
      slash::add(0_u32, "inrole", "Lists who has a role", vec![
         CommandOption {
            kind: OptionKind::Role,
            ..slash::typed("role", "The role to look up", true)
         },
      ])
   }

   async fn invoked(_tag: u32, invocation: Invocation, place: Place) -> Outcome {
      let role = invocation.arguments.iter().find_map(|argument| {
         match argument.value {
            OptionValue::Role(role) => Some(role),
            _ => None,
         }
      });
      let server = match (place.guild, place.channel) {
         (Some(server), _) => Some(server),
         (None, Some(channel)) => stores::server_of(channel).await,
         (None, None) => None,
      };
      match list(server, role).await {
         Ok(text) => {
            sheet::show("Members with the role", &text, false);
            Outcome::None
         },
         Err(why) => Outcome::Reply(why.to_owned()),
      }
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

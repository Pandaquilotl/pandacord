// Original authors: V (343383572805058560), Nuckyz (235834946571337729)
//
// ServerInfo for Pandacord, a port of ServerInfo
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/serverInfo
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   items,
   made_at,
   menu_row,
   pad,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   types::Place,
   ui::{
      MenuTarget,
      toast,
   },
};
use time::Date;

fn day(at: u64) -> String {
   Date::local(at).day()
}

async fn owner(id: u64) -> String {
   stores::usernames(&[id])
      .await
      .get(&id)
      .map_or_else(|| id.to_string(), |name| format!("@{name} ({id})"))
}

async fn channels(server: u64) -> u64 {
   let query = "SELECT count(*) FROM channels WHERE k LIKE ?";
   let found = stores::rows(query, &[&format!("{}:%", pad(server))]).await;
   found
      .first()
      .and_then(|row| stores::id(row.first()?))
      .unwrap_or(0)
}

async fn describe(server: u64) -> Option<(String, String)> {
   let held = stores::read("guilds", &pad(server)).await?;
   let guild = held.get("properties")?;
   let live = discord::read(&format!("/guilds/{server}?with_counts=true"))
      .await
      .ok();
   let counted = |key| live.as_ref().and_then(|live| base::id(live, key));
   let members = counted("approximate_member_count").or_else(|| base::id(&held, "member_count"));
   let online = counted("approximate_presence_count")
      .map_or_else(String::new, |online| format!(", {online} online"));
   let joined = base::id(&held, "joined_at_ms").filter(|&at| at != 0);
   let owner = match base::id(&guild, "owner_id") {
      Some(id) => owner(id).await,
      None => "unknown".to_owned(),
   };
   let number = |key| base::id(&guild, key).unwrap_or(0);
   let lines = [
      base::text(&guild, "description").filter(|text| !text.is_empty()),
      Some(format!("Made: {}", day(made_at(server)))),
      joined.map(|at| format!("You joined: {}", day(at))),
      Some(format!("Owner: {owner}")),
      Some(format!("Members: {}{online}", members.unwrap_or(0))),
      Some(format!("Channels you can see: {}", channels(server).await)),
      Some(format!("Roles: {}", items(&held, "roles").len())),
      Some(format!("Emojis: {}", items(&held, "emojis").len())),
      Some(format!(
         "Boosts: {} (level {})",
         number("premium_subscription_count"),
         number("premium_tier")
      )),
      base::text(&guild, "vanity_url_code")
         .filter(|code| !code.is_empty())
         .map(|code| format!("Invite: discord.gg/{code}")),
      Some(format!("Id: {server}")),
   ];
   let lines = lines.into_iter().flatten().collect::<Vec<_>>();
   Some((base::text(&guild, "name")?, lines.join("\n")))
}

struct ServerInfo;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_read],
   description: "Shows a server's age, owner, members, boosts and more from its menu.",
   version: "0.2.0",
   author: "V, Nuckyz",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ServerInfo {
   async fn init() -> Result<(), String> {
      menu_row(0_u32, MenuTarget::Guild, "Server Info", false)
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, server: u64) {
      match describe(server).await {
         Some((name, text)) => sheet::show(&name, &text, false),
         None => toast("Discord has not loaded this server yet"),
      }
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

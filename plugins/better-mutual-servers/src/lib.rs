// Original authors: Z1xus (377450600797044746)
//
// BetterMutualServers for Pandacord, a port of BetterMutualServers
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterMutualServers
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
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   items,
   pad,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   Entry,
   act,
   say,
};
use sunbird::plugin::{
   json::Value,
   types::Place,
   ui::{
      open_url,
      toast,
   },
};

/// Roles listed before the rest are only counted.
const NAMED: usize = 8;

fn entry(
   shared: &Value,
   user: u64,
   server: Option<&Value>,
   member: Option<&Value>,
) -> Option<Block> {
   let id = base::id(shared, "id")?;
   let properties = server.and_then(|server| server.get("properties"));
   let of = |key| {
      properties
         .as_ref()
         .and_then(|properties| base::text(properties, key))
   };
   let owner = of("owner_id").and_then(|owner| owner.parse().ok()) == Some(user);
   let held = member
      .map(|member| items(member, "roles"))
      .unwrap_or_default()
      .iter()
      .filter_map(|role| role.unsigned())
      .collect::<Vec<_>>();
   let mut roles = server
      .map(|server| items(server, "roles"))
      .unwrap_or_default()
      .into_iter()
      .filter(|role| base::id(role, "id").is_some_and(|id| held.contains(&id)))
      .filter_map(|role| {
         let position = role.get("position")?.integer()?;
         Some((position, base::text(&role, "name")?))
      })
      .collect::<Vec<_>>();
   roles.sort_by_key(|(position, _)| std::cmp::Reverse(*position));
   let names = roles
      .iter()
      .take(NAMED)
      .map(|(_, name)| name.as_str())
      .collect::<Vec<_>>();
   let mut text = names.join(", ");
   if roles.len() > NAMED {
      text.push_str(&format!(" and {} more roles", roles.len() - NAMED));
   }
   let joined = member
      .and_then(|member| time::parse(&base::text(member, "joined_at")?))
      .map(|at| format!("joined {}", time::Date::local(at).day()));
   Some(Block::Entry(Entry {
      avatar: of("icon")
         .map(|icon| format!("https://cdn.discordapp.com/icons/{id}/{icon}.png?size=64")),
      title: format!(
         "{}{}",
         of("name").as_deref().unwrap_or("Unknown server"),
         if owner { " (owner)" } else { "" }
      ),
      subtitle: [base::text(shared, "nick"), joined]
         .into_iter()
         .flatten()
         .collect::<Vec<_>>()
         .join(", "),
      text,
      actions: vec![act("Go there", move || {
         async move {
            if open_url(&format!("discord://-/channels/{id}")).is_err() {
               toast("Could not go there");
            }
         }
      })],
      ..Entry::default()
   }))
}

async fn blocks(user: u64) -> Vec<Block> {
   let path = format!("/users/{user}/profile?with_mutual_guilds=true");
   let Ok(profile) = discord::read(&path).await else {
      return vec![say("Could not load this profile.")];
   };
   let shared = items(&profile, "mutual_guilds");
   if shared.is_empty() {
      return vec![say("You share no servers.")];
   }
   let mut blocks = Vec::new();
   for shared in shared {
      let Some(id) = base::id(&shared, "id") else {
         continue;
      };
      let server = stores::read("guilds", &pad(id)).await;
      let member = stores::read("members", &format!("{}:{}", pad(id), pad(user))).await;
      blocks.extend(entry(&shared, user, server.as_ref(), member.as_ref()));
   }
   blocks
}

struct BetterMutualServers;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_read],
   description: "Lists the servers you share with someone, with their nickname, roles and join date there.",
   version: "0.2.0",
   author: "Z1xus",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for BetterMutualServers {
   async fn init() -> Result<(), String> {
      pages::add(0_u32, "Mutual Servers")
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user).await),
         event => pages::event(tag, &event).await,
      }
   }
}

// Original authors: Cynosphere (150745989836308480), sunnie
// (406028027768733696), RyanCaoDev (952235800110694471), LordElias
// (319460781567639554), AutumnVN (393694671383166998), Hen
// (279266228151779329), meowabyte (105170831130234880)
//
// MoreUserTags for Pandacord, a port of MoreUserTags
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/moreUserTags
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   MINUTE,
   items,
   pad,
   truthy,
};
use sunbird::plugin::{
   gateway::Payload,
   host::now,
   json::Value,
   ui::Rendered,
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "bots", title = "Mark bots too", default = false)]
   bots: bool,
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Mark,
   Created,
}

/// From the strongest down: the tag and the permissions that earn it.
const RANKS: [(&str, u64); 3] = [
   ("ADMIN", 1 << 3),
   ("STAFF", 1 << 4 | 1 << 5 | 1 << 28),
   ("MOD", 1 << 1 | 1 << 2 | 1 << 13 | 1 << 40),
];
const GRAY: u32 = 0xFF94_9BA4;
const YELLOW: u32 = 0xFFF0_B232;
const BLURPLE: u32 = 0xFF58_65F2;

/// What each role of a server may do, read from the cache at `at`.
struct Server {
   at:    u64,
   owner: Option<u64>,
   roles: HashMap<u64, u64>,
}

thread_local! {
   static SERVERS: RefCell<HashMap<u64, Server>> = RefCell::default();
}

/// Has a recent look at `server` in `SERVERS`. Servers change little, so each
/// is read once in a while.
async fn load(server: u64) {
   let now = now();
   let fresh = SERVERS.with_borrow(|servers| {
      servers
         .get(&server)
         .is_some_and(|server| now - server.at < 10 * MINUTE)
   });
   if fresh {
      return;
   }
   if let Some(guild) = stores::read("guilds", &pad(server)).await {
      let owner = guild
         .get("properties")
         .and_then(|properties| base::id(&properties, "owner_id"));
      let roles = items(&guild, "roles")
         .iter()
         .filter_map(|role| Some((base::id(role, "id")?, base::id(role, "permissions")?)))
         .collect();
      SERVERS.with_borrow_mut(|servers| {
         servers.insert(server, Server {
            at: now,
            owner,
            roles,
         })
      });
   }
}

async fn mark(message: &Value) -> Option<Rendered> {
   if base::id(message, "webhook_id").is_some() {
      return Some(notes::colored("WEBHOOK", Some(GRAY)));
   }
   let author = message.get("author")?;
   if truthy(&author, "bot") && !Options::load().bots {
      return None;
   }
   let user = base::id(&author, "id")?;
   // A message from the cache does not say its server or its author's roles.
   let server = match base::id(message, "guild_id") {
      Some(server) => server,
      None => stores::server_of(base::id(message, "channel_id")?).await?,
   };
   let member = match message.get("member") {
      Some(member) => Some(member),
      None => stores::read("members", &format!("{}:{}", pad(server), pad(user))).await,
   };
   let held = member
      .map(|member| items(&member, "roles"))
      .unwrap_or_default();
   load(server).await;
   SERVERS.with_borrow(|servers| {
      let server = servers.get(&server)?;
      if server.owner == Some(user) {
         return Some(notes::colored("OWNER", Some(YELLOW)));
      }
      let may = held
         .iter()
         .filter_map(|role| server.roles.get(&role.unsigned()?))
         .fold(0, |all, permissions| all | permissions);
      let (tag, _) = RANKS.into_iter().find(|(_, earns)| may & earns != 0)?;
      Some(notes::colored(tag, Some(BLURPLE)))
   })
}

struct MoreUserTags;

#[sunbird_sdk::plugin(
   settings: Options, tags: Hook, grants: [gateway],
   description: "Marks server owners, admins, moderators and webhooks next to their messages.",
   version: "0.2.0",
   author: "Cynosphere, sunnie, RyanCaoDev, LordElias, AutumnVN, Hen, meowabyte",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for MoreUserTags {
   async fn init() -> Result<(), String> {
      notes::add(Hook::Mark, Decoration::MessageHeader, 0)?;
      events::on(Hook::Created, Event::MessageCreate.name())
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      notes::refresh(Hook::Mark, None);
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: Hook, id: u64) {
      if let Some(message) = stores::message(id).await {
         notes::set(tag, id, mark(&message).await);
      }
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      if let Some(id) = payload.id() {
         notes::set(Hook::Mark, id, mark(&payload.json()).await);
      }
   }
}

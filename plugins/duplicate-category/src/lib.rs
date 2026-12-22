// Original authors: lethied (892246841016590386)
//
// DuplicateCategory for Pandacord, a port of DuplicateCategory
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/duplicateCategory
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   choice,
   menu_row,
   warn,
};
use sunbird::plugin::{
   discord_write::WriteMethod,
   gateway::Payload,
   host::{
      defer,
      sleep,
   },
   json::Value,
   ui::{
      MenuTarget,
      choose,
      toast,
   },
};
use sunbird_sdk::Event;

/// Discord's number for a category.
const CATEGORY: u64 = 4;
const VOICE: u64 = 2;
const STAGE: u64 = 13;
/// Kinds of channels that can be made: text, voice, announcement, stage, forum
/// and media.
const KINDS: [u64; 6] = [0, VOICE, 5, STAGE, 15, 16];

thread_local! {
   /// The server of each category.
   static SERVERS: RefCell<HashMap<u64, u64>> = RefCell::default();
}

/// A channel like `channel`, with `fields` of it kept.
fn like(channel: &Value, fields: &[&str], parent: Option<u64>) -> String {
   let kept = fields
      .iter()
      .filter_map(|&field| Some((field, channel.get(field)?.to_text())));
   base::object(kept.chain(parent.map(|parent| ("parent_id", format!("\"{parent}\"")))))
}

async fn make(server: u64, channel: &str) -> Result<Value, String> {
   writes::call(
      WriteMethod::Post,
      &format!("/guilds/{server}/channels"),
      Some(channel),
   )
   .await
   .map_err(|status| format!("Discord answered {status}"))
}

async fn duplicate(server: u64, id: u64) -> Result<(), String> {
   let channels = discord::read(&format!("/guilds/{server}/channels"))
      .await
      .map_err(|status| format!("Discord answered {status}"))?
      .items();
   let category = channels
      .iter()
      .find(|channel| base::id(channel, "id") == Some(id))
      .ok_or("the category is gone")?;
   let name = base::text(category, "name").unwrap_or_default();
   let mut inside = channels
      .iter()
      .filter_map(|channel| {
         let kind = base::id(channel, "type").filter(|kind| KINDS.contains(kind))?;
         (base::id(channel, "parent_id") == Some(id)).then_some((kind, channel))
      })
      .collect::<Vec<_>>();
   inside.sort_by_key(|(_, channel)| base::id(channel, "position"));
   let go = choose(
      Some("Duplicate category".to_owned()),
      Some(format!(
         "This makes a new category named \"{name}\" with {} channels in the server.",
         inside.len()
      )),
      vec![choice("Duplicate"), choice("Cancel")],
   )
   .await;
   if go != Some(0) {
      return Ok(());
   }
   let made = make(
      server,
      &like(category, &["name", "type", "permission_overwrites"], None),
   )
   .await?;
   let parent = base::id(&made, "id").ok_or("Discord made no category")?;
   for (kind, channel) in inside {
      sleep(1000).await;
      let mut fields = vec![
         "name",
         "type",
         "nsfw",
         "rate_limit_per_user",
         "permission_overwrites",
      ];
      if [VOICE, STAGE].contains(&kind) {
         fields.extend(["bitrate", "user_limit"]);
      } else {
         fields.push("topic");
      }
      make(server, &like(channel, &fields, Some(parent))).await?;
   }
   toast(&format!("Copied {name}"));
   Ok(())
}

struct DuplicateCategory;

#[sunbird_sdk::plugin(
   grants: [gateway, discord_write],
   description: "Copies a category with all of its channels and permissions.",
   version: "0.2.0",
   author: "lethied",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for DuplicateCategory {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::ChannelCreate.name())?;
      menu_row(0_u32, MenuTarget::Channel, "Duplicate Category", true)?;
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      let query = "SELECT k FROM channels WHERE json_extract(CAST(v AS TEXT), '$.type') = 4";
      let found = stores::rows(query, &[]).await;
      SERVERS.with_borrow_mut(|servers| {
         servers.extend(found.iter().filter_map(|row| {
            let (server, channel) = stores::text(row.first()?)?.split_once(':')?;
            Some((channel.parse::<u64>().ok()?, server.parse::<u64>().ok()?))
         }));
      });
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      if base::id(&payload.json(), "type") == Some(CATEGORY)
         && let (Some(id), Some(server)) = (payload.id(), payload.guild())
      {
         SERVERS.with_borrow_mut(|servers| servers.insert(id, server));
      }
   }

   fn menu_action_visible(_tag: u32, _target: MenuTarget, id: u64) -> bool {
      SERVERS.with_borrow(|servers| servers.contains_key(&id))
   }

   async fn menu_action(_tag: u32, _child: Option<u32>, _target: MenuTarget, id: u64) {
      let Some(server) = SERVERS.with_borrow(|servers| servers.get(&id).copied()) else {
         return;
      };
      if let Err(err) = duplicate(server, id).await {
         warn(&err);
         toast("Could not copy all of it. You need the Manage Channels permission.");
      }
   }
}

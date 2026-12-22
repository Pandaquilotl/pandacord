// Original authors: Sqaaakoi (259558259491340288), thororen
// (848339671629299742)
//
// VoiceJoinMessages for Pandacord, a port of VoiceJoinMessages
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceJoinMessages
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   lists,
   name_of,
   pad,
};
use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   ui::notify_link,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "only",
      title = "Only these friends",
      description = "User IDs, one per line. Leave it empty for all of your friends.",
      default = "",
      multiline
   )]
   only: String,
}

/// Discord's number for a friend.
const FRIEND: u64 = 1;

thread_local! {
   /// Where each person is.
   static PLACES: RefCell<HashMap<u64, u64>> = RefCell::default();
}

async fn tell(user: u64, channel: u64, server: Option<u64>) -> Option<()> {
   let relationship = stores::read("relationships", &pad(user)).await?;
   if base::id(&relationship, "type") != Some(FRIEND) {
      return None;
   }
   let name = stores::read("users", &pad(user))
      .await
      .and_then(|user| name_of(&user));
   let place = match server {
      Some(server) => {
         let key = format!("{}:{}", pad(server), pad(channel));
         let room = stores::read("channels", &key).await;
         let guild = stores::read("guilds", &pad(server)).await;
         [room, guild.and_then(|guild| guild.get("properties"))]
            .iter()
            .flatten()
            .filter_map(|place| base::text(place, "name"))
            .collect::<Vec<_>>()
            .join(", ")
      },
      None => String::new(),
   };
   let at = server.map_or_else(|| "@me".to_owned(), |server| server.to_string());
   notify_link(
      &format!("{} is in voice", name.as_deref().unwrap_or("A friend")),
      Some(if place.is_empty() { "A call" } else { &place }),
      false,
      &format!("discord://-/channels/{at}/{channel}"),
   );
   Some(())
}

struct VoiceJoinMessages;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway],
   description: "Tells you when a friend goes into a voice channel.",
   version: "0.2.0",
   author: "Sqaaakoi, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for VoiceJoinMessages {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::VoiceStateUpdate.name())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let state = payload.json();
      let user = base::id(&state, "user_id").filter(|&user| Some(user) != current_user());
      let Some(user) = user else {
         return;
      };
      let channel = base::id(&state, "channel_id");
      let before = PLACES.with_borrow_mut(|places| {
         match channel {
            Some(channel) => places.insert(user, channel),
            None => places.remove(&user),
         }
      });
      let Some(channel) = channel.filter(|_| before.is_none()) else {
         return;
      };
      let only = Options::load().only;
      if only.trim().is_empty() || lists(&only, user) {
         tell(user, channel, base::id(&state, "guild_id")).await;
      }
   }
}

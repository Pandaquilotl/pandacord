// Original authors: amia (142007603549962240)
//
// MutualGroupDMs for Pandacord, a port of MutualGroupDMs
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/mutualGroupDMs
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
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

use std::cell::RefCell;

use base::{
   MINUTE,
   items,
   name_of,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   say,
   section,
};
use sunbird::plugin::{
   host::now,
   types::Place,
};

/// The number Discord gives a group chat.
const GROUP: u64 = 3;

struct Group {
   title:   String,
   members: Vec<u64>,
}

struct Held {
   at:     u64,
   groups: Vec<Group>,
}

thread_local! {
   static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

async fn load() -> Option<Vec<Group>> {
   let channels = discord::read("/users/@me/channels").await.ok()?.items();
   Some(
      channels
         .iter()
         .filter(|channel| base::id(channel, "type") == Some(GROUP))
         .map(|channel| {
            let people = items(channel, "recipients");
            let names = || {
               people
                  .iter()
                  .filter_map(name_of)
                  .collect::<Vec<_>>()
                  .join(", ")
            };
            Group {
               title:   base::text(channel, "name").unwrap_or_else(names),
               members: people
                  .iter()
                  .filter_map(|person| base::id(person, "id"))
                  .collect(),
            }
         })
         .collect(),
   )
}

async fn blocks(user: u64) -> Vec<Block> {
   let now = now();
   let fresh =
      HELD.with_borrow(|held| held.as_ref().is_some_and(|held| now - held.at < 5 * MINUTE));
   if !fresh {
      let Some(groups) = load().await else {
         return vec![say("Could not load your group chats.")];
      };
      HELD.set(Some(Held { at: now, groups }));
   }
   let shared = HELD.with_borrow(|held| {
      held
         .iter()
         .flat_map(|held| &held.groups)
         .filter(|group| group.members.contains(&user))
         // Discord leaves you out of the list.
         .map(|group| section(&group.title, format!("{} members", group.members.len() + 1)))
         .collect::<Vec<_>>()
   });
   if shared.is_empty() {
      vec![say("You share no group chats.")]
   } else {
      shared
   }
}

struct MutualGroupDms;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Adds Mutual Groups to the message menu, which lists the group chats you share with the person who wrote it.",
   version: "0.2.0",
   author: "amia",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for MutualGroupDms {
   async fn init() -> Result<(), String> {
      pages::add(0_u32, "Mutual Groups")
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user).await),
         event => pages::event(tag, &event).await,
      }
   }
}

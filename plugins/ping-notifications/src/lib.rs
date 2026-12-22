// Original authors: smuki (691517398523576331)
//
// PingNotifications for Pandacord, a port of PingNotifications
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/pingNotifications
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
   collections::{
      HashMap,
      HashSet,
   },
};

use base::{
   cut,
   name_of,
};
use sunbird::plugin::{
   gateway::Payload,
   host::{
      defer,
      now,
   },
   ui::notify_link,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "wait",
      title = "Wait this many minutes before telling me about the same friend again",
      default = 5.0
   )]
   wait: f64,
}

/// Discord's number for a friend.
const FRIEND: u64 = 1;

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Created,
   Added,
   Removed,
}

thread_local! {
   static FRIENDS: RefCell<HashSet<u64>> = RefCell::default();
   /// When you last heard about each friend.
   static TOLD: RefCell<HashMap<u64, u64>> = RefCell::default();
}

fn tell(payload: &Payload) -> Option<()> {
   let (id, channel, server) = (payload.id()?, payload.channel()?, payload.guild()?);
   let author = payload.author()?;
   if !FRIENDS.with_borrow(|friends| friends.contains(&author)) {
      return None;
   }
   #[expect(
      clippy::cast_possible_truncation,
      clippy::cast_sign_loss,
      reason = "casts saturate"
   )]
   let wait = (Options::load().wait * 60_000.0) as u64;
   let now = now();
   let last = TOLD.with_borrow(|told| told.get(&author).copied());
   if last.is_some_and(|last| now - last < wait) {
      return None;
   }
   let name = name_of(&payload.json().get("author")?)?;
   let content = payload.content().filter(|content| !content.is_empty());
   TOLD.with_borrow_mut(|told| told.insert(author, now));
   notify_link(
      &format!("{name} wrote in a server"),
      Some(
         content
            .as_deref()
            .map_or("(no text)", |content| cut(content, 200)),
      ),
      false,
      &format!("discord://-/channels/{server}/{channel}/{id}"),
   );
   Some(())
}

struct PingNotifications;

#[sunbird_sdk::plugin(
   settings: Options, tags: Hook, grants: [gateway],
   description: "Tells you when a friend writes in a server you share.",
   version: "0.2.0",
   author: "smuki",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for PingNotifications {
   async fn init() -> Result<(), String> {
      events::on(Hook::Created, Event::MessageCreate.name())?;
      events::on(Hook::Added, Event::RelationshipAdd.name())?;
      events::on(Hook::Removed, Event::RelationshipRemove.name())?;
      defer(Hook::Added.into(), 0);
      Ok(())
   }

   async fn deferred(_tag: Hook, _id: u64) {
      FRIENDS.set(stores::related(FRIEND).await);
   }

   async fn account_switched(_user: u64) {
      defer(Hook::Added.into(), 0);
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      if matches!(tag, Hook::Created) {
         tell(payload);
         return;
      }
      let json = payload.json();
      let Some(user) = base::id(&json, "id") else {
         return;
      };
      FRIENDS.with_borrow_mut(|friends| {
         if matches!(tag, Hook::Removed) {
            friends.remove(&user);
         } else if base::id(&json, "type") == Some(FRIEND) {
            friends.insert(user);
         }
      });
   }
}

// Original authors: omaw (1155026301791514655)
//
// PendingFriendRequest for Pandacord, a port of PendingFriendRequest
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/pendingFriendRequest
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
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use std::{
   cell::RefCell,
   collections::HashSet,
};

use base::{
   choice,
   keep,
};
use sunbird::plugin::{
   discord_write::WriteMethod,
   gateway::Payload,
   host::defer,
   ui::{
      Choice,
      MenuTarget,
      MessageAction,
      add_menu_action,
      toast,
   },
};
use sunbird_sdk::Event;

/// Discord's number for a request you sent.
const SENT: u64 = 4;

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Cancel,
   Changed,
   Removed,
}

thread_local! {
   static REQUESTS: RefCell<HashSet<u64>> = RefCell::default();
}

fn waits(user: u64) -> bool {
   REQUESTS.with_borrow(|requests| requests.contains(&user))
}

struct PendingFriendRequest;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway, discord_write],
   description: "Cancels a friend request you sent from the menu of the person.",
   version: "0.2.0",
   author: "omaw",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for PendingFriendRequest {
   async fn init() -> Result<(), String> {
      events::on(Hook::Changed, Event::RelationshipAdd.name())?;
      events::on(Hook::Changed, Event::RelationshipUpdate.name())?;
      events::on(Hook::Removed, Event::RelationshipRemove.name())?;
      let row = MessageAction {
         row: Choice {
            danger: true,
            ..choice("Cancel Friend Request")
         },
         ..base::row("", None, true, &[])
      };
      keep(add_menu_action(
         Hook::Cancel.into(),
         MenuTarget::User,
         &row,
      )?);
      defer(Hook::Changed.into(), 0);
      Ok(())
   }

   async fn deferred(_tag: Hook, _id: u64) {
      REQUESTS.set(stores::related(SENT).await);
   }

   async fn account_switched(_user: u64) {
      defer(Hook::Changed.into(), 0);
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      let Some(user) = base::id(&json, "id") else {
         return;
      };
      let waiting = matches!(tag, Hook::Changed) && base::id(&json, "type") == Some(SENT);
      REQUESTS.with_borrow_mut(|requests| {
         if waiting {
            requests.insert(user);
         } else {
            requests.remove(&user);
         }
      });
   }

   fn menu_action_visible(_tag: Hook, _target: MenuTarget, user: u64) -> bool {
      waits(user)
   }

   async fn menu_action(_tag: Hook, _child: Option<u32>, _target: MenuTarget, user: u64) {
      // Only ever a request: this same call would end a friendship.
      if !waits(user) {
         return;
      }
      let path = format!("/users/@me/relationships/{user}");
      if writes::call(WriteMethod::Delete, &path, None).await.is_ok() {
         REQUESTS.with_borrow_mut(|requests| requests.remove(&user));
         toast("Friend request canceled");
      } else {
         toast("Could not cancel the request");
      }
   }
}

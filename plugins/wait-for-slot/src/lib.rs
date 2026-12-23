// Original authors: omaw (1155026301791514655), prism (390884143749136386)
//
// WaitForSlot for Pandacord, a port of WaitForSlot
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/waitForSlot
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
#[path = "../../shared/voice.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod voice;

use std::{
   cell::RefCell,
   collections::{
      HashMap,
      HashSet,
   },
};

use base::menu_row;
use sunbird::plugin::{
   gateway::Payload,
   host::defer,
   ui::{
      MenuTarget,
      notify_link,
      toast,
   },
};

struct Limited {
   server: u64,
   name:   String,
   limit:  usize,
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Voice,
   Wait,
   Stop,
}

thread_local! {
   /// The voice channels with a limit.
   static LIMITED: RefCell<HashMap<u64, Limited>> = RefCell::default();
   static WAITING: RefCell<HashSet<u64>> = RefCell::default();
}

const LIMITS: &str = "SELECT k, json_extract(CAST(v AS TEXT), '$.name'), json_extract(CAST(v AS \
                      TEXT), '$.user_limit') FROM channels WHERE json_extract(CAST(v AS TEXT), \
                      '$.type') = 2 AND json_extract(CAST(v AS TEXT), '$.user_limit') > 0";

struct WaitForSlot;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway],
   description: "Tells you when a full voice channel has room again.",
   version: "0.2.0",
   author: "omaw, prism",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for WaitForSlot {
   async fn init() -> Result<(), String> {
      voice::watch(Hook::Voice)?;
      menu_row(
         Hook::Wait,
         MenuTarget::Channel,
         "Tell Me When There Is Room",
         true,
      )?;
      menu_row(
         Hook::Stop,
         MenuTarget::Channel,
         "Stop Waiting for Room",
         true,
      )?;
      defer(Hook::Voice.into(), 0);
      Ok(())
   }

   async fn deferred(_tag: Hook, _id: u64) {
      let found = stores::rows(LIMITS, &[]).await;
      let limited = found.iter().filter_map(|row| {
         let (server, channel) = stores::text(row.first()?)?.split_once(':')?;
         Some((channel.parse().ok()?, Limited {
            server: server.parse().ok()?,
            name:   stores::text(row.get(1)?)?.to_owned(),
            limit:  usize::try_from(stores::id(row.get(2)?)?).ok()?,
         }))
      });
      LIMITED.with_borrow_mut(|held| held.extend(limited));
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      for channel in voice::left(payload) {
         if !WAITING.with_borrow(|waiting| waiting.contains(&channel)) {
            continue;
         }
         LIMITED.with_borrow(|limited| {
            let Some(room) = limited.get(&channel) else {
               return;
            };
            if voice::people(channel).len() >= room.limit {
               return;
            }
            WAITING.with_borrow_mut(|waiting| waiting.remove(&channel));
            notify_link(
               &format!("{} has room", room.name),
               Some("Someone left the voice channel"),
               true,
               &format!("discord://-/channels/{}/{channel}", room.server),
            );
         });
      }
   }

   fn menu_action_visible(tag: Hook, _target: MenuTarget, channel: u64) -> bool {
      let waits = WAITING.with_borrow(|waiting| waiting.contains(&channel));
      match tag {
         Hook::Stop => waits,
         _ => !waits && LIMITED.with_borrow(|limited| limited.contains_key(&channel)),
      }
   }

   async fn menu_action(tag: Hook, _child: Option<u32>, _target: MenuTarget, channel: u64) {
      if matches!(tag, Hook::Stop) {
         WAITING.with_borrow_mut(|waiting| waiting.remove(&channel));
         return;
      }
      LIMITED.with_borrow(|limited| {
         if let Some(room) = limited.get(&channel) {
            WAITING.with_borrow_mut(|waiting| waiting.insert(channel));
            toast(&format!("You will hear when {} has room", room.name));
         }
      });
   }
}

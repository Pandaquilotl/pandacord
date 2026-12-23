// Original authors: Joona (297410829589020673)
//
// AtSomeone for Pandacord, a port of AtSomeone
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/atSomeone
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
   Regex,
   keep,
   random,
   truthy,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   gateway::Payload,
   host::{
      current_user,
      defer,
   },
   messages::hook_send,
   types::Place,
   ui::toast,
};
use sunbird_sdk::Event;

thread_local! {
   /// Who talked lately, by channel.
   static TALKERS: RefCell<HashMap<u64, HashSet<u64>>> = RefCell::default();
}

const TALKED: &str = "SELECT DISTINCT json_extract(CAST(v AS TEXT), '$.channel_id'), \
                      json_extract(CAST(v AS TEXT), '$.author.id') FROM messages WHERE \
                      json_extract(CAST(v AS TEXT), '$.webhook_id') IS NULL AND NOT \
                      coalesce(json_extract(CAST(v AS TEXT), '$.author.bot'), 0)";

fn add(channel: u64, user: u64) {
   TALKERS.with_borrow_mut(|talkers| talkers.entry(channel).or_default().insert(user));
}

struct AtSomeone;

#[sunbird_sdk::plugin(
   grants: [messages, gateway],
   description: "Turns @someone in your message into a mention of a random person who talked in the channel.",
   version: "0.2.0",
   author: "Joona",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for AtSomeone {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::MessageCreate.name())?;
      keep(hook_send(0));
      // `send` has to answer at once, so the cached messages are read ahead.
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      for row in stores::rows(TALKED, &[]).await {
         if let [channel, user] = row.as_slice()
            && let (Some(channel), Some(user)) = (stores::id(channel), stores::id(user))
         {
            add(channel, user);
         }
      }
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      let bot = json
         .get("author")
         .is_some_and(|author| truthy(&author, "bot"));
      if let (false, None, Some(channel), Some(author)) = (
         bot,
         base::text(&json, "webhook_id"),
         payload.channel(),
         payload.author(),
      ) {
         add(channel, author);
      }
   }

   fn send(_tag: u32, text: String, place: Place) -> SendVerdict {
      let someone = Regex::new(r"(?<!\w)@someone\b", "gi");
      let Some(channel) = place.channel.filter(|_| someone.test(&text)) else {
         return SendVerdict::Keep;
      };
      let me = current_user();
      let people = TALKERS.with_borrow(|talkers| {
         talkers
            .get(&channel)
            .into_iter()
            .flatten()
            .copied()
            .filter(|&user| Some(user) != me)
            .collect::<Vec<_>>()
      });
      if people.is_empty() {
         toast("Nobody else has talked here yet");
         return SendVerdict::Keep;
      }
      SendVerdict::Replace(someone.replace(&text, |_| {
         Some(format!("<@{}>", people[random(people.len())]))
      }))
   }
}

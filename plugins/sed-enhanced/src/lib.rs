// Original authors: dawn (604653220341743618), Willow (965933914092888074), kat
// (665120188047556609)
//
// SedEnhanced for Pandacord, a port of SedEnhanced
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/sedEnhanced
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Changed in December 2026: rewritten for Pandacord, and converted to Rust
// later that month. It does what the original's description says, but none of
// the original's code is used.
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
#[path = "../../shared/writes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod writes;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   Regex,
   keep,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   discord_write::WriteMethod,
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

struct Last {
   id:      u64,
   content: String,
}

struct Edit {
   channel: u64,
   id:      u64,
   content: String,
}

thread_local! {
   /// Your last message in each channel.
   static LAST: RefCell<HashMap<u64, Last>> = RefCell::default();
   /// Edits `send` made up and can't wait for.
   static EDITS: RefCell<Vec<Edit>> = const { RefCell::new(Vec::new()) };
}

/// What your last message in `channel` turns into, or why it can't.
fn fixed(channel: u64, old: &str, new: &str, flags: &str) -> Result<Edit, &'static str> {
   LAST.with_borrow(|last| {
      let last = last
         .get(&channel)
         .ok_or("No message of yours in this channel to fix yet")?;
      if old.chars().count() > 200 {
         return Err("That pattern is too long");
      }
      let pattern = Regex::parse(old, flags).map_err(|_| "That is not a valid pattern")?;
      let content = pattern.swap(&last.content, &new.replace(r"\/", "/"));
      if content == last.content {
         return Err("Nothing in your last message matched");
      }
      Ok(Edit {
         channel,
         id: last.id,
         content,
      })
   })
}

struct SedEnhanced;

#[sunbird_sdk::plugin(
   grants: [messages, gateway, discord_write],
   description: "Fixes a typo in your last message: send s/old/new/ and the message is edited in place.",
   version: "0.2.0",
   author: "dawn, Willow, kat",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for SedEnhanced {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::MessageCreate.name())?;
      events::on(0_u32, Event::MessageUpdate.name())?;
      keep(hook_send(0));
      Ok(())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let (Some(id), Some(channel), Some(content)) =
         (payload.id(), payload.channel(), payload.content())
      else {
         return;
      };
      let mine = payload.event() == Event::MessageCreate.name()
         && payload
            .author()
            .is_some_and(|author| Some(author) == current_user());
      LAST.with_borrow_mut(|last| {
         if mine || last.get(&channel).is_some_and(|last| last.id == id) {
            last.insert(channel, Last { id, content });
         }
      });
   }

   fn send(_tag: u32, text: String, place: Place) -> SendVerdict {
      let command = Regex::new(r"^s\/((?:\\\/|[^/])+)\/((?:\\\/|[^/])*)\/?([gimsuy]*)$", "");
      let (Some(found), Some(channel)) = (command.first(text.trim()), place.channel) else {
         return SendVerdict::Keep;
      };
      let part = |at| found.group(at).unwrap_or_default();
      match fixed(channel, part(1), part(2), part(3)) {
         Ok(edit) => {
            EDITS.with_borrow_mut(|edits| edits.push(edit));
            defer(0, 0);
         },
         Err(why) => toast(why),
      }
      SendVerdict::Drop
   }

   async fn deferred(_tag: u32, _id: u64) {
      for edit in EDITS.take() {
         let path = format!("/channels/{}/messages/{}", edit.channel, edit.id);
         let body = base::object([("content", edit.content.to_json())]);
         if let Err(status) = writes::call(WriteMethod::Patch, &path, Some(&body)).await {
            toast(&format!("Discord refused the edit ({status})"));
         }
      }
   }
}

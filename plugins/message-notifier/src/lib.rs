// Original authors: cassie (280411966126948353), mochie (1043599230247374869)
//
// MessageNotifier for Pandacord, a port of MessageNotifier
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageNotifier
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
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
#[path = "../../shared/events.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod events;

use base::{
   cut,
   lists,
   name_of,
};
use sunbird::plugin::{
   gateway::Payload,
   ui::notify,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "users",
      title = "User IDs to watch",
      description = "One user ID per line or separated by commas. Turn on Developer Mode in \
                     Discord's settings to copy an ID.",
      default = "",
      multiline
   )]
   users: String,
}

struct MessageNotifier;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway],
   description: "Shows a notification whenever someone you choose sends a message.",
   version: "0.2.0",
   author: "cassie, mochie",
   platform: "desktop",
)]
impl Plugin for MessageNotifier {
   async fn init() -> Result<(), String> {
      events::on(0_u32, Event::MessageCreate.name())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      if !payload
         .author()
         .is_some_and(|author| lists(&Options::load().users, author))
      {
         return;
      }
      let Some(name) = payload
         .json()
         .get("author")
         .and_then(|author| name_of(&author))
      else {
         return;
      };
      let content = payload.content().filter(|content| !content.is_empty());
      let body = content
         .as_deref()
         .map_or("(no text)", |content| cut(content, 200));
      notify(&format!("{name} sent a message"), Some(body), false);
   }
}

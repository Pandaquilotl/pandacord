// Original authors: V (343383572805058560), c0nnorgg (1088882977985003620)
//
// HideAttachments for Pandacord, a port of HideAttachments
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/hideAttachments
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors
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

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::message_row;
use sunbird::plugin::{
   entities::Message,
   messages::update_local,
   ui::toast,
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Hide,
   Show,
}

/// The parts of a message that get hidden.
const PARTS: [&str; 2] = ["attachments", "embeds"];

thread_local! {
   /// The parts taken off each message, as JSON.
   static HIDDEN: RefCell<HashMap<u64, [String; 2]>> = RefCell::default();
}

fn update(id: u64, channel: u64, parts: &[String; 2]) -> bool {
   let ids = [
      ("id", format!("\"{id}\"")),
      ("channel_id", format!("\"{channel}\"")),
   ];
   update_local(&base::object(
      ids.into_iter().chain(PARTS.into_iter().zip(parts.clone())),
   ))
}

struct HideAttachments;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [messages],
   description: "Hides the attachments and embeds of single messages, only for you.",
   version: "0.2.0",
   author: "V, c0nnorgg",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for HideAttachments {
   async fn init() -> Result<(), String> {
      message_row(Hook::Hide, "Hide Attachments", true)?;
      message_row(Hook::Show, "Show Attachments", true)
   }

   fn action_visible(tag: Hook, message: &Message) -> bool {
      let hidden =
         HIDDEN.with_borrow(|hidden| message.id().is_some_and(|id| hidden.contains_key(&id)));
      match tag {
         Hook::Show => hidden,
         Hook::Hide => {
            !hidden && !(message.attachments().is_empty() && message.embeds().is_empty())
         },
      }
   }

   async fn message_action(tag: Hook, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(channel)) = (message.id(), message.channel()) else {
         return;
      };
      match tag {
         Hook::Hide => {
            let json = message.json();
            let parts = PARTS.map(|part| {
               json
                  .get(part)
                  .map_or_else(|| "[]".to_owned(), |list| list.to_text())
            });
            if update(id, channel, &["[]".to_owned(), "[]".to_owned()]) {
               HIDDEN.with_borrow_mut(|hidden| hidden.insert(id, parts));
            } else {
               toast("Could not hide them");
            }
         },
         Hook::Show => {
            if let Some(parts) = HIDDEN.with_borrow_mut(|hidden| hidden.remove(&id))
               && !update(id, channel, &parts)
            {
               toast("Could not show them again. Leave the channel and come back.");
            }
         },
      }
   }
}

// Original authors: Samwich (976176454511509554)
//
// StickerBlocker for Pandacord, a port of StickerBlocker
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/stickerBlocker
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
#[path = "../../shared/rewrites.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod rewrites;

use std::{
   cell::RefCell,
   collections::BTreeMap,
};

use base::{
   choice,
   items,
   keep,
};
use exports::sunbird::plugin::rewrite_handler::Verdict;
use sunbird::plugin::{
   entities::Message,
   gateway::Payload,
   json::Value,
   messages::update_local,
   ui::{
      Choice,
      MessageAction,
      add_message_action,
      choose,
      toast,
   },
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "list",
      title = "Blocked stickers",
      description = "Shows them, and unblocks the one you pick"
   )]
   _list: (),
}

const NOTE: &str = "*(blocked sticker)*";

thread_local! {
   /// Names by sticker id.
   static BLOCKED: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

fn store() {
   let fields = BLOCKED
      .with_borrow(|blocked| base::object(blocked.iter().map(|(id, name)| (id, name.to_json()))));
   base::save("blocked", &fields);
}

fn stickers(message: &Value) -> Vec<(String, Value)> {
   items(message, "sticker_items")
      .into_iter()
      .filter_map(|sticker| Some((base::text(&sticker, "id")?, sticker)))
      .collect()
}

/// `content`, or a note in place of a message that was only stickers.
fn shown(content: Option<String>) -> String {
   content
      .filter(|content| !content.is_empty())
      .unwrap_or_else(|| NOTE.to_owned())
      .to_json()
}

struct StickerBlocker;

#[sunbird_sdk::plugin(
   settings: Options, grants: [rewrite, discord_write, messages],
   description: "Hides stickers you block from new messages.",
   version: "0.2.0",
   author: "Samwich",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for StickerBlocker {
   async fn init() -> Result<(), String> {
      let blocked = base::saved("blocked")
         .into_iter()
         .filter_map(|(id, name)| Some((id, name.text()?)))
         .collect();
      BLOCKED.set(blocked);
      rewrites::before(0_u32, Event::MessageCreate)?;
      let row = MessageAction {
         row: Choice {
            danger: true,
            ..choice("Block Sticker")
         },
         ..base::row("", None, true, &[])
      };
      keep(add_message_action(0, &row)?);
      Ok(())
   }

   async fn setting_pressed(_key: String) {
      let blocked = BLOCKED.with_borrow(Clone::clone);
      if blocked.is_empty() {
         return toast("You have not blocked any stickers");
      }
      let rows = blocked.values().map(|name| choice(name)).collect();
      let pick = choose(Some("Unblock which sticker?".to_owned()), None, rows).await;
      let Some((id, name)) = pick.and_then(|pick| blocked.iter().nth(pick as usize)) else {
         return;
      };
      BLOCKED.with_borrow_mut(|blocked| blocked.remove(id));
      store();
      toast(&format!("Unblocked {name}"));
   }

   fn rewrite(_tag: u32, payload: &Payload) -> Verdict {
      let json = payload.json();
      let all = stickers(&json);
      let kept = BLOCKED.with_borrow(|blocked| {
         all.iter()
            .filter(|(id, _)| !blocked.contains_key(id))
            .map(|(_, sticker)| sticker.to_text())
            .collect::<Vec<_>>()
      });
      if kept.len() < all.len() {
         json.set("sticker_items", &format!("[{}]", kept.join(",")));
         json.set("content", &shown(base::text(&json, "content")));
      }
      Verdict::Keep
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !message.sticker_items().is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(channel)) = (message.id(), message.channel()) else {
         return;
      };
      BLOCKED.with_borrow_mut(|blocked| {
         for (id, sticker) in stickers(&message.json()) {
            blocked.insert(id, base::text(&sticker, "name").unwrap_or_default());
         }
      });
      store();
      update_local(&base::object([
         ("id", format!("\"{id}\"")),
         ("channel_id", format!("\"{channel}\"")),
         ("sticker_items", "[]".to_owned()),
         ("content", shown(message.content())),
      ]));
   }
}

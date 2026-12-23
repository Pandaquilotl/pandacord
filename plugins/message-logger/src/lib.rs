// Original authors: Syncxv (549244932213309442), Key (1230319937155760131)
//
// MessageLogger for Pandacord, a port of MessageLoggerEnhanced
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageLoggerEnhanced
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
#[path = "../../shared/recent.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod recent;
#[path = "../../shared/rewrites.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod rewrites;

use std::cell::RefCell;

use base::{
   cut,
   warn,
};
use exports::sunbird::plugin::rewrite_handler::Verdict;
use recent::Recent;
use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   messages::update_local,
};
use sunbird_sdk::Event;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(key = "deletes", title = "Keep deleted messages", default = true)]
   deletes: bool,
   #[setting(
      key = "edits",
      title = "Show what edited messages said before",
      default = true
   )]
   edits:   bool,
   #[setting(
      key = "own",
      title = "Keep my own deleted messages too",
      description = "Off lets your own deletes go through, so deleting your messages still works",
      default = false
   )]
   own:     bool,
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Created,
   Updated,
   Deleted,
}

/// A message as it is now, and the line that says what it was.
struct Seen {
   channel: u64,
   author:  u64,
   content: String,
   note:    String,
}

thread_local! {
   static SEEN: RefCell<Recent<Seen>> = RefCell::new(Recent::new(2000));
}

/// `text` as lines of a quote.
fn quoted(text: &str) -> String {
   text.replace('\n', "\n> ")
}

fn update(payload: &Payload, id: u64, content: &str) {
   SEEN.with_borrow_mut(|seen| {
      let Some(old) = seen.get_mut(id) else {
         return;
      };
      // Discord also sends an update once a link's preview is ready, which
      // changes no text.
      if old.content != content {
         let before = cut(&old.content, 300);
         let more = if before.len() < old.content.len() {
            "..."
         } else {
            ""
         };
         old.note = if Options::load().edits && !before.is_empty() {
            format!("\n> edited, was: {}{more}", quoted(before))
         } else {
            String::new()
         };
         content.clone_into(&mut old.content);
      }
      if !old.note.is_empty()
         && let Some(message) = payload.message()
         && let Err(err) = message.set_content(&format!("{content}{}", old.note))
      {
         warn(&format!("could not show an edit: {}", err.name()));
      }
   });
}

/// Marks message `id` as deleted in place of deleting it, and says whether it
/// did.
fn keep_deleted(id: u64) -> bool {
   let options = Options::load();
   SEEN.with_borrow(|seen| {
      let Some(old) = seen
         .get(id)
         .filter(|old| options.deletes && !old.content.is_empty())
      else {
         return false;
      };
      if !options.own && Some(old.author) == current_user() {
         return false;
      }
      let content = format!("{}{}\n> deleted", old.content, old.note);
      update_local(&base::object([
         ("id", format!("\"{id}\"")),
         ("channel_id", format!("\"{}\"", old.channel)),
         ("content", content.to_json()),
      ]))
   })
}

struct MessageLogger;

#[sunbird_sdk::plugin(
   settings: Options, tags: Hook, grants: [rewrite, discord_write, messages],
   description: "Keeps deleted messages visible and shows what edited messages said before. It only covers messages seen while Discord was open.",
   version: "0.2.0",
   author: "Syncxv, Key",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for MessageLogger {
   async fn init() -> Result<(), String> {
      events::on(Hook::Created, Event::MessageCreate.name())?;
      rewrites::before(Hook::Updated, Event::MessageUpdate)?;
      rewrites::before(Hook::Deleted, Event::MessageDelete)
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      if let (Some(id), Some(channel), Some(author), Some(content)) = (
         payload.id(),
         payload.channel(),
         payload.author(),
         payload.content(),
      ) {
         SEEN.with_borrow_mut(|seen| {
            seen.insert(id, Seen {
               channel,
               author,
               content,
               note: String::new(),
            });
         });
      }
   }

   fn rewrite(tag: Hook, payload: &Payload) -> Verdict {
      let Some(id) = payload.id() else {
         return Verdict::Keep;
      };
      match (tag, payload.content()) {
         (Hook::Updated, Some(content)) => update(payload, id, &content),
         (Hook::Deleted, _) if keep_deleted(id) => return Verdict::Drop,
         _ => {},
      }
      Verdict::Keep
   }
}

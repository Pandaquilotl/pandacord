// Original authors: lethied (892246841016590386)
//
// BetterPollDetails for Pandacord, a port of BetterPollDetails
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterPollDetails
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
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/recent.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod recent;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::cell::RefCell;

use base::items;
use recent::Recent;
use sunbird::plugin::{
   gateway::Payload,
   json::Value,
   ui::Rendered,
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Votes,
   Created,
   VoteAdded,
   VoteRemoved,
}

/// A poll's answers in order, each with its id, its text and its votes.
struct Poll(Vec<(u64, String, u64)>);

const KEPT: usize = 300;

thread_local! {
   /// Polls as the votes since changed them, which the cache may not hold yet.
   static POLLS: RefCell<Recent<Poll>> = RefCell::new(Recent::new(KEPT));
}

fn read(message: &Value) -> Option<Poll> {
   let poll = message.get("poll")?;
   let counts = poll
      .get("results")
      .map(|results| items(&results, "answer_counts"))
      .unwrap_or_default();
   let votes = |answer| {
      counts
         .iter()
         .find(|entry| base::id(entry, "id") == Some(answer))
         .and_then(|entry| base::id(entry, "count"))
         .unwrap_or(0)
   };
   let answers = items(&poll, "answers")
      .iter()
      .filter_map(|answer| {
         let id = base::id(answer, "answer_id")?;
         let text = answer
            .get("poll_media")
            .and_then(|media| base::text(&media, "text"));
         Some((
            id,
            text.unwrap_or_else(|| format!("Answer {id}")),
            votes(id),
         ))
      })
      .collect::<Vec<_>>();
   (!answers.is_empty()).then_some(Poll(answers))
}

fn remember(id: u64, poll: Poll) {
   POLLS.with_borrow_mut(|polls| polls.insert(id, poll));
}

fn describe(poll: &Poll) -> String {
   let total = poll.0.iter().map(|(_, _, votes)| votes).sum::<u64>();
   if total == 0 {
      return "No votes yet".to_owned();
   }
   poll
      .0
      .iter()
      .map(|(_, text, votes)| format!("{text}: {votes} ({}%)", (votes * 100 + total / 2) / total))
      .collect::<Vec<_>>()
      .join("\n")
}

/// Has the poll of message `id` in `POLLS`, if it has one.
async fn load(id: u64) {
   if POLLS.with_borrow(|polls| polls.get(id).is_some()) {
      return;
   }
   if let Some(poll) = stores::message(id).await.as_ref().and_then(read) {
      remember(id, poll);
   }
}

struct BetterPollDetails;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [gateway],
   description: "Shows the votes of a poll before you vote.",
   version: "0.2.0",
   author: "lethied",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for BetterPollDetails {
   async fn init() -> Result<(), String> {
      notes::add(Hook::Votes, Decoration::MessageContent, 0)?;
      events::on(Hook::Created, Event::MessageCreate.name())?;
      events::on(Hook::VoteAdded, "MESSAGE_POLL_VOTE_ADD")?;
      events::on(Hook::VoteRemoved, "MESSAGE_POLL_VOTE_REMOVE")
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: Hook, id: u64) {
      load(id).await;
      let text = POLLS.with_borrow(|polls| polls.get(id).map(describe));
      notes::set(tag, id, text.map(notes::line));
   }

   async fn gateway_event(tag: Hook, payload: &Payload) {
      let json = payload.json();
      if matches!(tag, Hook::Created) {
         if let (Some(id), Some(poll)) = (payload.id(), read(&json)) {
            remember(id, poll);
         }
         return;
      }
      let (Some(id), Some(answer)) = (base::id(&json, "message_id"), base::id(&json, "answer_id"))
      else {
         return;
      };
      load(id).await;
      let changed = POLLS.with_borrow_mut(|polls| {
         let poll = polls.get_mut(id)?;
         let (_, _, votes) = poll.0.iter_mut().find(|(id, ..)| *id == answer)?;
         *votes = if matches!(tag, Hook::VoteAdded) {
            *votes + 1
         } else {
            votes.saturating_sub(1)
         };
         Some(())
      });
      if changed.is_some() {
         notes::refresh(Hook::Votes, Some(id));
      }
   }
}

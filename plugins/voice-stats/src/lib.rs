// Original authors: Moowi (246128594756173824)
//
// VoiceStats for Pandacord, a port of VoiceStats
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/voiceStats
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/voice.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod voice;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::MINUTE;
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   commands::Outcome,
   gateway::Payload,
   host::{
      current_user,
      defer,
      now,
      sleep,
   },
   types::Place,
};

struct Stats {
   /// Milliseconds together, by user id.
   together: HashMap<u64, u64>,
   counted:  u64,
   /// Whose time it is, kept for the count an account switch ends.
   me:       Option<u64>,
}

thread_local! {
   static STATS: RefCell<Stats> = RefCell::new(Stats {
      together: HashMap::new(),
      counted:  now(),
      me:       current_user(),
   });
}

/// Adds the time since it last ran for everyone in your channel.
fn count() {
   let now = now();
   let fields = STATS.with_borrow_mut(|stats| {
      let passed = now - std::mem::replace(&mut stats.counted, now);
      let me = stats.me?;
      let mut others = voice::people(voice::place(me)?);
      others.retain(|&user| user != me);
      if others.is_empty() {
         return None;
      }
      for user in others {
         *stats.together.entry(user).or_default() += passed;
      }
      let times = stats.together.iter();
      Some(base::object(
         times.map(|(user, ms)| (user.to_string(), ms.to_string())),
      ))
   });
   if let Some(fields) = fields {
      base::save("together", &fields);
   }
}

fn span(ms: u64) -> String {
   let minutes = ms / MINUTE;
   if minutes < 60 {
      format!("{minutes}m")
   } else {
      format!("{}h {}m", minutes / 60, minutes % 60)
   }
}

struct VoiceStats;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Counts how long you spent in voice with each person, shown with /voicestats.",
   version: "0.2.0",
   author: "Moowi",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for VoiceStats {
   async fn init() -> Result<(), String> {
      let together = base::saved("together")
         .into_iter()
         .filter_map(|(user, ms)| Some((user.parse().ok()?, ms.unsigned()?)))
         .collect();
      STATS.with_borrow_mut(|stats| stats.together = together);
      voice::watch(0_u32)?;
      slash::add(
         0_u32,
         "voicestats",
         "Shows who you spent the most time in voice with",
         Vec::new(),
      )?;
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      loop {
         sleep(60_000).await;
         count();
      }
   }

   async fn account_switched(user: u64) {
      count();
      STATS.with_borrow_mut(|stats| stats.me = Some(user));
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      // The time before goes to who was here.
      count();
      voice::left(payload);
      STATS.with_borrow_mut(|stats| stats.me = stats.me.or_else(current_user));
   }

   async fn command(_tag: u32, _args: String, _place: Place) -> Outcome {
      count();
      let mut top = STATS.with_borrow(|stats| {
         stats
            .together
            .iter()
            .map(|(&user, &ms)| (user, ms))
            .collect::<Vec<_>>()
      });
      top.sort_by_key(|&(_, ms)| std::cmp::Reverse(ms));
      top.truncate(25);
      let users = top.iter().map(|&(user, _)| user).collect::<Vec<_>>();
      let names = stores::names(&users).await;
      let lines = top.iter().enumerate().map(|(at, (user, ms))| {
         let name = names.get(user).cloned().unwrap_or_else(|| user.to_string());
         format!("{}. {name}: {}", at + 1, span(*ms))
      });
      let text = lines.collect::<Vec<_>>().join("\n");
      let text = if text.is_empty() {
         "Nothing counted yet."
      } else {
         &text
      };
      sheet::show("Time in voice together", text, false);
      Outcome::None
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

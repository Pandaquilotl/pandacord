// Original authors: Syncxv (549244932213309442), creations (209830981060788225)
//
// Timezones for Pandacord, a port of Timezones
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/timezones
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
#[path = "../../shared/notes.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod notes;
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   MINUTE,
   Regex,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   act,
   input,
   say,
};
use sunbird::plugin::{
   host::{
      defer,
      now,
      sleep,
   },
   types::Place,
   ui::{
      Decorator,
      Rendered,
      decorate,
      toast,
   },
};
use sunbird_sdk::Decoration;
use time::{
   Date,
   signed,
};

thread_local! {
   /// Minutes ahead of UTC, by user id.
   static ZONES: RefCell<HashMap<u64, i64>> = RefCell::default();
   static TIMES: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

fn clock(minutes: i64) -> String {
   Date::utc(signed(now()) + minutes * signed(MINUTE)).clock()
}

fn label(minutes: i64) -> String {
   let (sign, size) = (if minutes < 0 { '-' } else { '+' }, minutes.abs());
   format!("UTC{sign}{}:{:02}", size / 60, size % 60)
}

/// The minutes in text like "UTC+2", "-5" or "+5:30".
fn parse(text: &str) -> Option<i64> {
   let zone = Regex::new(
      r"^\s*(?:utc|gmt)?\s*(?:([+-])\s*(\d{1,2})(?::?([0-5]\d))?)?\s*$",
      "i",
   );
   let found = zone.first(text).filter(|_| !text.trim().is_empty())?;
   let number = |at| {
      found
         .group(at)
         .and_then(|part| part.parse::<i64>().ok())
         .unwrap_or(0)
   };
   let minutes = number(2) * 60 + number(3);
   if minutes > 14 * 60 {
      return None;
   }
   Some(if found.group(1) == Some("-") {
      -minutes
   } else {
      minutes
   })
}

fn zone(user: u64) -> Option<i64> {
   ZONES.with_borrow(|zones| zones.get(&user).copied())
}

fn redraw(user: u64) {
   TIMES.with_borrow(|times| {
      if let Some(times) = times {
         times.invalidate(Some(user));
      }
   });
}

fn pick(user: u64, minutes: Option<i64>) {
   let fields = ZONES.with_borrow_mut(|zones| {
      match minutes {
         Some(minutes) => zones.insert(user, minutes),
         None => zones.remove(&user),
      };
      base::object(
         zones
            .iter()
            .map(|(user, minutes)| (user.to_string(), minutes.to_string())),
      )
   });
   base::save("zones", &fields);
   redraw(user);
   pages::show(user, blocks(user));
}

fn blocks(user: u64) -> Vec<Block> {
   let set = zone(user);
   let mut blocks = vec![
      say(set.map_or_else(
         || "No time zone set.".to_owned(),
         |minutes| format!("It is {} for them ({}).", clock(minutes), label(minutes)),
      )),
      say("This is a fixed offset, so change it when their clocks change for summer or winter."),
      input("Like UTC+2, -5 or +5:30", move |text| {
         async move {
            match parse(&text) {
               Some(minutes) => pick(user, Some(minutes)),
               None => toast("Write it like UTC+2, -5 or +5:30"),
            }
         }
      }),
   ];
   if set.is_some() {
      let remove = act("Remove time zone", move || async move { pick(user, None) });
      blocks.push(Block::Buttons(vec![remove.danger()]));
   }
   blocks
}

const TIME: u32 = 0;
const PAGE: u32 = 1;

struct Timezones;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Shows people's local time next to their name in chat, once you set their time zone.",
   version: "0.2.0",
   author: "Syncxv, creations",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for Timezones {
   async fn init() -> Result<(), String> {
      let zones = base::saved("zones")
         .into_iter()
         .filter_map(|(user, minutes)| Some((user.parse().ok()?, minutes.integer()?)))
         .collect();
      ZONES.set(zones);
      TIMES.set(Some(decorate(TIME, Decoration::AuthorName.name(), 0)?));
      pages::add(PAGE, "Time Zone")?;
      defer(TIME, 0);
      Ok(())
   }

   fn render(_tag: u32, user: u64) -> Option<Rendered> {
      Some(notes::colored(clock(zone(user)?), Some(0xFF94_9BA4)))
   }

   async fn deferred(_tag: u32, _id: u64) {
      loop {
         let left = MINUTE - now() % MINUTE + 50;
         sleep(u32::try_from(left).expect("a minute fits")).await;
         let users = ZONES.with_borrow(|zones| zones.keys().copied().collect::<Vec<_>>());
         users.into_iter().for_each(redraw);
      }
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user)),
         event => pages::event(tag, &event).await,
      }
   }
}

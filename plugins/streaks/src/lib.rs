// Original authors: Moowi (246128594756173824), thororen (848339671629299742)
//
// Streaks for Pandacord, a port of Streaks
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/streaks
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   DAY,
   pad,
   truthy,
};
use sunbird::plugin::{
   gateway::Payload,
   host::{
      current_user,
      defer,
      now,
      sleep,
   },
   ui::{
      Decorator,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
};

/// Days are numbered, so yesterday is one less.
#[derive(Default)]
struct Streak {
   mine:   Option<i64>,
   theirs: Option<i64>,
   last:   Option<i64>,
   count:  u64,
}

thread_local! {
   static STREAKS: RefCell<HashMap<u64, Streak>> = RefCell::default();
   static FLAMES: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

/// The number Discord gives a DM with one person.
const DM: u64 = 1;

/// Today's number in your own time zone.
fn today() -> i64 {
   let now = now();
   (time::signed(now) + time::offset(now)).div_euclid(time::signed(DAY))
}

fn store() {
   let fields = STREAKS.with_borrow(|streaks| {
      base::object(streaks.iter().map(|(user, streak)| {
         let days = [
            ("mine", streak.mine),
            ("theirs", streak.theirs),
            ("last", streak.last),
         ];
         let fields = days
            .into_iter()
            .filter_map(|(key, day)| Some((key, day?.to_string())))
            .chain([("count", streak.count.to_string())]);
         (user.to_string(), base::object(fields))
      }))
   });
   base::save("streaks", &fields);
}

fn redraw(user: Option<u64>) {
   FLAMES.with_borrow(|flames| {
      if let Some(flames) = flames {
         flames.invalidate(user);
      }
   });
}

/// Counts a message between you and `friend`, and says whether it was the
/// first one of the day from whoever wrote it.
fn count(friend: u64, mine: bool) -> bool {
   let day = today();
   STREAKS.with_borrow_mut(|streaks| {
      let streak = streaks.entry(friend).or_default();
      let wrote = if mine {
         &mut streak.mine
      } else {
         &mut streak.theirs
      };
      if wrote.replace(day) == Some(day) {
         return false;
      }
      if streak.mine == Some(day) && streak.theirs == Some(day) {
         let goes_on = streak.last == Some(day - 1);
         streak.count = if goes_on { streak.count + 1 } else { 1 };
         streak.last = Some(day);
      }
      true
   })
}

/// Who the DM `channel` is with.
async fn partner(channel: u64) -> Option<u64> {
   let query = "SELECT json_extract(CAST(v AS TEXT), '$.recipient_ids[0]') FROM channels WHERE k \
                LIKE ? LIMIT 1";
   let found = stores::rows(query, &[&format!("%:{}", pad(channel))]).await;
   stores::id(found.first()?.first()?)
}

struct Streaks;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Counts the days in a row you and a friend wrote each other, next to their name.",
   version: "0.2.0",
   author: "Moowi, thororen",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for Streaks {
   async fn init() -> Result<(), String> {
      let streaks = base::saved("streaks")
         .into_iter()
         .filter_map(|(user, streak)| {
            let day = |key| streak.get(key).and_then(|day| day.integer());
            Some((user.parse().ok()?, Streak {
               mine:   day("mine"),
               theirs: day("theirs"),
               last:   day("last"),
               count:  base::id(&streak, "count").unwrap_or(0),
            }))
         })
         .collect();
      STREAKS.set(streaks);
      FLAMES.set(Some(decorate(0, Decoration::MemberName.name(), 0)?));
      events::on(0_u32, Event::MessageCreate.name())?;
      defer(0, 0);
      Ok(())
   }

   fn render(_tag: u32, user: u64) -> Option<Rendered> {
      STREAKS.with_borrow(|streaks| {
         let streak = streaks.get(&user)?;
         let lives = streak.count >= 2 && streak.last? >= today() - 1;
         lives.then(|| notes::colored(format!("\u{1f525} {}", streak.count), Some(0xFFF0_B232)))
      })
   }

   // A flame is drawn once and kept, so a new day has to draw them again for
   // one that is over to go.
   async fn deferred(_tag: u32, _id: u64) {
      let mut day = today();
      loop {
         sleep(600_000).await;
         if day != today() {
            day = today();
            redraw(None);
         }
      }
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      let bot = json
         .get("author")
         .is_some_and(|author| truthy(&author, "bot"));
      let (Some(author), Some(channel), Some(me)) =
         (payload.author(), payload.channel(), current_user())
      else {
         return;
      };
      if base::id(&json, "channel_type") != Some(DM) || payload.guild().is_some() || bot {
         return;
      }
      let mine = author == me;
      let friend = if mine {
         partner(channel).await
      } else {
         Some(author)
      };
      if let Some(friend) = friend.filter(|&friend| count(friend, mine)) {
         store();
         redraw(Some(friend));
      }
   }
}

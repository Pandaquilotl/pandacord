// Original authors: zoodogood (921403577539387454), Key (1230319937155760131),
// _.tt (497966466617049089)
//
// IRememberYou for Pandacord, a port of IRememberYou
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/iRememberYou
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
#[path = "../../shared/sheet.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod sheet;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use std::{
   cell::RefCell,
   collections::BTreeMap,
};

use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   commands::Outcome,
   host::{
      defer,
      now,
   },
   types::Place,
};

#[derive(sunbird_sdk::FromJson, sunbird_sdk::ToJson)]
struct Person {
   name:   String,
   friend: bool,
   /// The last day they were a friend or had a DM, like `2026-12-22`.
   seen:   String,
}

/// Friends first, then everyone a DM is open with. Type 1 is a friend, and a
/// DM.
const KNOWN: &str = "SELECT id, max(friend) FROM (SELECT json_extract(CAST(v AS TEXT), '$.id') AS \
                     id, 1 AS friend FROM relationships WHERE json_extract(CAST(v AS TEXT), \
                     '$.type') = 1 UNION ALL SELECT json_extract(CAST(v AS TEXT), \
                     '$.recipient_ids[0]') AS id, 0 AS friend FROM channels WHERE k LIKE \
                     '00000000000000000000:%' AND json_extract(CAST(v AS TEXT), '$.type') = 1) \
                     WHERE id IS NOT NULL GROUP BY id";

thread_local! {
   static PEOPLE: RefCell<BTreeMap<u64, Person>> = const { RefCell::new(BTreeMap::new()) };
}

async fn refresh() {
   let rows = stores::rows(KNOWN, &[]).await;
   let current = rows
      .iter()
      .filter_map(|row| {
         let friend = matches!(row.get(1)?, sunbird::plugin::stores::Cell::Integer(1));
         Some((stores::id(row.first()?)?, friend))
      })
      .collect::<Vec<_>>();
   let ids = current.iter().map(|&(id, _)| id).collect::<Vec<_>>();
   let mut names = stores::usernames(&ids).await;
   let today = time::Date::utc(time::signed(now())).iso_day();
   PEOPLE.with_borrow_mut(|people| {
      // Without friends the cache is not filled yet, and nobody lost all of
      // theirs.
      if current.iter().any(|&(_, friend)| friend) {
         for person in people.values_mut() {
            person.friend = false;
         }
      }
      for (id, friend) in current {
         let known = people.get(&id).map(|person| person.name.clone());
         if let Some(name) = names.remove(&id).or(known) {
            people.insert(id, Person {
               name,
               friend,
               seen: today.clone(),
            });
         }
      }
      let fields = people
         .iter()
         .map(|(id, person)| (id.to_string(), person.to_json()));
      base::save("people", &base::object(fields));
   });
}

struct IRememberYou;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Keeps a list of your friends and DMs on this computer, in case you lose them.",
   version: "0.2.0",
   author: "zoodogood, Key, _.tt",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for IRememberYou {
   async fn init() -> Result<(), String> {
      let people = base::saved("people")
         .into_iter()
         .filter_map(|(id, person)| Some((id.parse().ok()?, Person::from_json(person)?)))
         .collect();
      PEOPLE.set(people);
      defer(0, 0);
      slash::add(
         0_u32,
         "remembered",
         "Shows the people this computer remembers for you",
         Vec::new(),
      )
   }

   async fn deferred(_tag: u32, _id: u64) {
      refresh().await;
   }

   async fn command(_tag: u32, _args: String, _place: Place) -> Outcome {
      refresh().await;
      PEOPLE.with_borrow(|people| {
         let mut all = people.iter().collect::<Vec<_>>();
         all.sort_by_key(|(_, person)| person.name.to_lowercase());
         let part = |title: &str, friend: bool| {
            let lines = all
               .iter()
               .filter(|(_, person)| person.friend == friend)
               .map(|(id, person)| format!("@{} ({id}), last seen {}", person.name, person.seen))
               .collect::<Vec<_>>();
            (!lines.is_empty()).then(|| format!("{title}\n{}", lines.join("\n")))
         };
         let parts = [
            part("Friends", true),
            part("Not friends, or not anymore", false),
         ];
         let text = parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
         let text = if text.is_empty() {
            "Nobody yet."
         } else {
            &text
         };
         sheet::show(&format!("{} people", all.len()), text, false);
      });
      Outcome::None
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      sheet::event(tag, &event);
   }
}

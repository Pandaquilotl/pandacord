// Original authors: mantikafasi (287555395151593473), V (343383572805058560)
//
// ReviewDB for Pandacord, a port of ReviewDB
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/reviewDB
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
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;
#[path = "../../shared/web.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod web;

use base::{
   items,
   truthy,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   Entry,
   say,
   section,
};
use sunbird::plugin::{
   json::Value,
   types::Place,
};

/// ReviewDB's own notices come as reviews of this kind.
const NOTICE: u64 = 3;

fn entry(review: &Value) -> Option<Block> {
   let sender = review.get("sender")?;
   let at = base::id(review, "timestamp").unwrap_or(0) * 1000;
   Some(Block::Entry(Entry {
      avatar: base::text(&sender, "profilePhoto"),
      title: base::text(&sender, "username")?,
      subtitle: time::Date::local(at).day(),
      text: base::text(review, "comment").unwrap_or_default(),
      ..Entry::default()
   }))
}

async fn blocks(user: u64) -> Vec<Block> {
   let url =
      format!("https://manti.vendicated.dev/api/reviewdb/users/{user}/reviews?flags=0&offset=0");
   let Some(answer) = web::json(&url, &[("User-Agent", "phoenix-plugin")]).await else {
      return vec![say("ReviewDB did not answer. Try again later.")];
   };
   if truthy(&answer, "hasOptedOut") {
      return vec![say("They do not want reviews.")];
   }
   let reviews = items(&answer, "reviews");
   let shown = reviews
      .iter()
      .filter(|review| base::id(review, "type") != Some(NOTICE))
      .take(30)
      .filter_map(entry)
      .collect::<Vec<_>>();
   if shown.is_empty() {
      return vec![say("Nobody has reviewed them yet.")];
   }
   let count = base::id(&answer, "reviewCount").unwrap_or(0);
   let head = section(
      format!("{count} reviews"),
      "Anyone can write these. They are opinions, not facts.",
   );
   std::iter::once(head).chain(shown).collect()
}

struct ReviewDb;

#[sunbird_sdk::plugin(
   grants: [http],
   description: "Reads the reviews people left about someone on ReviewDB.",
   version: "0.2.0",
   author: "mantikafasi, V",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ReviewDb {
   async fn init() -> Result<(), String> {
      pages::add(0_u32, "Reviews")
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user).await),
         event => pages::event(tag, &event).await,
      }
   }
}

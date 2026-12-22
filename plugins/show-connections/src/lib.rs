// Original authors: TheKodeToad (706152404072267788)
//
// ShowConnections for Pandacord, a port of ShowConnections
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/showConnections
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;

use base::{
   encode,
   items,
   truthy,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Act,
   Block,
   Entry,
   act,
   say,
};
use sunbird::plugin::{
   json::Value,
   types::Place,
   ui::{
      copy,
      open_url,
      toast,
   },
};

/// Where an account of `kind` lives.
fn link(kind: &str, name: &str, id: &str) -> Option<String> {
   let (name, id) = (encode(name), encode(id));
   Some(match kind {
      "bluesky" => format!("https://bsky.app/profile/{name}"),
      "domain" => format!("https://{name}"),
      "ebay" => format!("https://www.ebay.com/usr/{name}"),
      "github" => format!("https://github.com/{name}"),
      "instagram" => format!("https://www.instagram.com/{name}"),
      "reddit" => format!("https://www.reddit.com/user/{name}"),
      "roblox" => format!("https://www.roblox.com/users/{id}/profile"),
      "spotify" => format!("https://open.spotify.com/user/{id}"),
      "steam" => format!("https://steamcommunity.com/profiles/{id}"),
      "tiktok" => format!("https://www.tiktok.com/@{name}"),
      "twitch" => format!("https://www.twitch.tv/{name}"),
      "twitter" => format!("https://x.com/{name}"),
      "youtube" => format!("https://www.youtube.com/channel/{id}"),
      _ => return None,
   })
}

fn open(url: String) -> Act {
   act("Open", move || {
      let url = url.clone();
      async move {
         if open_url(&url).is_err() {
            toast("Could not open the link");
         }
      }
   })
}

fn entry(account: &Value) -> Option<Block> {
   let (kind, name) = (base::text(account, "type")?, base::text(account, "name")?);
   let id = base::text(account, "id").unwrap_or_default();
   let copied = name.clone();
   let copies = act("Copy", move || {
      copy(&copied);
      async {}
   });
   let verified = if truthy(account, "verified") {
      ", verified"
   } else {
      ""
   };
   Some(Block::Entry(Entry {
      subtitle: format!("{kind}{verified}"),
      actions: link(&kind, &name, &id)
         .map(open)
         .into_iter()
         .chain([copies])
         .collect(),
      title: name,
      ..Entry::default()
   }))
}

async fn blocks(user: u64) -> Vec<Block> {
   let path = format!("/users/{user}/profile?with_mutual_guilds=false");
   let Ok(profile) = discord::read(&path).await else {
      return vec![say("Could not load this profile.")];
   };
   let blocks = items(&profile, "connected_accounts")
      .iter()
      .filter_map(entry)
      .collect::<Vec<_>>();
   if blocks.is_empty() {
      return vec![say("They have not linked any accounts.")];
   }
   blocks
}

struct ShowConnections;

#[sunbird_sdk::plugin(
   grants: [discord_read, http],
   description: "Lists the accounts someone linked to their profile, with links to them.",
   version: "0.2.0",
   author: "TheKodeToad",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ShowConnections {
   async fn init() -> Result<(), String> {
      pages::add(0_u32, "Connections")
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user).await),
         event => pages::event(tag, &event).await,
      }
   }
}

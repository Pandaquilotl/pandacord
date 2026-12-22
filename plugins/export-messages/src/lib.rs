// Original authors: veygax (1119938236245094521), dat_insanity
//
// ExportMessages for Pandacord, a port of ExportMessages
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/exportMessages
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
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;

use std::cell::Cell;

use base::{
   cut,
   items,
   menu_submenu,
   warn,
};
use sunbird::plugin::{
   host::sleep,
   json::Value,
   ui::{
      MenuTarget,
      copy,
      toast,
   },
};

const COUNTS: [usize; 3] = [100, 500, 1000];
/// The most messages Discord hands out at once.
const PAGE: usize = 100;

thread_local! {
   static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn line(message: &Value) -> String {
   let at = base::text(message, "timestamp").unwrap_or_default();
   let author = message
      .get("author")
      .and_then(|author| base::text(&author, "username"));
   let mut parts = Vec::new();
   parts.extend(base::text(message, "content"));
   parts.extend(
      items(message, "attachments")
         .iter()
         .filter_map(|file| base::text(file, "url")),
   );
   match items(message, "embeds").len() {
      0 => {},
      embeds => parts.push(format!("({embeds} embeds)")),
   }
   format!(
      "[{}] {}: {}",
      cut(&at, 19).replace('T', " "),
      author.unwrap_or_default(),
      parts.join(" ")
   )
}

/// The newest `most` messages of `channel` as lines, oldest first.
async fn load(channel: u64, most: usize) -> Result<Vec<String>, u16> {
   let mut lines = Vec::new();
   let mut before = String::new();
   while lines.len() < most {
      let path = format!("/channels/{channel}/messages?limit={PAGE}{before}");
      let page = discord::read(&path).await?.items();
      lines.extend(page.iter().map(line));
      let Some(oldest) = page.last().filter(|_| page.len() == PAGE) else {
         break;
      };
      before = format!("&before={}", base::id(oldest, "id").unwrap_or(0));
      sleep(700).await;
   }
   lines.truncate(most);
   lines.reverse();
   Ok(lines)
}

struct ExportMessages;

#[sunbird_sdk::plugin(
   grants: [discord_read],
   description: "Copies the newest messages of a channel as plain text.",
   version: "0.2.0",
   author: "veygax, dat_insanity",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ExportMessages {
   async fn init() -> Result<(), String> {
      let rows = COUNTS.map(|count| format!("Newest {count}"));
      let rows = rows.each_ref().map(String::as_str);
      menu_submenu(0_u32, MenuTarget::Channel, "Copy Messages", &rows)
   }

   async fn menu_action(_tag: u32, child: Option<u32>, _target: MenuTarget, channel: u64) {
      let Some(&most) = child.and_then(|child| COUNTS.get(child as usize)) else {
         return;
      };
      if BUSY.replace(true) {
         return;
      }
      if most > PAGE {
         toast("Loading the messages...");
      }
      match load(channel, most).await {
         Ok(lines) => {
            copy(&lines.join("\n"));
            toast(&format!("Copied {} messages", lines.len()));
         },
         Err(status) => {
            warn(&format!("Discord answered {status}"));
            toast("Could not read this channel");
         },
      }
      BUSY.set(false);
   }
}

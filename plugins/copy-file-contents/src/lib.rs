// Original authors: Obsidian (683171006717755446), Nuckyz (235834946571337729)
//
// CopyFileContents for Pandacord, a port of CopyFileContents
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/copyFileContents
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
#[path = "../../shared/web.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod web;

use base::{
   Regex,
   choice,
   items,
   message_row,
};
use sunbird::plugin::{
   entities::Message,
   http::Method,
   ui::{
      choose,
      copy,
      toast,
   },
};

/// The most text worth putting on the clipboard, in bytes.
const LIMIT: u64 = 2 << 20;
const TEXT: &str = r"\.(txt|md|log|json|jsonc|js|mjs|ts|tsx|jsx|css|scss|html?|xml|ya?ml|toml|ini|cfg|conf|csv|tsv|py|rs|go|c|h|cpp|hpp|cs|java|kt|lua|rb|php|sh|ps1|bat|sql|diff|patch)$";

struct File {
   name: String,
   url:  String,
}

fn files(message: &Message) -> Vec<File> {
   let text = Regex::new(TEXT, "i");
   items(&message.json(), "attachments")
      .iter()
      .filter_map(|file| {
         let name = base::text(file, "filename")?;
         let kind = base::text(file, "content_type").unwrap_or_default();
         (base::id(file, "size")? <= LIMIT && (kind.starts_with("text/") || text.test(&name)))
            .then_some(File {
               url: base::text(file, "url")?,
               name,
            })
      })
      .collect()
}

struct CopyFileContents;

#[sunbird_sdk::plugin(
   grants: [http],
   description: "Copies the text inside an attached text file.",
   version: "0.2.0",
   author: "Obsidian, Nuckyz",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for CopyFileContents {
   async fn init() -> Result<(), String> {
      message_row(0_u32, "Copy File Contents", true)
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      !files(message).is_empty()
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let found = files(message);
      let pick = if found.len() == 1 {
         Some(0)
      } else {
         let names = found.iter().map(|file| choice(&file.name)).collect();
         choose(Some("Copy which file?".to_owned()), None, names).await
      };
      let Some(file) = pick.and_then(|pick| found.get(pick as usize)) else {
         return;
      };
      match web::ask(Method::Get, &file.url, &[], None).await {
         Some(body) => {
            copy(&String::from_utf8_lossy(&body));
            toast(&format!("Copied {}", file.name));
         },
         None => toast("Could not read the file"),
      }
   }
}

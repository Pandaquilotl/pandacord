// Original authors: Moxxie (712653921692155965), Ethan (721717126523781240)
//
// ReplaceGoogleSearch for Pandacord, a port of ReplaceGoogleSearch
// https://github.com/Vendicated/Vencord/tree/main/src/plugins/replaceGoogleSearch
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

use base::{
   cut,
   encode,
   message_submenu,
};
use sunbird::plugin::{
   entities::Message,
   ui::{
      open_url,
      toast,
   },
};

const ENGINES: [(&str, &str); 8] = [
   ("DuckDuckGo", "https://duckduckgo.com/?q="),
   ("Google", "https://www.google.com/search?q="),
   ("Bing", "https://www.bing.com/search?q="),
   ("Brave", "https://search.brave.com/search?q="),
   ("Startpage", "https://www.startpage.com/do/search?query="),
   ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
   ("YouTube", "https://www.youtube.com/results?search_query="),
   ("GitHub", "https://github.com/search?q="),
];

struct ReplaceGoogleSearch;

#[sunbird_sdk::plugin(
   grants: [http],
   description: "Looks up the text of a message on the search engine you pick.",
   version: "0.2.0",
   author: "Moxxie, Ethan",
   platform: "desktop",
)]
impl Plugin for ReplaceGoogleSearch {
   async fn init() -> Result<(), String> {
      message_submenu(0_u32, "Search Text", true, &ENGINES.map(|(name, _)| name))
   }

   fn action_visible(_tag: u32, message: &Message) -> bool {
      message
         .content()
         .is_some_and(|content| !content.trim().is_empty())
   }

   async fn message_action(_tag: u32, child: Option<u32>, message: &Message) {
      let engine = child.and_then(|child| ENGINES.get(child as usize));
      if let (Some((_, address)), Some(content)) = (engine, message.content())
         && open_url(&format!("{address}{}", encode(cut(content.trim(), 300)))).is_err()
      {
         toast("Could not open the search");
      }
   }
}

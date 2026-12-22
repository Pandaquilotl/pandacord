// Original authors: mochie (1043599230247374869)
//
// CustomUserColors for Pandacord, a port of CustomUserColors
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/customUserColors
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
#[path = "../../shared/stores.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod stores;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   act,
   input,
   say,
};
use sunbird::plugin::{
   types::Place,
   ui::{
      Rendered,
      toast,
   },
};
use sunbird_sdk::Decoration;

const COLOR: u32 = 0;
const PAGE: u32 = 1;

thread_local! {
   /// Colors as #rrggbb, by user.
   static CHOSEN: RefCell<HashMap<u64, String>> = RefCell::default();
}

fn argb(color: &str) -> Option<u32> {
   Some(0xFF00_0000 | u32::from_str_radix(color.strip_prefix('#')?, 16).ok()?)
}

fn pick(user: u64, color: Option<String>) {
   CHOSEN.with_borrow_mut(|chosen| {
      match color {
         Some(color) => chosen.insert(user, color),
         None => chosen.remove(&user),
      };
      let fields = chosen
         .iter()
         .map(|(user, color)| (user.to_string(), color.to_json()));
      base::save("colors", &base::object(fields));
   });
   notes::refresh(COLOR, None);
   show(user);
}

fn show(user: u64) {
   let color = CHOSEN.with_borrow(|chosen| chosen.get(&user).cloned());
   let mut blocks = vec![
      match &color {
         Some(color) => {
            Block::Text {
               title: None,
               text:  format!("Their color is {color}."),
               color: argb(color),
            }
         },
         None => say("They have no color yet."),
      },
      input("A color like #ff8800", move |text| {
         async move {
            let digits = text.trim().trim_start_matches('#').to_lowercase();
            if digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
               pick(user, Some(format!("#{digits}")));
            } else {
               toast("Write six digits from 0 to 9 and a to f, like #ff8800");
            }
         }
      }),
   ];
   if color.is_some() {
      blocks.push(Block::Buttons(vec![
         act("Remove color", move || async move { pick(user, None) }).danger(),
      ]));
   }
   pages::show(user, blocks);
}

struct CustomUserColors;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Gives people a color you choose, for their name and messages.",
   version: "0.2.0",
   author: "mochie",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for CustomUserColors {
   async fn init() -> Result<(), String> {
      let colors = base::saved("colors")
         .into_iter()
         .filter_map(|(user, color)| Some((user.parse().ok()?, color.text()?)))
         .collect();
      CHOSEN.set(colors);
      notes::add(COLOR, Decoration::MessageContent, 0)?;
      pages::add(PAGE, "Color")
   }

   fn render(tag: u32, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(tag: u32, id: u64) {
      let author = stores::message(id)
         .await
         .and_then(|message| message.get("author"));
      let color = author
         .and_then(|author| base::id(&author, "id"))
         .and_then(|author| CHOSEN.with_borrow(|chosen| argb(chosen.get(&author)?)));
      notes::set(
         tag,
         id,
         color.map(|color| {
            Rendered {
               pieces: Vec::new(),
               tint:   Some(color),
            }
         }),
      );
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => show(user),
         event => pages::event(tag, &event).await,
      }
   }
}

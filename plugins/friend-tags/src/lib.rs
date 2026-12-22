// Original authors: Samwich (976176454511509554)
//
// FriendTags for Pandacord, a port of FriendTags
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/friendTags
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
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;

use std::{
   cell::RefCell,
   collections::BTreeMap,
};

use base::cut;
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   act,
   input,
   say,
};
use sunbird::plugin::{
   commands::Outcome,
   types::Place,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::Decoration;

const MARK: u32 = 0;
const PAGE: u32 = 1;
const TAGGED: u32 = 2;
const BLURPLE: u32 = 0xFF58_65F2;

thread_local! {
   static TAGS: RefCell<BTreeMap<u64, Vec<String>>> = const { RefCell::new(BTreeMap::new()) };
   static DECORATOR: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

/// Changes the tags of `user` with `change` and shows the outcome.
fn edit(user: u64, change: impl FnOnce(&mut Vec<String>)) {
   TAGS.with_borrow_mut(|tags| {
      change(tags.entry(user).or_default());
      tags.retain(|_, own| !own.is_empty());
      let fields = tags
         .iter()
         .map(|(user, own)| (user.to_string(), own.to_json()));
      base::save("tags", &base::object(fields));
   });
   DECORATOR.with_borrow(|decorator| {
      if let Some(decorator) = decorator {
         decorator.invalidate(Some(user));
      }
   });
   show(user);
}

fn show(user: u64) {
   let own = TAGS.with_borrow(|tags| tags.get(&user).cloned().unwrap_or_default());
   let mut blocks = vec![
      say(if own.is_empty() {
         "No tags yet. Only you can see them."
      } else {
         "Press a tag to remove it."
      }),
      input("A new tag", move |text| {
         async move {
            let tag = cut(text.trim(), 20).to_owned();
            if !tag.is_empty() {
               edit(user, |own| {
                  if !own.contains(&tag) {
                     own.push(tag);
                  }
               });
            }
         }
      }),
   ];
   if !own.is_empty() {
      let buttons = own.into_iter().map(|tag| {
         act(tag.clone(), move || {
            let tag = tag.clone();
            async move { edit(user, |own| own.retain(|other| *other != tag)) }
         })
      });
      blocks.push(Block::Buttons(buttons.collect()));
   }
   pages::show(user, blocks);
}

struct FriendTags;

#[sunbird_sdk::plugin(
   grants: [],
   description: "Puts tags of your own next to people, and lists who has one with /tagged.",
   version: "0.2.0",
   author: "Samwich",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for FriendTags {
   async fn init() -> Result<(), String> {
      let tags = base::saved("tags")
         .into_iter()
         .filter_map(|(user, own)| {
            let own = own.items().iter().filter_map(|tag| tag.text()).collect();
            Some((user.parse().ok()?, own))
         })
         .collect();
      TAGS.set(tags);
      DECORATOR.set(Some(decorate(MARK, Decoration::MemberName.name(), 0)?));
      pages::add(PAGE, "Tags")?;
      slash::add(
         TAGGED,
         "tagged",
         "Lists the people with one of your tags",
         vec![slash::typed(
            "tag",
            "The tag to look for, or none for all of them",
            false,
         )],
      )
   }

   fn render(_tag: u32, user: u64) -> Option<Rendered> {
      let text = TAGS.with_borrow(|tags| Some(tags.get(&user)?.join(" ")))?;
      Some(Rendered {
         pieces: vec![Piece {
            text,
            color: Some(BLURPLE),
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => show(user),
         event => pages::event(tag, &event).await,
      }
   }

   async fn command(_tag: u32, args: String, _place: Place) -> Outcome {
      let wanted = args.trim().to_lowercase();
      let found = TAGS.with_borrow(|tags| {
         tags
            .iter()
            .filter(|(_, own)| {
               wanted.is_empty() || own.iter().any(|tag| tag.to_lowercase() == wanted)
            })
            .map(|(user, own)| format!("<@{user}>: {}", own.join(", ")))
            .collect::<Vec<_>>()
      });
      Outcome::Reply(if found.is_empty() {
         "Nobody has that tag.".to_owned()
      } else {
         cut(&found.join("\n"), 1900).to_owned()
      })
   }
}

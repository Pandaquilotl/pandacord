// Original authors: creations (209830981060788225)
//
// MessageTranslate for Pandacord, a port of MessageTranslate
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/messageTranslate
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
#[path = "../../shared/web.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod web;

use std::{
   cell::RefCell,
   collections::BTreeSet,
};

use base::{
   Regex,
   encode,
   keep,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use sunbird::plugin::{
   gateway::Payload,
   host::current_user,
   json::Value,
   types::{
      Icon,
      Place,
   },
   ui::{
      Button,
      ButtonStyle,
      Component,
      Node,
      Rendered,
      mount,
      toast,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
   Slot,
};

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "language",
      title = "Translate to",
      description = "A language code, like en, de or es",
      default = "en"
   )]
   language: String,
}

const TOGGLE: u32 = 0;
const LINE: u32 = 1;
const CREATED: u32 = 2;
const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12.900 15.100 10.300 12.500A17 17 0 0 0 14 6h3V4h-7V2H8v2H1v2h11.200A15 15 0 0 1 9 11.400 15 15 0 0 1 6.700 8h-2a18 18 0 0 0 3 4.600L2.600 17.600 4 19l5-5 3.100 3.100zM18.500 10h-2L12 22h2l1.100-3h4.800l1.100 3h2zm-2.600 7 1.600-4.300 1.600 4.300z"/></svg>"#;

thread_local! {
   /// The channels whose new messages get translated.
   static CHANNELS: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
}

async fn translate(content: &str) -> Option<String> {
   let language = Options::load().language;
   let target = match language.trim() {
      "" => "en",
      target => target,
   };
   let url = format!(
      "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&dt=t&tl={}&q={}",
      encode(target),
      encode(content)
   );
   let answer = web::json(&url, &[]).await?.items();
   let source = answer.get(2)?.text()?;
   let text = answer
      .first()?
      .items()
      .iter()
      .filter_map(|part| part.items().first()?.text())
      .collect::<String>();
   (!text.is_empty() && source != target && text.trim() != content.trim())
      .then(|| format!("{text} (from {source})"))
}

struct MessageTranslate;

#[sunbird_sdk::plugin(
   settings: Options, grants: [gateway, http],
   description: "Translates new messages by itself in the channels you turn it on for. Uses Google Translate.",
   version: "0.2.0",
   author: "creations",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for MessageTranslate {
   async fn init() -> Result<(), String> {
      let channels = sunbird::plugin::storage::get("channels")
         .and_then(|json| Value::parse(&json))
         .map_or_else(Vec::new, |channels| channels.items());
      CHANNELS.set(
         channels
            .iter()
            .filter_map(|channel| channel.unsigned())
            .collect(),
      );
      notes::add(LINE, Decoration::MessageContent, 0)?;
      events::on(CREATED, Event::MessageCreate.name())?;
      let button = Node::create(
         TOGGLE,
         &Component::Button(Button {
            label:    "Translate this channel by itself".to_owned(),
            icon:     Some(Icon::Svg(ICON.to_owned())),
            style:    ButtonStyle::Icon,
            active:   false,
            disabled: false,
         }),
      )?;
      keep(mount(Slot::ComposerActions.name(), &button)?);
      keep(button);
      Ok(())
   }

   async fn ui_event(_tag: u32, event: UiEvent, place: Place) {
      let Some(channel) = place.channel.filter(|_| matches!(event, UiEvent::Press)) else {
         return;
      };
      CHANNELS.with_borrow_mut(|channels| {
         let on = !channels.remove(&channel);
         if on {
            channels.insert(channel);
         }
         let ids = channels
            .iter()
            .map(|channel| channel.to_string())
            .collect::<Vec<_>>();
         base::save("channels", &ids.to_json());
         toast(if on {
            "New messages here get translated"
         } else {
            "Messages here stay as they are"
         });
      });
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let on = CHANNELS.with_borrow(|channels| {
         payload
            .channel()
            .is_some_and(|channel| channels.contains(&channel))
      });
      let author = payload.message().and_then(|message| message.author());
      let (Some(id), Some(content), Some(author)) = (payload.id(), payload.content(), author)
      else {
         return;
      };
      if !on || author.bot() || author.id() == current_user() {
         return;
      }
      // A message of only emojis, mentions or links has nothing to translate.
      let words = Regex::new(r"<[^>\s]+>|https?:\/\/\S+", "g").swap(&content, "");
      if Regex::new(r"\p{L}{2}", "u").test(&words)
         && let Some(text) = translate(&content).await
      {
         notes::set(LINE, id, Some(notes::line(text)));
      }
   }

   fn render(tag: u32, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }
}

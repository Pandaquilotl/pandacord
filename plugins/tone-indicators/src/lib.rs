// Original authors: justjxke (852558183087472640)
//
// ToneIndicators for Pandacord, a port of ToneIndicators
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/toneIndicators
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but the only part taken
// from the original is its list of tags.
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

use base::Regex;
use sunbird::plugin::{
   gateway::Payload,
   ui::Rendered,
};
use sunbird_sdk::{
   Decoration,
   Event,
};

const MEANINGS: [(&str, &str); 50] = [
   ("j", "joking"),
   ("hj", "half joking"),
   ("s", "sarcastic"),
   ("sarc", "sarcastic"),
   ("gen", "genuine"),
   ("g", "genuine"),
   ("genq", "genuine question"),
   ("gq", "genuine question"),
   ("srs", "serious"),
   ("nsrs", "not serious"),
   ("pos", "positive"),
   ("pc", "positive"),
   ("neu", "neutral"),
   ("neg", "negative"),
   ("nc", "negative"),
   ("p", "platonic"),
   ("r", "romantic"),
   ("a", "alterous"),
   ("c", "copypasta"),
   ("l", "lyrics"),
   ("ly", "lyrics"),
   ("lh", "light-hearted"),
   ("nm", "not mad"),
   ("lu", "a little upset"),
   ("nbh", "nobody here"),
   ("nay", "not at you"),
   ("ay", "at you"),
   ("nsb", "not subtweeting"),
   ("x", "sexual intent"),
   ("sx", "sexual intent"),
   ("nx", "non-sexual intent"),
   ("nsx", "non-sexual intent"),
   ("rh", "rhetorical question"),
   ("rt", "rhetorical question"),
   ("t", "teasing"),
   ("ij", "inside joke"),
   ("m", "metaphorically"),
   ("li", "literally"),
   ("hyp", "hyperbole"),
   ("ex", "exaggeration"),
   ("f", "fake"),
   ("q", "quote"),
   ("th", "threat"),
   ("cb", "clickbait"),
   ("ref", "reference"),
   ("nf", "not forced"),
   ("nbr", "not being rude"),
   ("ot", "off-topic"),
   ("nj", "not joking"),
   ("naj", "not a joke"),
];

fn show(id: u64, content: &str) {
   let tags = Regex::new(r"(?<=\s)\/([a-z]{1,4})(?=$|[\s.,!?)])", "gi");
   let mut lines = Vec::new();
   for found in tags.find(content) {
      let tag = found.group(1).unwrap_or_default().to_ascii_lowercase();
      if let Some((_, meaning)) = MEANINGS.iter().find(|(name, _)| *name == tag) {
         let line = format!("/{tag}: {meaning}");
         if !lines.contains(&line) {
            lines.push(line);
         }
      }
   }
   notes::set(
      0_u32,
      id,
      (!lines.is_empty()).then(|| notes::line(lines.join(", "))),
   );
}

struct ToneIndicators;

#[sunbird_sdk::plugin(
   grants: [gateway],
   description: "Explains tone tags such as /srs and /j under the messages that use them.",
   version: "0.2.0",
   author: "justjxke",
   platform: "desktop",
)]
impl Plugin for ToneIndicators {
   async fn init() -> Result<(), String> {
      notes::add(0_u32, Decoration::MessageContent, 0)?;
      events::on(0_u32, Event::MessageUpdate.name())
   }

   fn render(tag: u32, id: u64) -> Option<Rendered> {
      notes::render(tag, id)
   }

   async fn deferred(_tag: u32, id: u64) {
      let content = stores::message(id)
         .await
         .and_then(|message| base::text(&message, "content"));
      if let Some(content) = content {
         show(id, &content);
      }
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      if let (Some(id), Some(content)) = (payload.id(), payload.content()) {
         show(id, &content);
      }
   }
}

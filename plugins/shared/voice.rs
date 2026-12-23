//! Who is in which voice channel. Discord says who is in voice already as it
//! starts, and only changes after that.

use std::{
   cell::RefCell,
   collections::HashMap,
};

use sunbird_sdk::Event;

use crate::{
   base::{
      id,
      items,
   },
   events,
   sunbird::plugin::{
      gateway::Payload,
      json::Value,
   },
};

thread_local! {
   static PLACES: RefCell<HashMap<u64, u64>> = RefCell::default();
}

/// Hears of everything that [`left`] reads.
pub fn watch(tag: impl Into<u32>) -> Result<(), String> {
   let tag = tag.into();
   for event in [
      Event::ReadySupplemental,
      Event::GuildCreate,
      Event::VoiceStateUpdate,
   ] {
      events::on(tag, event.name())?;
   }
   Ok(())
}

/// Takes in a payload of [`watch`], and returns the channels someone left.
pub fn left(payload: &Payload) -> Vec<u64> {
   let json = payload.json();
   let name = payload.event();
   let states = if name == Event::VoiceStateUpdate.name() {
      vec![json]
   } else if name == Event::GuildCreate.name() {
      items(&json, "voice_states")
   } else {
      items(&json, "guilds")
         .iter()
         .flat_map(|server| items(server, "voice_states"))
         .collect()
   };
   states.iter().filter_map(take).collect()
}

fn take(state: &Value) -> Option<u64> {
   let user = id(state, "user_id")?;
   let now = id(state, "channel_id");
   let before = PLACES.with_borrow_mut(|places| {
      match now {
         Some(channel) => places.insert(user, channel),
         None => places.remove(&user),
      }
   });
   before.filter(|_| before != now)
}

pub fn place(user: u64) -> Option<u64> {
   PLACES.with_borrow(|places| places.get(&user).copied())
}

pub fn people(channel: u64) -> Vec<u64> {
   PLACES.with_borrow(|places| {
      places
         .iter()
         .filter(|(_, place)| **place == channel)
         .map(|(&user, _)| user)
         .collect()
   })
}

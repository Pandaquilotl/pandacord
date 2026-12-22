// Original authors: mmeta (297075664530440192), prism (390884143749136386)
//
// ScheduledMessages for Pandacord, a port of ScheduledMessages
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/scheduledMessages
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;
#[path = "../../shared/slash.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod slash;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   DAY,
   HOUR,
   MINUTE,
   Regex,
   cut,
};
use sunbird::plugin::{
   commands::{
      CommandOption,
      Invocation,
      OptionKind,
      OptionValue,
      Outcome,
   },
   discord::RequestError,
   discord_write::{
      Write,
      WriteMethod,
      send,
   },
   host::{
      current_user,
      defer,
      now,
      sleep,
   },
   json::Value,
   types::Place,
   ui::notify,
};
use time::Date;

const SCHEDULE: u32 = 0;
const SCHEDULED: u32 = 1;
/// Milliseconds past which the moment is gone, and sending would only confuse.
const LATE: u64 = 5 * MINUTE;

#[derive(sunbird_sdk::FromJson, sunbird_sdk::ToJson)]
struct Entry {
   id:      u64,
   channel: String,
   text:    String,
   at:      u64,
   /// The account that sends it.
   user:    Option<String>,
}

fn load() -> Vec<Entry> {
   sunbird::plugin::storage::get("queue")
      .and_then(|json| Vec::from_json(Value::parse(&json)?))
      .unwrap_or_default()
}

fn save(queue: &[Entry]) {
   let entries = queue.iter().map(ToJson::to_json).collect::<Vec<_>>();
   base::save("queue", &format!("[{}]", entries.join(",")));
}

/// The moment `text` means, like 10m, 2h30m, 1d or 18:30.
fn when(text: &str) -> Option<u64> {
   let now = now();
   if let Some((hour, minute)) = text.split_once(':') {
      let hour = hour.parse::<u8>().ok().filter(|hour| *hour < 24)?;
      let minute = minute.parse::<u8>().ok().filter(|minute| *minute < 60)?;
      let on = |at| {
         let day = Date::local(at);
         Date {
            hour,
            minute,
            second: 0,
            ..day
         }
         .at_local()
      };
      let today = on(now);
      return Some(if today > now { today } else { on(now + DAY) });
   }
   let span = Regex::new(r"^(?:(\d{1,3})d)?(?:(\d{1,4})h)?(?:(\d{1,6})m)?$", "i").first(text)?;
   let part = |at| {
      span
         .group(at)
         .and_then(|digits| digits.parse::<u64>().ok())
         .unwrap_or(0)
   };
   let wait = part(1) * DAY + part(2) * HOUR + part(3) * MINUTE;
   (wait > 0).then_some(now + wait)
}

fn shown(at: u64) -> String {
   format!("<t:{}:f>", at / 1000)
}

fn schedule(time: &str, text: &str, channel: Option<u64>) -> String {
   let time = time.replace(char::is_whitespace, "");
   let Some(at) = when(&time) else {
      return "Write the time like 10m, 2h30m, 1d or 18:30.".to_owned();
   };
   let Some(channel) = channel.filter(|_| !text.trim().is_empty()) else {
      return "Open a channel and give a message to send.".to_owned();
   };
   let mut queue = load();
   let id = queue.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
   queue.push(Entry {
      id,
      channel: channel.to_string(),
      text: text.trim().to_owned(),
      at,
      user: current_user().map(|user| user.to_string()),
   });
   save(&queue);
   format!(
      "Message {id} goes out {}. Use /scheduled to see or cancel it.",
      shown(at)
   )
}

fn cancel(id: i64) -> String {
   let mut queue = load();
   let before = queue.len();
   queue.retain(|entry| u64::try_from(id) != Ok(entry.id));
   if queue.len() == before {
      return format!("There is no message {id}.");
   }
   save(&queue);
   format!("Message {id} is cancelled.")
}

fn list() -> String {
   let lines = load()
      .iter()
      .map(|entry| {
         let text = cut(&entry.text, 80);
         format!(
            "{}. {} in <#{}>: {text}",
            entry.id,
            shown(entry.at),
            entry.channel
         )
      })
      .collect::<Vec<_>>();
   if lines.is_empty() {
      "Nothing is scheduled.".to_owned()
   } else {
      cut(&lines.join("\n"), 1900).to_owned()
   }
}

/// Whether `entry` is done with, sent or not.
async fn deliver(entry: &Entry) -> bool {
   let body = Some(cut(&entry.text, 100));
   let me = current_user().map(|user| user.to_string());
   let other = entry.user.is_some() && entry.user != me;
   if now().saturating_sub(entry.at) > LATE {
      let why = if other {
         "another account was open"
      } else {
         "Discord was closed"
      };
      notify(
         &format!("Not sent: {why} at the scheduled time"),
         body,
         true,
      );
      return true;
   }
   if other {
      return false;
   }
   let answer = send(Write {
      method: WriteMethod::Post,
      path:   format!("/channels/{}/messages", entry.channel),
      body:   Some(base::object([("content", entry.text.to_json())])),
   })
   .await;
   match answer {
      Ok(answer) if (200..300).contains(&answer.status) => {},
      // Discord has made no request of its own yet, so nothing was sent.
      Err(RequestError::NoSessionYet) => return false,
      _ => notify("A scheduled message could not be sent", body, true),
   }
   true
}

struct ScheduledMessages;

#[sunbird_sdk::plugin(
   grants: [discord_write],
   description: "Adds /schedule to send a message later. Discord has to be open at that time.",
   version: "0.2.0",
   author: "mmeta, prism",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for ScheduledMessages {
   async fn init() -> Result<(), String> {
      slash::add(SCHEDULE, "schedule", "Sends a message later", vec![
         slash::typed("time", "Like 10m, 2h30m, 1d or 18:30", true),
         CommandOption {
            max_length: Some(2000),
            ..slash::typed("message", "What to send", true)
         },
      ])?;
      slash::add(
         SCHEDULED,
         "scheduled",
         "Lists your scheduled messages, or cancels one",
         vec![CommandOption {
            kind: OptionKind::Integer,
            ..slash::typed("cancel", "The number of the message to cancel", false)
         }],
      )?;
      defer(0, 0);
      Ok(())
   }

   async fn deferred(_tag: u32, _id: u64) {
      loop {
         let now = now();
         let (due, left) = load()
            .into_iter()
            .partition::<Vec<_>, _>(|entry| entry.at <= now);
         if !due.is_empty() {
            // Taken off first, so a restart halfway never sends one twice.
            save(&left);
         }
         for entry in due {
            if !deliver(&entry).await {
               let mut queue = load();
               queue.push(entry);
               save(&queue);
            }
         }
         sleep(5000).await;
      }
   }

   async fn invoked(tag: u32, invocation: Invocation, place: Place) -> Outcome {
      let mut values = invocation
         .arguments
         .into_iter()
         .map(|argument| argument.value);
      Outcome::Reply(match (tag, values.next(), values.next()) {
         (SCHEDULE, Some(OptionValue::Text(time)), Some(OptionValue::Text(text))) => {
            schedule(&time, &text, place.channel)
         },
         (SCHEDULED, Some(OptionValue::Integer(id)), None) => cancel(id),
         (SCHEDULED, ..) => list(),
         _ => return Outcome::None,
      })
   }
}

// Original authors: V (343383572805058560), GGTyler (143117463788191746),
// Grzesiek11 (368475654662127616), creations (209830981060788225)
//
// BetterTimestamps for Pandacord, which combines ports of SendTimestamps and
// BetterTimeMention https://github.com/Vendicated/Vencord/tree/main/src/plugins/sendTimestamps
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/betterTimeMention
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what both originals' descriptions say, and its pattern for
// time units is adapted from BetterTimeMention's code.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;
#[path = "../../shared/time.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod time;

use base::{
   DAY,
   MINUTE,
   Match,
   Regex,
   keep,
};
use exports::sunbird::plugin::messages_handler::Verdict as SendVerdict;
use sunbird::plugin::{
   host::now,
   messages::hook_send,
   types::Place,
};
use time::Date;

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "backticks",
      title = "Times in backticks",
      description = "Turns `18:30` or `6:30 PM` into that time in your time zone",
      default = true
   )]
   backticks: bool,
   #[setting(
      key = "mentions",
      title = "@time",
      description = "Turns @time 18:30, @time 15:00 UTC+2 and @time 24m into timestamps",
      default = true
   )]
   mentions:  bool,
}

const ZONE: &str = r"(?:utc|gmt)(?:\s*([+-])(\d{1,2})(?::?(\d{2}))?(?!\d))?";
const CLOCK: &str = r"(\d{1,2}):([0-5]\d)(?:\s*(am|pm)(?![a-z]))?";
const SPAN: &str = r"(-?)((?:\d+(?:\.\d+)?\s*(?:seconds?|secs?|s|minutes?|mins?|m|hours?|hrs?|h|days?|d|weeks?|wks?|w)(?![a-z])\s*)+)";

/// The hour on a 24-hour clock and the minute, or `None` when no clock shows
/// that time.
fn clock(hour: Option<&str>, minute: Option<&str>, half: Option<&str>) -> Option<(u8, u8)> {
   let hour = hour?.parse::<u8>().ok()?;
   let minute = minute?.parse::<u8>().ok().filter(|minute| *minute < 60)?;
   let hour = match half {
      Some(half) if (1..=12).contains(&hour) => {
         hour % 12
            + if half.eq_ignore_ascii_case("pm") {
               12
            } else {
               0
            }
      },
      None if hour < 24 => hour,
      _ => return None,
   };
   Some((hour, minute))
}

/// Milliseconds a zone like `UTC+2` is ahead of UTC.
fn ahead(sign: Option<&str>, hours: Option<&str>, minutes: Option<&str>) -> Option<i64> {
   let part = |part: Option<&str>| part.map_or(Some(0), |part| part.parse::<i64>().ok());
   let hours = part(hours).filter(|hours| *hours < 24)?;
   let minutes = part(minutes).filter(|minutes| *minutes < 60)?;
   Some(if sign == Some("-") { -1 } else { 1 } * (hours * 60 + minutes) * 60_000)
}

/// The next time a clock shows `hour:minute`, on the device or `ahead` of UTC.
/// A time that passed less than a minute ago stays today.
fn next((hour, minute): (u8, u8), ahead: Option<i64>) -> String {
   let now = now();
   let on = |at: u64| {
      let day = ahead.map_or_else(
         || Date::local(at),
         |ahead| Date::utc(time::signed(at) + ahead),
      );
      let shown = Date {
         hour,
         minute,
         second: 0,
         ..day
      };
      ahead.map_or_else(
         || shown.at_local(),
         |ahead| time::unsigned(shown.at_utc() - ahead),
      )
   };
   let today = on(now);
   let at = if today + MINUTE <= now {
      on(now + DAY)
   } else {
      today
   };
   format!("<t:{}:t>", at / 1000)
}

fn span(found: &Match) -> Option<String> {
   let text = found.group(2)?;
   let seconds = Regex::new(r"(\d+(?:\.\d+)?)\s*([a-z])[a-z]*", "gi")
      .find(text)
      .iter()
      .filter_map(|part| {
         let unit = match part.group(2)?.to_ascii_lowercase().as_str() {
            "s" => 1.0,
            "m" => 60.0,
            "h" => 3600.0,
            "d" => 86_400.0,
            _ => 604_800.0,
         };
         Some(part.group(1)?.parse::<f64>().ok()? * unit)
      })
      .sum::<f64>();
   #[expect(clippy::cast_possible_truncation, reason = "casts saturate")]
   let seconds = seconds.round() as i64;
   let now = time::signed(now() + 500) / 1000;
   let at = if found.group(1) == Some("-") {
      now.saturating_sub(seconds)
   } else {
      now.saturating_add(seconds)
   };
   Some(format!("<t:{at}:f>{}", &text[text.trim_end().len()..]))
}

fn stamp(text: &str, options: &Options) -> String {
   let mut out = text.to_owned();
   if options.backticks {
      out = Regex::new(r"(?<!`)`(\d{1,2}):(\d{2}) ?(AM|PM)?`(?!`)", "gi").replace(&out, |found| {
         Some(next(
            clock(found.group(1), found.group(2), found.group(3))?,
            None,
         ))
      });
   }
   if options.mentions {
      let mention = |pattern: &str| Regex::new(&format!(r"(?<!\w)@time\s+{pattern}"), "gi");
      out = mention(&format!(r"{CLOCK}(?:\s*({ZONE}))?")).replace(&out, |found| {
         let zone = match found.group(4) {
            Some(_) => Some(ahead(found.group(5), found.group(6), found.group(7))?),
            None => None,
         };
         Some(next(
            clock(found.group(1), found.group(2), found.group(3))?,
            zone,
         ))
      });
      out = mention(&format!(r"{ZONE}\s+{CLOCK}")).replace(&out, |found| {
         let zone = ahead(found.group(1), found.group(2), found.group(3))?;
         Some(next(
            clock(found.group(4), found.group(5), found.group(6))?,
            Some(zone),
         ))
      });
      out = mention(SPAN).replace(&out, span);
   }
   out
}

struct BetterTimestamps;

#[sunbird_sdk::plugin(
   settings: Options, grants: [messages],
   description: "Turns times like `18:30`, @time 15:00 UTC+2 or @time 24m in your messages into timestamps everyone sees in their own time zone.",
   version: "0.2.0",
   author: "V, GGTyler, Grzesiek11, creations",
   platform: "desktop",
)]
impl Plugin for BetterTimestamps {
   async fn init() -> Result<(), String> {
      keep(hook_send(0));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> SendVerdict {
      let stamped = stamp(&text, &Options::load());
      if stamped == text {
         SendVerdict::Keep
      } else {
         SendVerdict::Replace(stamped)
      }
   }
}

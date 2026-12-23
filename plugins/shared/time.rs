//! Dates and clock times as the plugins converted from JavaScript show them.

use crate::sunbird::plugin::host::{
   local_offset,
   now,
};

const DAY: i64 = 86_400_000;
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
   "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A time taken apart, `month` counting from 1 and `weekday` from Sunday as 0.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Date {
   pub year:    i64,
   pub month:   u8,
   pub day:     u8,
   pub hour:    u8,
   pub minute:  u8,
   pub second:  u8,
   pub weekday: u8,
}

fn small(number: i64) -> u8 {
   u8::try_from(number).expect("a part of a date is below 60")
}

impl Date {
   /// `at`, in milliseconds since the Unix epoch, as clocks in UTC show it.
   /// The days follow Howard Hinnant's `civil_from_days`.
   pub fn utc(at: i64) -> Self {
      let days = at.div_euclid(DAY);
      let seconds = at.rem_euclid(DAY) / 1000;
      let shifted = days + 719_468;
      let era = shifted.div_euclid(146_097);
      let of_era = shifted.rem_euclid(146_097);
      let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
      let of_year = of_era - (365 * year + year / 4 - year / 100);
      let month = (5 * of_year + 2) / 153;
      let day = of_year - (153 * month + 2) / 5 + 1;
      let month = if month < 10 { month + 3 } else { month - 9 };
      Self {
         year:    year + era * 400 + i64::from(month <= 2),
         month:   small(month),
         day:     small(day),
         hour:    small(seconds / 3600),
         minute:  small(seconds / 60 % 60),
         second:  small(seconds % 60),
         weekday: small((days + 4).rem_euclid(7)),
      }
   }

   /// `at`, in milliseconds since the Unix epoch, as the device's clock shows
   /// it.
   pub fn local(at: u64) -> Self {
      Self::utc(signed(at) + offset(at))
   }

   /// Milliseconds since the Unix epoch when clocks in UTC show this.
   pub fn at_utc(&self) -> i64 {
      let (year, month) = if self.month <= 2 {
         (self.year - 1, i64::from(self.month) + 9)
      } else {
         (self.year, i64::from(self.month) - 3)
      };
      let era = year.div_euclid(400);
      let of_era = year.rem_euclid(400);
      let of_year = (153 * month + 2) / 5 + i64::from(self.day) - 1;
      let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
      let clock =
         i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second);
      days * DAY + clock * 1000
   }

   /// Milliseconds since the Unix epoch when the device's clock shows this,
   /// read through the offset at that time so a daylight saving change in
   /// between is counted.
   pub fn at_local(&self) -> u64 {
      let wall = self.at_utc();
      let guess = unsigned(wall - offset(unsigned(wall)));
      unsigned(wall - offset(guess))
   }

   /// Like `Tue Dec 22 2026`.
   pub fn day(&self) -> String {
      format!(
         "{} {} {:02} {}",
         DAYS[usize::from(self.weekday)],
         MONTHS[usize::from(self.month) - 1],
         self.day,
         self.year
      )
   }

   /// Like `17:04`.
   pub fn clock(&self) -> String {
      format!("{:02}:{:02}", self.hour, self.minute)
   }

   /// Like `Tue Dec 22 2026 17:04`.
   pub fn full(&self) -> String {
      format!("{} {}", self.day(), self.clock())
   }

   /// Like `2026-12-22`.
   pub fn iso_day(&self) -> String {
      format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
   }
}

pub fn signed(at: u64) -> i64 {
   i64::try_from(at).unwrap_or(i64::MAX)
}

pub fn unsigned(at: i64) -> u64 {
   u64::try_from(at).unwrap_or(0)
}

/// Milliseconds the device's clock is ahead of UTC at `at`.
pub fn offset(at: u64) -> i64 {
   i64::from(local_offset(at).unwrap_or(0)) * 1000
}

/// Milliseconds since the Unix epoch of an ISO 8601 time as Discord writes
/// them, like `2026-12-22T23:00:06.123000+00:00`.
pub fn parse(iso: &str) -> Option<u64> {
   let number = |from: usize, to: usize| iso.get(from..to)?.parse::<u8>().ok();
   let date = Date {
      year:    iso.get(..4)?.parse().ok()?,
      month:   number(5, 7).filter(|month| (1..=12).contains(month))?,
      day:     number(8, 10)?,
      hour:    number(11, 13).unwrap_or(0),
      minute:  number(14, 16).unwrap_or(0),
      second:  number(17, 19).unwrap_or(0),
      weekday: 0,
   };
   let zone = iso
      .get(19..)
      .and_then(|rest| Some((rest, rest.find(['+', '-'])?)))
      .and_then(|(rest, at)| {
         let (hours, minutes) = rest.get(at + 1..)?.split_once(':')?;
         let ahead = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
         Some(if rest[at..].starts_with('-') {
            -ahead
         } else {
            ahead
         })
      })
      .unwrap_or(0);
   u64::try_from(date.at_utc() - zone * 60_000).ok()
}

/// How long `ms` is in its largest whole unit, like `3 days`.
pub fn span(ms: u64) -> String {
   let units = [
      (31_557_600, "year"),
      (2_629_800, "month"),
      (86_400, "day"),
      (3600, "hour"),
      (60, "minute"),
      (1, "second"),
   ];
   let seconds = ms / 1000;
   let (size, name) = units
      .into_iter()
      .find(|(size, _)| seconds >= *size)
      .unwrap_or((1, "second"));
   let whole = seconds / size;
   format!("{whole} {name}{}", if whole == 1 { "" } else { "s" })
}

/// How long ago `at` was, like `3 days ago`.
pub fn ago(at: u64) -> String {
   format!("{} ago", span(now().saturating_sub(at)))
}

// Original authors: sadan (521819891141967883)
//
// UnitConverter for Pandacord, a port of UnitConverter
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/unitConverter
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

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   Regex,
   message_row,
};
use sunbird::plugin::{
   entities::Message,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};
use sunbird_sdk::Decoration;

fn round(value: f64) -> String {
   // Adding zero turns a negative zero into a plain one.
   ((value * 100.0).round() / 100.0 + 0.0).to_string()
}

fn feet(inches: f64) -> String {
   let whole = inches.round();
   if whole >= 12.0 {
      format!("{}ft {}in", (whole / 12.0).floor(), whole % 12.0)
   } else {
      format!("{}in", round(inches))
   }
}

/// What `value` of `unit` comes to in the other system.
fn other(value: f64, unit: &str) -> Option<String> {
   let degree = unit.starts_with('°');
   match unit.trim_start_matches(['°', ' ']) {
      "C" => return Some(format!("{}°F", round(value * 1.8 + 32.0))),
      "c" if degree => return Some(format!("{}°F", round(value * 1.8 + 32.0))),
      "F" => return Some(format!("{}°C", round((value - 32.0) / 1.8))),
      "f" if degree => return Some(format!("{}°C", round((value - 32.0) / 1.8))),
      _ => {},
   }
   match unit {
      "celsius" => return Some(format!("{}°F", round(value * 1.8 + 32.0))),
      "fahrenheit" => return Some(format!("{}°C", round((value - 32.0) / 1.8))),
      "m" | "meter" | "meters" | "metre" | "metres" => return Some(feet(value * 39.37008)),
      "g" | "gram" | "grams" => return Some(format!("{} oz", round(value / 28.34952))),
      _ => {},
   }
   Some(match unit.to_ascii_lowercase().as_str() {
      "km/h" | "kmh" | "kph" => format!("{} mph", round(value / 1.609344)),
      "mph" | "mi/h" => format!("{} km/h", round(value * 1.609344)),
      "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
         format!("{} miles", round(value / 1.609344))
      },
      "mile" | "miles" | "mi" => format!("{} km", round(value * 1.609344)),
      "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => feet(value / 2.54),
      "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
         format!("{}in", round(value / 25.4))
      },
      "ft" | "feet" | "foot" => format!("{} m", round(value * 0.3048)),
      "inch" | "inches" => format!("{} cm", round(value * 2.54)),
      "yard" | "yards" | "yd" => format!("{} m", round(value * 0.9144)),
      "kg" | "kgs" | "kilo" | "kilos" | "kilogram" | "kilograms" => {
         format!("{} lbs", round(value * 2.204623))
      },
      "lb" | "lbs" | "pound" | "pounds" => format!("{} kg", round(value / 2.204623)),
      "oz" | "ounce" | "ounces" => format!("{} g", round(value * 28.34952)),
      "l" | "liter" | "liters" | "litre" | "litres" => {
         format!("{} US gallons", round(value / 3.785412))
      },
      "gal" | "gallon" | "gallons" => format!("{} liters", round(value * 3.785412)),
      _ => return None,
   })
}

fn convert(text: &str) -> Vec<String> {
   let height = Regex::new(
      r#"(?<![\w.])(\d+)(?: ?(?:ft|feet) ?(\d{1,2}) ?in(?:ch(?:es)?)?(?!\w)|' ?(\d{1,2})(?:"|''|(?!\w)))"#,
      "gi",
   );
   let amount = Regex::new(
      r"(?<![\w.]|\d,)(-?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?) ?(°? ?[a-z]+(?:\/h)?)(?![\w/])",
      "gi",
   );
   let mut lines = Vec::new();
   // Heights like 5'11" or 5ft 11in, before their halves are read on their own.
   let rest = height.replace(text, |found| {
      let number = |at| found.group(at).and_then(|part| part.parse::<f64>().ok());
      let inches = number(1)? * 12.0 + number(2).or_else(|| number(3))?;
      lines.push(format!("{} = {} m", found.whole(), round(inches * 0.0254)));
      Some(" ".to_owned())
   });
   for found in amount.find(&rest) {
      if let (Some(number), Some(unit)) = (found.group(1), found.group(2))
         && let Ok(value) = number.replace(',', "").parse()
         && let Some(other) = other(value, unit)
      {
         lines.push(format!("{number} {unit} = {other}"));
      }
   }
   lines
}

#[derive(Clone, Copy, sunbird_sdk::Tag)]
enum Hook {
   Line,
   Convert,
}

thread_local! {
   static SHOWN: RefCell<HashMap<u64, String>> = RefCell::default();
   static LINES: RefCell<Option<Decorator>> = const { RefCell::new(None) };
}

struct UnitConverter;

#[sunbird_sdk::plugin(
   tags: Hook, grants: [],
   description: "Adds Convert Units to the message menu, for metric to imperial and back.",
   version: "0.2.0",
   author: "sadan",
   platform: "desktop",
)]
impl Plugin for UnitConverter {
   async fn init() -> Result<(), String> {
      LINES.set(Some(decorate(
         Hook::Line.into(),
         Decoration::MessageContent.name(),
         0,
      )?));
      message_row(Hook::Convert, "Convert Units", true)
   }

   fn render(_tag: Hook, id: u64) -> Option<Rendered> {
      let text = SHOWN.with_borrow(|shown| shown.get(&id).cloned())?;
      Some(Rendered {
         pieces: vec![Piece {
            text,
            color: None,
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   fn action_visible(_tag: Hook, message: &Message) -> bool {
      message
         .content()
         .is_some_and(|content| !convert(&content).is_empty())
   }

   async fn message_action(_tag: Hook, _child: Option<u32>, message: &Message) {
      let (Some(id), Some(content)) = (message.id(), message.content()) else {
         return;
      };
      SHOWN.with_borrow_mut(|shown| {
         if shown.remove(&id).is_none() {
            shown.insert(id, convert(&content).join("\n"));
         }
      });
      LINES.with_borrow(|lines| {
         if let Some(lines) = lines {
            lines.invalidate(Some(id));
         }
      });
   }
}

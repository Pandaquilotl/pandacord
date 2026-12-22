//! What the plugins converted from JavaScript share. Each includes this file as
//! a module, since the host bindings are generated inside every plugin.

use std::{
   any::Any,
   cell::{
      Cell,
      RefCell,
   },
};

use crate::{
   ToJson,
   sunbird::plugin::{
      host,
      json::Value,
      log::{
         Level,
         write,
      },
      regex::{
         Found,
         Pattern,
         PatternFlags,
         Span,
      },
      storage,
      types::Icon,
      ui::{
         Choice,
         MenuTarget,
         MessageAction,
         add_menu_action,
         add_message_action,
      },
   },
};

const DISCORD_EPOCH: u64 = 1_420_070_400_000;
pub const MINUTE: u64 = 60_000;
pub const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;

thread_local! {
   static KEPT: RefCell<Vec<Box<dyn Any>>> = const { RefCell::new(Vec::new()) };
   static SEED: Cell<u64> = const { Cell::new(0) };
}

/// Holds a registration for as long as the plugin runs, since dropping its
/// handle takes it back.
pub fn keep(handle: impl Any) {
   KEPT.with_borrow_mut(|kept| kept.push(Box::new(handle)));
}

pub fn warn(what: &str) {
   write(Level::Warn, what);
}

pub fn choice(label: &str) -> Choice {
   Choice {
      label:  label.to_owned(),
      icon:   None,
      danger: false,
   }
}

pub fn row(label: &str, icon: Option<&str>, conditional: bool, children: &[&str]) -> MessageAction {
   MessageAction {
      row: Choice {
         icon: icon.map(|name| Icon::Mana(name.to_owned())),
         ..choice(label)
      },
      priority: 0,
      conditional,
      children: children.iter().map(|label| choice(label)).collect(),
   }
}

/// Adds a row to every message's menu, or with `conditional` to those
/// `action_visible` picks.
pub fn message_row(tag: impl Into<u32>, label: &str, conditional: bool) -> Result<(), String> {
   keep(add_message_action(
      tag.into(),
      &row(label, None, conditional, &[]),
   )?);
   Ok(())
}

pub fn message_submenu(
   tag: impl Into<u32>,
   label: &str,
   conditional: bool,
   children: &[&str],
) -> Result<(), String> {
   keep(add_message_action(
      tag.into(),
      &row(label, None, conditional, children),
   )?);
   Ok(())
}

pub fn menu_row(
   tag: impl Into<u32>,
   target: MenuTarget,
   label: &str,
   conditional: bool,
) -> Result<(), String> {
   keep(add_menu_action(
      tag.into(),
      target,
      &row(label, None, conditional, &[]),
   )?);
   Ok(())
}

pub fn menu_submenu(
   tag: impl Into<u32>,
   target: MenuTarget,
   label: &str,
   children: &[&str],
) -> Result<(), String> {
   keep(add_menu_action(
      tag.into(),
      target,
      &row(label, None, false, children),
   )?);
   Ok(())
}

/// Milliseconds since the Unix epoch that `id` was made at.
pub const fn made_at(id: u64) -> u64 {
   (id >> 22) + DISCORD_EPOCH
}

/// The cache pads the ids in its keys to 20 digits.
pub fn pad(id: u64) -> String {
   format!("{id:020}")
}

/// The entries of a setting that takes one id or word per line or between
/// commas.
pub fn list(text: &str) -> impl Iterator<Item = &str> {
   text
      .split(|c: char| c.is_whitespace() || c == ',')
      .filter(|entry| !entry.is_empty())
}

pub fn lists(text: &str, id: u64) -> bool {
   list(text).any(|entry| entry.parse() == Ok(id))
}

/// The lines of a setting that takes one phrase per line.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
   text.lines().map(str::trim).filter(|line| !line.is_empty())
}

/// `text` cut to `length` characters.
pub fn cut(text: &str, length: usize) -> &str {
   text
      .char_indices()
      .nth(length)
      .map_or(text, |(at, _)| &text[..at])
}

/// `text` as one part of a URL, as `encodeURIComponent` does.
pub fn encode(text: &str) -> String {
   let mut out = String::with_capacity(text.len());
   for byte in text.bytes() {
      if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
         out.push(char::from(byte));
      } else {
         out.push_str(&format!("%{byte:02X}"));
      }
   }
   out
}

/// `number` with commas between its thousands.
pub fn grouped(number: u64) -> String {
   let digits = number.to_string();
   let mut out = String::with_capacity(digits.len() + digits.len() / 3);
   for (at, digit) in digits.char_indices() {
      if at > 0 && (digits.len() - at).is_multiple_of(3) {
         out.push(',');
      }
      out.push(digit);
   }
   out
}

/// `count` and `word`, with an s on the word unless there is one.
pub fn count(count: usize, word: &str) -> String {
   format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// A number below `end`. Xorshift from the clock, as nothing here guards a
/// secret.
pub fn random(end: usize) -> usize {
   let mut seed = SEED.get();
   if seed == 0 {
      seed = host::now() | 1;
   }
   seed ^= seed << 13;
   seed ^= seed >> 7;
   seed ^= seed << 17;
   SEED.set(seed);
   usize::try_from((seed >> 8) % end.max(1) as u64).unwrap_or(0)
}

/// The text at `key` of `value`, unless it is missing, null or empty.
pub fn text(value: &Value, key: &str) -> Option<String> {
   value.get(key)?.text().filter(|text| !text.is_empty())
}

pub fn id(value: &Value, key: &str) -> Option<u64> {
   value.get(key)?.unsigned()
}

pub fn truthy(value: &Value, key: &str) -> bool {
   value.get(key).and_then(|value| value.boolean()) == Some(true)
}

/// The entries of the list at `key` of `value`, none when it is missing.
pub fn items(value: &Value, key: &str) -> Vec<Value> {
   value.get(key).map_or_else(Vec::new, |value| value.items())
}

/// The name Discord shows for a user object outside any server.
pub fn name_of(user: &Value) -> Option<String> {
   text(user, "global_name").or_else(|| text(user, "username"))
}

/// A regular expression in JavaScript's syntax, with its flags as letters.
pub struct Regex(Pattern);

impl Regex {
   /// For an expression from a user, which may not parse.
   pub fn parse(source: &str, flags: &str) -> Result<Self, String> {
      let mut set = PatternFlags::empty();
      for flag in flags.chars() {
         set |= match flag {
            'g' => PatternFlags::GLOBAL,
            'i' => PatternFlags::IGNORE_CASE,
            'm' => PatternFlags::MULTILINE,
            's' => PatternFlags::DOT_ALL,
            'u' => PatternFlags::UNICODE,
            other => return Err(format!("unknown flag {other}")),
         };
      }
      Pattern::parse(source, set).map(Self)
   }

   /// For an expression of the plugin's own.
   pub fn new(source: &str, flags: &str) -> Self {
      Self::parse(source, flags)
         .unwrap_or_else(|err| panic!("{source} is no regular expression: {err}"))
   }

   pub fn test(&self, text: &str) -> bool {
      !self.0.find(text).is_empty()
   }

   /// Each match with its groups, or the first one without the `g` flag.
   pub fn find<'text>(&self, text: &'text str) -> Vec<Match<'text>> {
      self
         .0
         .find(text)
         .into_iter()
         .map(|found| Match { text, found })
         .collect()
   }

   pub fn first<'text>(&self, text: &'text str) -> Option<Match<'text>> {
      self.find(text).into_iter().next()
   }

   /// `text` with each match as `with` answers, or as it was where that is
   /// `None`.
   pub fn replace(&self, text: &str, mut with: impl FnMut(&Match) -> Option<String>) -> String {
      let mut out = String::with_capacity(text.len());
      let mut done = 0;
      for found in self.find(text) {
         let at = range(found.found.whole);
         out.push_str(&text[done..at.start]);
         match with(&found) {
            Some(new) => out.push_str(&new),
            None => out.push_str(found.whole()),
         }
         done = at.end;
      }
      out.push_str(&text[done..]);
      out
   }

   /// `text` with each match as `with`, which can name groups like `$1`.
   pub fn swap(&self, text: &str, with: &str) -> String {
      self.0.replace(text, with)
   }
}

const fn range(span: Span) -> std::ops::Range<usize> {
   span.start as usize..span.end as usize
}

pub struct Match<'text> {
   text:  &'text str,
   found: Found,
}

impl<'text> Match<'text> {
   pub fn whole(&self) -> &'text str {
      &self.text[range(self.found.whole)]
   }

   /// Group `at`, the first being 1 as in JavaScript.
   pub fn group(&self, at: usize) -> Option<&'text str> {
      let span = (*self.found.groups.get(at - 1)?)?;
      Some(&self.text[range(span)])
   }

   pub fn before(&self) -> &'text str {
      &self.text[..self.found.whole.start as usize]
   }

   pub fn after(&self) -> &'text str {
      &self.text[self.found.whole.end as usize..]
   }
}

/// `text` with `with` run over the parts between the matches of `kept`, which
/// stay as they are.
pub fn map_between(kept: &Regex, text: &str, mut with: impl FnMut(&str) -> String) -> String {
   let mut out = String::with_capacity(text.len());
   let mut done = 0;
   for found in kept.find(text) {
      let start = found.before().len();
      if start > done {
         out.push_str(&with(&text[done..start]));
      }
      out.push_str(found.whole());
      done = start + found.whole().len();
   }
   if done < text.len() {
      out.push_str(&with(&text[done..]));
   }
   out
}

/// A JSON object of `fields`, each value already JSON.
pub fn object<K: AsRef<str>, V: AsRef<str>>(fields: impl IntoIterator<Item = (K, V)>) -> String {
   let fields = fields
      .into_iter()
      .map(|(key, value)| format!("{}:{}", key.as_ref().to_json(), value.as_ref()))
      .collect::<Vec<_>>();
   format!("{{{}}}", fields.join(","))
}

/// The entries saved in the object at `key` of the plugin's storage.
pub fn saved(key: &str) -> Vec<(String, Value)> {
   storage::get(key)
      .and_then(|json| Value::parse(&json))
      .map_or_else(Vec::new, |value| value.entries())
}

pub fn save(key: &str, json: &str) {
   if let Err(err) = storage::set(key, json) {
      warn(&format!("could not save {key}: {}", err.name()));
   }
}

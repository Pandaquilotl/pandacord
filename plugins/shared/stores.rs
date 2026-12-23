//! Reads of Discord's own cache.

use std::collections::{
   HashMap,
   HashSet,
};

use crate::sunbird::plugin::{
   json::Value,
   stores::{
      Cell,
      find_message,
      sql,
   },
   ui::{
      open_url,
      toast,
   },
};

/// The rows `query` finds, none when the cache can't answer yet.
pub async fn rows(query: &str, arguments: &[&str]) -> Vec<Vec<Cell>> {
   let arguments = arguments
      .iter()
      .map(|&argument| argument.to_owned())
      .collect::<Vec<_>>();
   match sql(query.to_owned(), arguments).await {
      Ok(found) => found.rows,
      Err(err) => {
         crate::base::warn(&err);
         Vec::new()
      },
   }
}

pub fn text(cell: &Cell) -> Option<&str> {
   match cell {
      Cell::Text(text) => Some(text),
      _ => None,
   }
}

pub fn json(cell: &Cell) -> Option<Value> {
   Value::parse(text(cell)?)
}

/// An id the cache holds as a number, as text or as one part of a padded key.
pub fn id(cell: &Cell) -> Option<u64> {
   match cell {
      Cell::Integer(id) => u64::try_from(*id).ok(),
      Cell::Text(id) => id.parse().ok(),
      _ => None,
   }
}

/// What `table` holds at `key`.
pub async fn read(table: &str, key: &str) -> Option<Value> {
   let query = format!("SELECT CAST(v AS TEXT) FROM {table} WHERE k = ?");
   json(rows(&query, &[key]).await.first()?.first()?)
}

pub async fn message(id: u64) -> Option<Value> {
   Some(find_message(id).await?.json())
}

/// The server `channel` is in, `None` for a DM or an unknown channel.
pub async fn server_of(channel: u64) -> Option<u64> {
   let key = format!("%:{}", crate::base::pad(channel));
   let found = rows("SELECT k FROM channels WHERE k LIKE ? LIMIT 1", &[&key]).await;
   let (server, _) = text(found.first()?.first()?)?.split_once(':')?;
   server.parse().ok().filter(|&server| server != 0)
}

/// Goes to message `id` of `channel`.
pub async fn jump(channel: u64, id: u64) {
   let server = server_of(channel).await;
   let place = server.map_or_else(|| "@me".to_owned(), |server| server.to_string());
   if open_url(&format!("discord://-/channels/{place}/{channel}/{id}")).is_err() {
      toast("Could not go there");
   }
}

/// The usernames of `users` that the cache has.
pub async fn usernames(users: &[u64]) -> HashMap<u64, String> {
   names_by("json_extract(CAST(v AS TEXT), '$.username')", users).await
}

/// The names Discord shows for `users`, those that the cache has.
pub async fn names(users: &[u64]) -> HashMap<u64, String> {
   names_by(
      "coalesce(json_extract(CAST(v AS TEXT), '$.global_name'), json_extract(CAST(v AS TEXT), \
       '$.username'))",
      users,
   )
   .await
}

async fn names_by(name: &str, users: &[u64]) -> HashMap<u64, String> {
   if users.is_empty() {
      return HashMap::new();
   }
   let keys = users
      .iter()
      .map(|&user| crate::base::pad(user))
      .collect::<Vec<_>>();
   let query = format!(
      "SELECT json_extract(CAST(v AS TEXT), '$.id'), {name} FROM users WHERE k IN ({})",
      vec!["?"; keys.len()].join(", ")
   );
   let keys = keys.iter().map(String::as_str).collect::<Vec<_>>();
   rows(&query, &keys)
      .await
      .iter()
      .filter_map(|row| Some((id(row.first()?)?, text(row.get(1)?)?.to_owned())))
      .collect()
}

/// The people whose relationship to you is of Discord's kind `kind`.
pub async fn related(kind: u64) -> HashSet<u64> {
   let query = "SELECT json_extract(CAST(v AS TEXT), '$.id') FROM relationships WHERE \
                json_extract(CAST(v AS TEXT), '$.type') = CAST(? AS INTEGER)";
   rows(query, &[&kind.to_string()])
      .await
      .iter()
      .filter_map(|row| id(row.first()?))
      .collect()
}

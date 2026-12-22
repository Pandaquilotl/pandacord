//! Changes made through Discord's API as the signed-in user.

use crate::sunbird::plugin::{
   discord_write::{
      Write,
      WriteMethod,
      send,
   },
   json::Value,
};

/// What `path` answers, JSON's null when it answers nothing, or the status it
/// failed with, 0 without an answer.
pub async fn call(method: WriteMethod, path: &str, body: Option<&str>) -> Result<Value, u16> {
   let write = Write {
      method,
      path: path.to_owned(),
      body: body.map(str::to_owned),
   };
   let answer = send(write).await.map_err(|_| 0_u16)?;
   if !(200..300).contains(&answer.status) {
      return Err(answer.status);
   }
   let body = if answer.body.is_empty() {
      "null"
   } else {
      &answer.body
   };
   Value::parse(body).ok_or(answer.status)
}

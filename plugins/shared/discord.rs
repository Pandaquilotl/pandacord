//! Reads of Discord's API as the signed-in user.

use crate::sunbird::plugin::{
   discord::get,
   json::Value,
};

/// What `path` answers, or the status it failed with, 0 without an answer.
pub async fn read(path: &str) -> Result<Value, u16> {
   let answer = get(path.to_owned()).await.map_err(|_| 0_u16)?;
   if !(200..300).contains(&answer.status) {
      return Err(answer.status);
   }
   Value::parse(&answer.body).ok_or(answer.status)
}

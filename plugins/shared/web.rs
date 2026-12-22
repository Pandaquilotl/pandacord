//! Requests to sites other than Discord.

use crate::sunbird::plugin::{
   http::{
      Method,
      Request,
      fetch,
   },
   json::Value,
};

/// The body `url` answers `method` with, `None` when it fails.
pub async fn ask(
   method: Method,
   url: &str,
   headers: &[(&str, &str)],
   body: Option<Vec<u8>>,
) -> Option<Vec<u8>> {
   let headers = headers
      .iter()
      .map(|&(name, value)| (name.to_owned(), value.to_owned()))
      .collect();
   let request = Request {
      method,
      url: url.to_owned(),
      headers,
      body,
   };
   match fetch(request).await {
      Ok(answer) if (200..300).contains(&answer.status) => Some(answer.body),
      Ok(answer) => {
         crate::base::warn(&format!("a site answered {}", answer.status));
         None
      },
      Err(err) => {
         crate::base::warn(&String::from(err));
         None
      },
   }
}

pub async fn json(url: &str, headers: &[(&str, &str)]) -> Option<Value> {
   let body = ask(Method::Get, url, headers, None).await?;
   Value::parse(str::from_utf8(&body).ok()?)
}

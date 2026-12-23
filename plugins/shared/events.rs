//! Gateway subscriptions that last as long as the plugin.

use crate::{
   base::{
      keep,
      warn,
   },
   sunbird::plugin::gateway::{
      Filter,
      GatewayError,
      subscribe,
   },
};

const ANY: Filter = Filter {
   channel: None,
   guild:   None,
   author:  None,
};

/// Hears each `event`, by its dispatch name. A build without it only costs the
/// plugin what the event was for.
pub fn on(tag: impl Into<u32>, event: &str) -> Result<(), String> {
   match subscribe(tag.into(), event, ANY) {
      Ok(subscription) => keep(subscription),
      Err(GatewayError::NotInThisBuild) => warn(&format!("this Discord has no {event}")),
      Err(err) => return Err(err.into()),
   }
   Ok(())
}

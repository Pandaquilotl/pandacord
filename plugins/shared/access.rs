//! What someone may do in a channel, as Discord works it out.

use crate::{
   base::{
      id,
      items,
   },
   sunbird::plugin::json::Value,
};

pub const ADMIN: u64 = 1 << 3;

/// What `may` leaves once the rules that `counts` picks applied together.
fn apply(may: u64, rules: &[Value], counts: impl Fn(u64) -> bool) -> u64 {
   let rules = rules
      .iter()
      .filter(|rule| id(rule, "id").is_some_and(&counts))
      .collect::<Vec<_>>();
   let all = |key| {
      rules
         .iter()
         .filter_map(|rule| id(rule, key))
         .fold(0, |all, bits| all | bits)
   };
   may & !all("deny") | all("allow")
}

/// What `user` with the roles `held` may do in `channel` of `server`, out of
/// `may`, what they may do in the server.
pub fn within(may: u64, channel: &Value, server: u64, held: &[u64], user: u64) -> u64 {
   let rules = items(channel, "permission_overwrites");
   // Everyone's rules come first, then those of all roles together, then the
   // person's.
   let may = apply(may, &rules, |id| id == server);
   let may = apply(may, &rules, |id| id != server && held.contains(&id));
   apply(may, &rules, |id| id == user)
}

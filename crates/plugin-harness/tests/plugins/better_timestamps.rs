use std::time::{
   SystemTime,
   UNIX_EPOCH,
};

use plugin_harness::{
   App,
   scenario,
};

/// The moment and style of the timestamp `text` goes out as.
fn stamp(app: &App, text: &str) -> (u64, String) {
   let sent = app.send(text).expect("the message goes out");
   let inner = sent
      .strip_prefix("<t:")
      .and_then(|rest| rest.strip_suffix('>'));
   let (at, style) = inner
      .and_then(|inner| inner.split_once(':'))
      .expect("a timestamp");
   (at.parse().expect("a time"), style.to_owned())
}

scenario!(turns_a_span_into_its_moment, |app| {
   let now = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .expect("after 1970")
      .as_secs();
   let (at, style) = stamp(app, "@time 24m");

   assert_eq!(style, "f");
   assert!((now + 1438..=now + 1445).contains(&at), "{at}");
});

scenario!(reads_a_clock_in_a_zone, |app| {
   let (at, style) = stamp(app, "@time 15:00 UTC+2");

   assert_eq!((at % 86_400, style.as_str()), (13 * 3600, "t"));
});

scenario!(reads_a_clock_in_backticks, |app| {
   assert_eq!(stamp(app, "`6:30 PM`").1, "t");
   app.setting("backticks").switch(false);
   assert_eq!(app.send("`6:30 PM`").as_deref(), Some("`6:30 PM`"));
});

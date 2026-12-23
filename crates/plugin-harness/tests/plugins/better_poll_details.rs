use phoenix_runtime::Decoration;
use plugin_harness::{
   Event,
   Message,
   scenario,
};
use serde_json::json;

scenario!(counts_votes_as_they_come, |app| {
   let poll = json!({
      "answers": [
         { "answer_id": 1, "poll_media": { "text": "Yes" } },
         { "answer_id": 2, "poll_media": { "text": "No" } },
      ],
      "results": { "answer_counts": [{ "id": 1, "count": 1 }] },
   });
   app.gateway(Event::MessageCreate, &Message::new(10).with("poll", poll));
   assert_eq!(app.drawn(Decoration::MessageContent, 10), [
      "Yes: 1 (100%)\nNo: 0 (0%)"
   ]);

   app.dispatch(
      "MESSAGE_POLL_VOTE_ADD",
      &json!({
         "message_id": "10", "channel_id": "1", "user_id": "2", "answer_id": 2,
      }),
   );
   assert_eq!(app.drawn(Decoration::MessageContent, 10), [
      "Yes: 1 (50%)\nNo: 1 (50%)"
   ]);
});

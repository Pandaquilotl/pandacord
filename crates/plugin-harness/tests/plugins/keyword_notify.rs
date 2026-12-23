use plugin_harness::{
   Event,
   Message,
   scenario,
};

scenario!(tells_of_a_whole_word, |app| {
   app.setting("keywords").text("panda\nc++");
   app.gateway(
      Event::MessageCreate,
      &Message::new(10).saying("a red Panda!"),
   );
   app.gateway(Event::MessageCreate, &Message::new(11).saying("pandas"));
   app.gateway(
      Event::MessageCreate,
      &Message::new(12).by(app.me()).saying("panda"),
   );
   app.gateway(
      Event::MessageCreate,
      &Message::new(13).saying("I write c++ now"),
   );

   let titles = app
      .banners()
      .into_iter()
      .map(|banner| banner.title)
      .collect::<Vec<_>>();
   assert_eq!(titles, ["someone said \"panda\"", "someone said \"c++\""]);
});

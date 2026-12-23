use phoenix_runtime::Decoration;
use plugin_harness::{
   Message,
   scenario,
};

scenario!(converts_and_takes_it_back, |app| {
   let message = Message::new(10).saying("5'11\" and 10 km at 20°C, 1,000 lbs");
   let row = app.row("Convert Units");
   assert!(row.shown_on(&message));
   assert!(!row.shown_on(&Message::new(11).saying("10 pandas")));
   row.press(&message);

   let lines = [
      "5'11\" = 1.8 m",
      "10 km = 6.21 miles",
      "20 °C = 68°F",
      "1,000 lbs = 453.59 kg",
   ];
   assert_eq!(
      app.drawn(Decoration::MessageContent, 10),
      [lines.join("\n")]
   );
   row.press(&message);
   assert!(app.drawn(Decoration::MessageContent, 10).is_empty());
});

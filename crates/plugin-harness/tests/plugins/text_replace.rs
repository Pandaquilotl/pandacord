use plugin_harness::scenario;

scenario!(replaces_a_literal, |app| {
   app.setting("rules").text("brb=>be right back");

   assert_eq!(app.send("brb in 5").as_deref(), Some("be right back in 5"));
});

scenario!(replaces_by_regex, |app| {
   app.setting("rules").text("/colou?r/gi=>hue");

   assert_eq!(app.send("Color and colour").as_deref(), Some("hue and hue"));
});

scenario!(keeps_a_message_no_rule_matches, |app| {
   app.setting("rules").text("brb=>be right back");

   assert_eq!(app.send("hello").as_deref(), Some("hello"));
});

scenario!(counts_rules_that_do_not_compile, |app| {
   app.setting("rules").text("/(/=>oops\nbrb=>be right back");

   assert_eq!(app.toasts(), ["1 rule(s) are not valid"]);
   assert_eq!(app.send("brb").as_deref(), Some("be right back"));
});

scenario!(leaves_spaces_around_the_arrow_out, |app| {
   app.setting("rules").text("brb => be right back");

   assert_eq!(app.send("brb.").as_deref(), Some("be right back."));
});

scenario!(writes_a_new_line_for_its_escape, |app| {
   app.setting("rules").text(r"sig => -- \nPanda");

   assert_eq!(app.send("sig").as_deref(), Some("-- \nPanda"));
});

scenario!(skips_rules_that_find_nothing_or_leave_nothing, |app| {
   app.setting("rules").text(" => oops\nhello =>");

   assert_eq!(app.toasts(), ["1 rule(s) are not valid"]);
   assert_eq!(app.send("hello").as_deref(), Some("hello"));
});

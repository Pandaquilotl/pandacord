use plugin_harness::scenario;

scenario!(moves_a_code_block_left, |app| {
   assert_eq!(
      app.send("  x\n```rs\n    a\n\n      b\n```").as_deref(),
      Some("  x\n```rs\na\n\n  b\n```")
   );
});

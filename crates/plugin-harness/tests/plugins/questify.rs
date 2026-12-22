use phoenix_runtime::{
   MountSlot,
   Sound,
   Tweak,
};
use plugin_harness::{
   Api,
   App,
   Banner,
   Change,
   Host,
   Method,
   Panel,
   Read,
   scenario,
};
use serde::{
   Deserialize,
   Serialize,
};
use serde_json::{
   Value,
   json,
};

/// What the client gets for its quests, as far as the plugin reads it.
#[derive(Serialize, Deserialize)]
struct Quests {
   quests: Vec<Quest>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Quest {
   id:          String,
   config:      Config,
   user_status: Status,
}

#[derive(Clone, Serialize, Deserialize)]
struct Config {
   messages:       QuestName,
   rewards_config: Rewards,
}

#[derive(Clone, Serialize, Deserialize)]
struct QuestName {
   quest_name: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Rewards {
   rewards: Vec<Reward>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Reward {
   messages: RewardName,
}

#[derive(Clone, Serialize, Deserialize)]
struct RewardName {
   name: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Status {
   completed_at: Option<String>,
   claimed_at:   Option<String>,
}

const DONE: &str = "2026-01-02T03:04:05+00:00";

fn quest(id: &str, name: &str, reward: &str) -> Quest {
   Quest {
      id:          id.to_owned(),
      config:      Config {
         messages:       QuestName {
            quest_name: name.to_owned(),
         },
         rewards_config: Rewards {
            rewards: vec![Reward {
               messages: RewardName {
                  name: reward.to_owned(),
               },
            }],
         },
      },
      user_status: Status::default(),
   }
}

/// The ids of the quests the client is left with.
fn load(app: &App, quests: &[Quest]) -> Vec<String> {
   let answer = Quests {
      quests: quests.to_vec(),
   };
   app.reads::<Quests>(Read::Quests, &answer)
      .quests
      .into_iter()
      .map(|quest| quest.id)
      .collect()
}

scenario!(announces_a_quest_that_is_new_since_the_last_look, |app| {
   let first = quest("1", "Play Chess", "Chess Decoration");
   let second = quest("2", "Watch a Trailer", "700 Orbs");

   load(app, std::slice::from_ref(&first));
   assert_eq!(app.banners(), []);

   load(app, &[first, second]);
   assert_eq!(app.banners(), [Banner {
      title: "New quest".to_owned(),
      body:  "Watch a Trailer: 700 Orbs".to_owned(),
   }]);
});

scenario!(announces_a_quest_once_it_is_ready_to_claim, |app| {
   let mut chess = quest("1", "Play Chess", "Chess Decoration");
   load(app, std::slice::from_ref(&chess));

   chess.user_status.completed_at = Some(DONE.to_owned());
   load(app, std::slice::from_ref(&chess));
   load(app, &[chess]);

   assert_eq!(app.banners(), [Banner {
      title: "Quest ready to claim".to_owned(),
      body:  "Play Chess: Chess Decoration".to_owned(),
   }]);
});

scenario!(leaves_claimed_quests_off_the_page_when_set_to, |app| {
   let open = quest("1", "Play Chess", "Chess Decoration");
   let mut claimed = quest("2", "Watch a Trailer", "700 Orbs");
   claimed.user_status.claimed_at = Some(DONE.to_owned());
   let both = [open, claimed];
   assert_eq!(load(app, &both), ["1", "2"]);

   app.setting("hide").pick("claimed");

   assert_eq!(load(app, &both), ["1"]);
});

/// A quest with everything the plugin reads, ending in year `ends`.
fn full(id: &str, name: &str, reward: u8, task: &str, ends: u16) -> Value {
   json!({
      "id": id,
      "config": {
         "starts_at": "2026-01-01T00:00:00+00:00",
         "expires_at": format!("{ends}-01-01T00:00:00+00:00"),
         "colors": { "primary": "#111111", "secondary": "#222222" },
         "messages": {
            "quest_name": name,
            "game_title": "Some Game",
            "game_publisher": "Some Studio",
         },
         "task_config_v2": {
            "join_operator": "or",
            "tasks": { task: { "type": task, "target": 900 } },
         },
         "rewards_config": {
            "rewards": [{
               "type": reward,
               "messages": { "name": "Prize", "name_with_article": "a Prize" },
            }],
         },
         "share_policy": "not_shareable",
      },
      "user_status": null,
   })
}

const ORBS: u8 = 4;
const COLLECTIBLE: u8 = 3;

fn listed(app: &App, read: Read, quests: &[Value]) -> Vec<Value> {
   let mut answer = app.reads::<Value>(read, &json!({ "quests": quests }));
   serde_json::from_value(answer["quests"].take()).expect("the quests stay a list")
}

fn ids(quests: &[Value]) -> Vec<&str> {
   quests
      .iter()
      .map(|quest| quest["id"].as_str().expect("a quest has an id"))
      .collect()
}

scenario!(hides_quests_by_kind_unless_they_are_under_way, |app| {
   app.setting("hiddenKinds").text("orbs:video, any:console");
   let video = full("1", "Trailer", ORBS, "WATCH_VIDEO", 2999);
   let other_reward = full("2", "Teaser", COLLECTIBLE, "WATCH_VIDEO", 2999);
   let console = full("3", "Race", COLLECTIBLE, "PLAY_ON_XBOX", 2999);
   let mut started = full("4", "Second Trailer", ORBS, "WATCH_VIDEO", 2999);
   started["user_status"] = json!({ "progress": { "WATCH_VIDEO": { "value": 5 } } });

   let left = listed(app, Read::Quests, &[video, other_reward, console, started]);

   assert_eq!(ids(&left), ["2", "4"]);
});

scenario!(keeps_a_quest_with_another_way_to_do_it, |app| {
   app.setting("hiddenKinds").text("any:xbox");
   let mut either = full("1", "Race", ORBS, "PLAY_ON_XBOX", 2999);
   either["config"]["task_config_v2"]["tasks"]["PLAY_ON_DESKTOP"] =
      json!({ "type": "PLAY_ON_DESKTOP", "target": 900 });
   let mut both = either.clone();
   both["id"] = json!("2");
   both["config"]["task_config_v2"]["join_operator"] = json!("and");

   assert_eq!(ids(&listed(app, Read::Quests, &[either, both])), ["1"]);
});

scenario!(hides_quests_by_words_in_the_place_named, |app| {
   app.setting("hiddenTerms")
      .text("name:chess, publisher:nobody");
   let chess = full("1", "Play CHESS", ORBS, "PLAY_ON_DESKTOP", 2999);
   let go = full("2", "Play Go", ORBS, "PLAY_ON_DESKTOP", 2999);

   assert_eq!(ids(&listed(app, Read::Quests, &[chess, go])), ["2"]);
});

scenario!(sorts_by_status_and_then_by_the_end, |app| {
   let late = full("1", "Late", ORBS, "PLAY_ON_DESKTOP", 2999);
   let soon = full("2", "Soon", ORBS, "PLAY_ON_DESKTOP", 2998);
   let over = full("3", "Over", ORBS, "PLAY_ON_DESKTOP", 2020);
   let mut claimed = full("4", "Claimed", ORBS, "PLAY_ON_DESKTOP", 2999);
   claimed["user_status"] = json!({ "claimed_at": DONE });
   let all = [over, claimed, late, soon];

   assert_eq!(ids(&listed(app, Read::Quests, &all)), ["2", "1", "4", "3"]);

   app.setting("order").text("expired, claimed");
   assert_eq!(ids(&listed(app, Read::Quests, &all)), ["3", "4", "2", "1"]);

   app.setting("sort").switch(false);
   assert_eq!(ids(&listed(app, Read::Quests, &all)), ["3", "4", "1", "2"]);
});

scenario!(recolors_and_shares_quests, |app| {
   let quest = [full("1", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999)];

   let dressed = listed(app, Read::Quests, &quest);
   assert_eq!(
      dressed[0]["config"]["colors"],
      json!({ "primary": "#2B5E7F", "secondary": "#2B5E7F" })
   );
   assert_eq!(dressed[0]["config"]["share_policy"], "shareable_everywhere");

   app.setting("unclaimedColor").text("not a color");
   app.setting("shareAll").switch(false);
   assert_eq!(listed(app, Read::Quests, &quest), quest);
});

scenario!(offers_a_mobile_video_on_desktop_when_set_to, |app| {
   let quest = [full("1", "Trailer", ORBS, "WATCH_VIDEO_ON_MOBILE", 2999)];
   let tasks = |quests: &[Value]| quests[0]["config"]["task_config_v2"]["tasks"].clone();
   assert_eq!(tasks(&listed(app, Read::Quests, &quest)), tasks(&quest));

   app.setting("mobileVideo").switch(true);

   assert_eq!(
      tasks(&listed(app, Read::Quests, &quest)),
      json!({
         "WATCH_VIDEO_ON_MOBILE": { "type": "WATCH_VIDEO_ON_MOBILE", "target": 900 },
         "WATCH_VIDEO": { "type": "WATCH_VIDEO", "target": 900 },
      })
   );
});

scenario!(orders_the_claimed_tab_without_hiding_any, |app| {
   app.setting("hide").pick("claimed");
   let claimed = |id: &str, at: &str| {
      let mut quest = full(id, "Claimed", ORBS, "PLAY_ON_DESKTOP", 2999);
      quest["user_status"] = json!({ "claimed_at": at });
      quest
   };
   let both = [
      claimed("1", "2026-01-02T03:04:05+00:00"),
      claimed("2", "2026-03-02T03:04:05+00:00"),
   ];

   assert_eq!(ids(&listed(app, Read::ClaimedQuests, &both)), ["2", "1"]);
});

scenario!(turns_away_the_ads_it_is_set_to, |app| {
   let ad = json!({ "request_id": "1", "quest": { "id": "1" }, "creative": { "type": 1 } });
   let empty = json!({ "request_id": "1", "quest": null, "creative": null });
   let account = Read::QuestAd { placement: 1 };
   let page = Read::QuestAd { placement: 3 };
   assert_eq!(app.reads::<Value>(account, &ad), empty);
   assert_eq!(app.reads::<Value>(page, &ad), ad);

   app.setting("disableAccountPromo").switch(false);
   app.setting("disableBanner").switch(true);

   assert_eq!(app.reads::<Value>(account, &ad), ad);
   assert_eq!(app.reads::<Value>(page, &ad), empty);
});

scenario!(takes_quest_badges_off_profiles_when_set_to, |app| {
   let profile = json!({ "badges": [{ "id": "quest_completed" }, { "id": "staff" }] });
   let read = Read::Profile { user: 5 };
   assert_eq!(app.reads::<Value>(read, &profile), profile);

   app.setting("disableBadges").switch(true);

   assert_eq!(
      app.reads::<Value>(read, &profile),
      json!({ "badges": [{ "id": "staff" }] })
   );
});

scenario!(empties_everything_when_disabled, |app| {
   app.setting("disableEverything").switch(true);

   let quest = full("1", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   assert_eq!(listed(app, Read::Quests, &[quest]), Vec::<Value>::new());
   assert_eq!(app.hidden(), ["dm.quests"]);
});

scenario!(announces_a_quest_the_moment_it_is_finished, |app| {
   let quest = full("1", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   listed(app, Read::Quests, &[quest]);

   app.change(Change::QuestFinished { quest: 1 });
   app.change(Change::QuestFinished { quest: 1 });

   assert_eq!(app.banners(), [Banner {
      title: "Quest ready to claim".to_owned(),
      body:  "Chess: Prize".to_owned(),
   }]);
});

scenario!(stays_quiet_about_the_kinds_it_is_set_to, |app| {
   app.setting("quietTerms").text("chess");
   let first = full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2999);
   let second = full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   listed(app, Read::Quests, std::slice::from_ref(&first));

   assert_eq!(ids(&listed(app, Read::Quests, &[first, second])), [
      "1", "2"
   ]);
   assert_eq!(app.banners(), []);
});

scenario!(ignores_a_quest_from_the_manager, |app| {
   app.setting("hideIgnored").switch(true);
   let both = [
      full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2998),
      full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999),
   ];
   listed(app, Read::Quests, &both);
   let _ = app.command("questify", "");
   let page = app.page();
   assert!(page.texts().contains(&"Go"));
   let ignore = page
      .buttons()
      .iter()
      .position(|label| *label == "Ignore")
      .expect("a quest can be ignored");

   page.press(ignore);

   assert!(!app.page().texts().contains(&"Go"));
   assert_eq!(ids(&listed(app, Read::Quests, &both)), ["2"]);

   // It outlives a restart, and goes once the quest itself is gone.
   app.restart();
   assert_eq!(ids(&listed(app, Read::Quests, &both)), ["2"]);
   listed(app, Read::Quests, &both[1..]);
   assert_eq!(ids(&listed(app, Read::Quests, &both)), ["1", "2"]);
});

scenario!(accepts_a_quest_only_when_asked, |app| {
   let enroll = Api::Other {
      method: Method::Post,
      path:   "/quests/1/enroll".to_owned(),
   };
   app.reply(enroll.clone(), 200);
   let quest = full("1", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   listed(app, Read::Quests, &[quest]);
   assert_eq!(app.requests(), []);

   let _ = app.command("questify", "");
   let page = app.page();
   let accept = page
      .buttons()
      .iter()
      .position(|label| *label == "Enroll")
      .expect("the quest can be enrolled");
   page.press(accept);

   let fetch = Api::Other {
      method: Method::Get,
      path:   "/quests/@me".to_owned(),
   };
   assert_eq!(app.requests(), [fetch, enroll]);
   assert!(!app.page().buttons().contains(&"Enroll"));
});

scenario!(accepts_new_quests_itself_when_set_to, |app| {
   let enroll = |id: u64| {
      Api::Other {
         method: Method::Post,
         path:   format!("/quests/{id}/enroll"),
      }
   };
   app.reply(enroll(1), 429);
   app.setting("autoAccept").switch(true);
   let both = [
      full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2998),
      full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999),
   ];

   listed(app, Read::Quests, &both);

   // Discord said to wait, so the second is not asked for.
   assert_eq!(app.requests(), [enroll(1)]);

   // Nor is either when the client loads its quests again before then.
   listed(app, Read::Quests, &both);
   assert_eq!(app.requests(), [enroll(1)]);
});

scenario!(counts_and_tracks_quests_on_desktop, |app| {
   if matches!(app.host(), Host::Android | Host::Ios) {
      return;
   }
   let mut started = full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2999);
   started["user_status"] = json!({
      "enrolled_at": DONE,
      "progress": { "PLAY_ON_DESKTOP": { "value": 450, "updated_at": DONE } },
   });
   let other = full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   listed(app, Read::Quests, &[started, other]);

   assert_eq!(app.button(MountSlot::ServerList).label(), "Quests\n2");
   assert_eq!(
      app.panel(),
      Some(Panel {
         title:    "Go".to_owned(),
         subtitle: "50% done for a Prize".to_owned(),
      })
   );

   app.button(MountSlot::ServerList).press();
   assert_eq!(app.opened(), ["discord://-/quest-home"]);

   app.change(Change::QuestFinished { quest: 2 });
   assert_eq!(
      app.panel(),
      Some(Panel {
         title:    "Chess".to_owned(),
         subtitle: "Completed for a Prize".to_owned(),
      })
   );
});

scenario!(plays_a_sound_for_each_kind_of_news, |app| {
   if matches!(app.host(), Host::Android | Host::Ios) {
      return;
   }
   let first = full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2999);
   let second = full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   listed(app, Read::Quests, std::slice::from_ref(&first));
   assert_eq!(app.tweaks(), []);

   listed(app, Read::Quests, &[first, second]);
   assert_eq!(app.tweaks(), [Tweak::Sound(Sound::Fanfare, 50)]);

   app.change(Change::QuestFinished { quest: 1 });
   assert_eq!(app.tweaks(), [Tweak::Sound(Sound::Pop, 50)]);
});

scenario!(plays_a_sound_as_it_is_picked, |app| {
   if matches!(app.host(), Host::Android | Host::Ios) {
      return;
   }
   app.setting("excludedSound").pick("bell");
   assert_eq!(app.tweaks(), [Tweak::Sound(Sound::Bell, 50)]);

   app.setting("excludedVolume").number(150.0);
   assert_eq!(app.tweaks(), [Tweak::Sound(Sound::Bell, 100)]);
});

scenario!(opens_the_page_as_it_was_left, |app| {
   if matches!(app.host(), Host::Android | Host::Ios) {
      return;
   }
   let open = || {
      app.button(MountSlot::ServerList).press();
      app.opened().pop().expect("the button opens the page")
   };
   let sort = |to: &str| {
      let change = json!({ "sort_method": to, "previous_sort_method": "most_recent" });
      assert!(app.counts("quest_home_sort_method_changed", &change));
   };
   assert_eq!(open(), "discord://-/quest-home");

   sort("expiring_soon");
   let filters = json!({ "filters": ["task_video", "reward_collectible"] });
   assert!(app.counts("quest_home_filters_changed", &filters));
   app.restart();
   assert_eq!(
      open(),
      "discord://-/quest-home?sort=expiring_soon&filter=reward_collectible,task_video"
   );

   app.setting("rememberFilters").switch(false);
   assert_eq!(open(), "discord://-/quest-home?sort=expiring_soon");

   // The page's default, which its link has no word for.
   sort("suggested");
   assert_eq!(open(), "discord://-/quest-home");
});

scenario!(opens_the_manager_from_the_header_button, |app| {
   let both = [
      full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2998),
      full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999),
   ];
   listed(app, Read::Quests, &both);

   assert_eq!(
      app.button(MountSlot::HeaderActions).label(),
      "Quest Manager (2)"
   );
   app.button(MountSlot::HeaderActions).press();

   let page = app.page();
   assert_eq!(page.title(), "Quest Manager");
   assert!(page.texts().iter().any(|text| text.contains("Go")));
   assert!(page.buttons().contains(&"Enroll"));
   assert!(page.buttons().contains(&"Auto-Complete"));
});

scenario!(hides_claimed_quests_in_the_manager_until_asked, |app| {
   let open = full("1", "Go", ORBS, "PLAY_ON_DESKTOP", 2999);
   let mut claimed = full("2", "Chess", ORBS, "PLAY_ON_DESKTOP", 2999);
   claimed["user_status"] = json!({ "claimed_at": DONE });
   listed(app, Read::Quests, &[open, claimed]);

   let _ = app.command("questify", "");
   let page = app.page();
   assert!(page.texts().iter().any(|text| text.contains("Go")));
   assert!(!page.texts().iter().any(|text| *text == "Chess"));
});

scenario!(auto_completes_a_video_quest_when_asked, |app| {
   let progress = Api::Other {
      method: Method::Post,
      path:   "/quests/1/video-progress".to_owned(),
   };
   let enroll = Api::Other {
      method: Method::Post,
      path:   "/quests/1/enroll".to_owned(),
   };
   app.reply(enroll.clone(), 200);
   app.reply(progress.clone(), 200);
   let mut quest = full("1", "Trailer", ORBS, "WATCH_VIDEO", 2999);
   quest["config"]["task_config_v2"]["tasks"]["WATCH_VIDEO"]["target"] = json!(7);
   listed(app, Read::Quests, &[quest]);

   let _ = app.command("questify", "");
   let page = app.page();
   let auto = page
      .buttons()
      .iter()
      .position(|label| *label == "Auto-Complete")
      .expect("the quest can be auto-completed");
   page.press(auto);

   let fetch = Api::Other {
      method: Method::Get,
      path:   "/quests/@me".to_owned(),
   };
   assert_eq!(app.requests(), [fetch, enroll, progress]);
});

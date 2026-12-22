//! Filters, orders and recolors quests in what Discord answers the client,
//! and announces, counts and lists them in UI of its own.

mod complete;
mod quest;

use std::{
   cell::RefCell,
   collections::VecDeque,
};

use complete::{
   Step,
   job_of,
};
use exports::sunbird::plugin::{
   discord_write_handler::RequestVerdict,
   ui_handler::Event,
};
use quest::{
   Group,
   Order,
   Quest,
   Standing,
   Status,
   field,
   millis,
   span,
   task_name,
   text,
};
use sunbird::plugin::{
   commands::{
      Command,
      Outcome,
      register,
   },
   discord::{
      Endpoint,
      Interceptor,
      Method,
      Pattern,
      Request,
      Response,
      Route,
      get,
   },
   discord_write::{
      Write,
      WriteMethod,
      intercept_requests,
      intercept_responses,
      send,
   },
   entities::Body,
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   host::{
      current_user,
      defer,
      now,
      sleep,
   },
   json::Value,
   log::{
      Level,
      write,
   },
   storage,
   tweaks::{
      Held,
      hide,
      take,
   },
   types::Place,
   ui::{
      Align,
      Badge,
      Button,
      ButtonStyle,
      Component,
      Dialog,
      DialogSize,
      Mounted,
      Node,
      Panel,
      PanelButton,
      PanelProgress,
      Progress,
      Space,
      Stack,
      Text,
      TextStyle,
      Toggle,
      UserPanel,
      add_user_panel,
      copy,
      mount,
      notify,
      open_dialog,
      open_url,
      toast,
   },
};
use sunbird_sdk::{
   Api,
   Slot,
   Sound,
};

const PAGE_URL: &str = "discord://-/quest-home";
/// Discord's number for the Quests page on desktop, where accepting one says
/// it came from.
const QUEST_HOME: u32 = 11;
const MINUTE: u32 = 60_000;
const STATUS_UPDATE: &str = "QUESTS_USER_STATUS_UPDATE";
/// Where the quests page's sort and filters are kept.
const PAGE_KEY: &str = "page";
/// What the quests page's link takes as `sort`. "Suggested" is its default,
/// which has no value there.
const SORTS: [&str; 3] = ["most_recent", "expiring_soon", "recently_enrolled"];
/// What it takes as `filter`.
const FILTERS: [&str; 5] = [
   "reward_virtual_currency",
   "reward_collectible",
   "reward_in_game",
   "task_video",
   "task_play",
];
/// Badges Discord gives for quests and Orbs.
const BADGES: [&str; 2] = ["quest_completed", "orb_profile_badge"];

// Interceptors.
const ON_QUESTS: u32 = 0;
const ON_BADGES: u32 = 1;
const ON_USAGE: u32 = 2;

// Deferred work.
const TICK: u32 = 0;
const EXCLUDED: u32 = 1;
const ACCEPT: u32 = 2;
const COMPLETE: u32 = 3;
const HALT: u32 = 5;

// Nodes and panel buttons. Header and server list keep distinct tags so a
// press on one never lands on the other.
const SERVER_BUTTON: u32 = 1;
const PANEL_OPEN: u32 = 2;
const PANEL_IGNORE: u32 = 3;
const HEADER_BUTTON: u32 = 4;
const PAGE: u32 = 10;
const PAGE_OPEN: u32 = 11;
const PAGE_REFRESH: u32 = 12;
const PAGE_IGNORE_ALL: u32 = 13;
const PAGE_RESET: u32 = 14;
const PAGE_HIDDEN: u32 = 15;
const PAGE_PREV: u32 = 17;
const PAGE_NEXT: u32 = 18;
const PAGE_COMPLETE_ALL: u32 = 19;
const PAGE_STOP_ALL: u32 = 20;
const STILL: u32 = 16;
/// A quest's buttons are `ROWS + index * ROW` and up.
const ROWS: u32 = 100;
const ROW: u32 = 5;
const PAGE_SIZE: usize = 6;
const ENROLL: u32 = 0;
const AUTO: u32 = 1;
const STOP: u32 = 2;
const IGNORE: u32 = 3;
const COPY: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Hide {
   #[choice(value = "none", label = "None")]
   None,
   #[choice(value = "claimed", label = "Claimed quests")]
   Claimed,
   #[choice(value = "all", label = "All quests")]
   All,
}

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Display {
   #[choice(value = "always", label = "Always")]
   Always,
   #[choice(value = "unclaimed", label = "While quests are unclaimed")]
   Unclaimed,
   #[choice(value = "never", label = "Never")]
   Never,
}

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Press {
   #[choice(value = "open-quests", label = "Open Discord's Quests page")]
   OpenQuests,
   #[choice(value = "manage", label = "Open the quest manager")]
   Manage,
   #[choice(value = "nothing", label = "Nothing")]
   Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Gradient {
   #[choice(value = "same", label = "One color")]
   Same,
   #[choice(value = "discord", label = "Into Discord's second color")]
   Discord,
   #[choice(value = "black", label = "Into black")]
   Black,
}

// Here and not beside `Order`, since the settings derive reaches its private
// helpers.
#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
pub enum Sort {
   #[choice(value = "recent-asc", label = "Oldest first")]
   Oldest,
   #[choice(value = "recent-desc", label = "Newest first")]
   Newest,
   #[choice(value = "expiring-asc", label = "Ending soonest first")]
   EndingSoon,
   #[choice(value = "expiring-desc", label = "Ending latest first")]
   EndingLate,
   #[choice(value = "claimed-asc", label = "Claimed longest ago first")]
   ClaimedFirst,
   #[choice(value = "claimed-desc", label = "Claimed most recently first")]
   ClaimedLast,
}

#[derive(Clone, Copy, PartialEq, Eq, sunbird_sdk::Choice)]
enum Alert {
   #[choice(value = "none", label = "None")]
   None,
   #[choice(value = "chime", label = "Chime")]
   Chime,
   #[choice(value = "bell", label = "Bell")]
   Bell,
   #[choice(value = "pop", label = "Pop")]
   Pop,
   #[choice(value = "fanfare", label = "Fanfare")]
   Fanfare,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "disableEverything",
      title = "Disable everything about quests",
      description = "Empties the quests page, promotions included, and hides its row in the DM \
                     list",
      default = false
   )]
   disable_everything: bool,
   #[setting(
      key = "disableAccountPromo",
      title = "Hide promoted quests above the account panel",
      default = true
   )]
   account_promo:      bool,
   #[setting(
      key = "disableBanner",
      title = "Hide the sponsored banner on the quests page",
      default = false
   )]
   banner:             bool,
   #[setting(
      key = "disableBadges",
      title = "Hide the Quest and Orbs badges on profiles",
      default = false
   )]
   badges:             bool,

   #[setting(
      key = "notify",
      title = "Notify about new quests",
      description = "Skips quests that are ignored, hidden or kept quiet below",
      default = true
   )]
   notify_new:       bool,
   #[setting(
      key = "notifyCompleted",
      title = "Notify when a quest is ready to claim",
      default = true
   )]
   notify_completed: bool,
   #[setting(
      key = "notifyExcluded",
      title = "Notify about new quests you can't take",
      description = "Quests Discord lists as excluded for your account",
      default = false
   )]
   notify_excluded:  bool,
   #[setting(
      key = "quietKinds",
      title = "No notifications for these kinds",
      description = "reward:task pairs with commas between, like orbs:video, any:console. \
                     Rewards: orbs, nitro, code, game, collectible, any. Tasks: video, \
                     mobile-video, desktop, stream, playstation, xbox, console, activity, \
                     activity-achievement, game-achievement, any",
      default = ""
   )]
   quiet_kinds:      String,
   #[setting(
      key = "quietTerms",
      title = "No notifications for these words",
      description = "Words with commas between. Start one with name:, game: or publisher: to look \
                     only there",
      default = ""
   )]
   quiet_terms:      String,
   #[setting(
      key = "fetchMinutes",
      title = "Check for new quests every this many minutes",
      description = "From 30 to 720, and 0 to leave it to Discord",
      default = 45.0
   )]
   fetch_minutes:    f64,

   #[setting(
      key = "newSound",
      title = "Sound for new quests",
      description = "Windows only, on a Pandacord build that plays plugin sounds",
      default = Alert::Fanfare
   )]
   new_sound:        Alert,
   #[setting(
      key = "newVolume",
      title = "New quest volume",
      description = "From 0 to 100",
      default = 50.0
   )]
   new_volume:       f64,
   #[setting(
      key = "completedSound",
      title = "Sound for quests ready to claim",
      default = Alert::Pop
   )]
   completed_sound:  Alert,
   #[setting(
      key = "completedVolume",
      title = "Ready to claim volume",
      description = "From 0 to 100",
      default = 50.0
   )]
   completed_volume: f64,
   #[setting(
      key = "excludedSound",
      title = "Sound for new quests you can't take",
      default = Alert::None
   )]
   excluded_sound:   Alert,
   #[setting(
      key = "excludedVolume",
      title = "Can't take volume",
      description = "From 0 to 100",
      default = 50.0
   )]
   excluded_volume:  f64,

   #[setting(
      key = "hide",
      title = "Hide",
      description = "Quests to leave off the quests page",
      default = Hide::None
   )]
   hide:           Hide,
   #[setting(
      key = "hideUnclaimed",
      title = "Hide unclaimed quests",
      default = false
   )]
   hide_unclaimed: bool,
   #[setting(key = "hideIgnored", title = "Hide ignored quests", default = false)]
   hide_ignored:   bool,
   #[setting(key = "hideExpired", title = "Hide expired quests", default = false)]
   hide_expired:   bool,
   #[setting(
      key = "hiddenKinds",
      title = "Hide these kinds",
      description = "reward:task pairs, as for notifications. Quests you have progress in stay",
      default = ""
   )]
   hidden_kinds:   String,
   #[setting(
      key = "hiddenTerms",
      title = "Hide quests with these words",
      description = "Words, as for notifications. Quests you have progress in stay",
      default = ""
   )]
   hidden_terms:   String,

   #[setting(
      key = "sort",
      title = "Sort quests",
      description = "By status, then as picked below. Discord's own Sort by menu still applies on \
                     top",
      default = true
   )]
   sort:             bool,
   #[setting(
      key = "order",
      title = "Status order",
      default = "unclaimed, claimed, ignored, expired"
   )]
   order:            String,
   #[setting(key = "unclaimedSort", title = "Sort unclaimed by", default = Sort::EndingSoon)]
   unclaimed_sort:   Sort,
   #[setting(key = "claimedSort", title = "Sort claimed by", default = Sort::ClaimedLast)]
   claimed_sort:     Sort,
   #[setting(key = "ignoredSort", title = "Sort ignored by", default = Sort::Newest)]
   ignored_sort:     Sort,
   #[setting(key = "expiredSort", title = "Sort expired by", default = Sort::EndingLate)]
   expired_sort:     Sort,
   #[setting(
      key = "rememberSort",
      title = "Remember the quests page's sort",
      description = "Used when Questify opens the page. Read on this device from what the client \
                     reports when you pick one",
      default = true
   )]
   remember_sort:    bool,
   #[setting(
      key = "rememberFilters",
      title = "Remember the quests page's filters",
      description = "Like the sort above",
      default = true
   )]
   remember_filters: bool,

   #[setting(
      key = "unclaimedColor",
      title = "Unclaimed quest color",
      description = "Like #2B5E7F, or empty for the quest's own",
      default = "#2B5E7F"
   )]
   unclaimed_color: String,
   #[setting(
      key = "claimedColor",
      title = "Claimed quest color",
      default = "#5D2B7F"
   )]
   claimed_color:   String,
   #[setting(
      key = "ignoredColor",
      title = "Ignored quest color",
      default = "#7F2B2C"
   )]
   ignored_color:   String,
   #[setting(
      key = "expiredColor",
      title = "Expired quest color",
      default = "#242429"
   )]
   expired_color:   String,
   #[setting(key = "gradient", title = "Quest color gradient", default = Gradient::Same)]
   gradient:        Gradient,

   #[setting(
      key = "button",
      title = "Show a Quests button in the server list",
      description = "Desktop only. /questify and the channel header button open the quest manager \
                     anywhere",
      default = Display::Always
   )]
   button:   Display,
   #[setting(
      key = "count",
      title = "Count unclaimed quests on the button",
      default = true
   )]
   count:    bool,
   #[setting(key = "press", title = "Pressing the button", default = Press::OpenQuests)]
   press:    Press,
   #[setting(
      key = "progress",
      title = "Show quest progress above the account panel",
      description = "A quest ready to claim, or the one you last made progress in. Desktop only",
      default = true
   )]
   progress: bool,

   #[setting(
      key = "shareAll",
      title = "Let every quest be shared",
      description = "Also shows embeds for quests Discord marks as not shareable",
      default = true
   )]
   share_all:    bool,
   #[setting(
      key = "mobileVideo",
      title = "Watch mobile video quests on desktop",
      description = "Offers the video here too, and completes it as a video quest",
      default = false
   )]
   mobile_video: bool,
   #[setting(
      key = "autoAccept",
      title = "Accept new quests automatically",
      description = "Accepts every unclaimed quest that is not hidden or ignored, a few seconds \
                     apart. You still do and claim them yourself. Automating your account is \
                     against Discord's terms",
      default = false
   )]
   auto_accept:  bool,
}

impl Options {
   const fn hides(&self, group: Group) -> bool {
      match group {
         Group::Unclaimed => self.hide_unclaimed,
         Group::Claimed => matches!(self.hide, Hide::Claimed),
         Group::Ignored => self.hide_ignored,
         Group::Expired => self.hide_expired,
      }
   }

   fn order(&self) -> Order {
      Order {
         groups:    Group::order(&self.order),
         unclaimed: self.unclaimed_sort,
         claimed:   self.claimed_sort,
         ignored:   self.ignored_sort,
         expired:   self.expired_sort,
      }
   }

   /// `#RRGGBB` for `group`, `None` to keep the quest's own.
   fn color(&self, group: Group) -> Option<String> {
      let color = match group {
         Group::Unclaimed => &self.unclaimed_color,
         Group::Claimed => &self.claimed_color,
         Group::Ignored => &self.ignored_color,
         Group::Expired => &self.expired_color,
      };
      let digits = color.trim().trim_start_matches('#');
      (digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()))
         .then(|| format!("#{digits}"))
   }

   /// How often to look for quests, `None` when only Discord does.
   fn interval(&self) -> Option<u64> {
      let wanted = self.notify_new
         || self.notify_completed
         || self.notify_excluded
         || self.auto_accept
         || self.button != Display::Never;
      (wanted && !self.disable_everything && self.fetch_minutes > 0.0)
         .then(|| self.fetch_minutes.clamp(30.0, 720.0) as u64 * u64::from(MINUTE))
   }
}

/// Quest ids already announced as new, as ready to claim, and as excluded.
#[derive(Default, sunbird_sdk::FromJson, sunbird_sdk::ToJson)]
struct Known {
   seen:     Vec<String>,
   ready:    Vec<String>,
   #[json(default)]
   excluded: Vec<String>,
}

#[derive(Default, sunbird_sdk::FromJson, sunbird_sdk::ToJson)]
struct Ignored {
   ids: Vec<String>,
}

/// What was last picked on the quests page, in the words its link takes.
#[derive(Default, PartialEq, Eq, sunbird_sdk::FromJson, sunbird_sdk::ToJson)]
struct Picked {
   /// Empty for the page's default.
   #[json(default)]
   sort:    String,
   #[json(default)]
   filters: Vec<String>,
}

struct OpenPage {
   root:        Node,
   rows:        Vec<Node>,
   _mounted:    Mounted,
   /// The quests drawn, which the rows' button tags count into.
   shown:       Vec<String>,
   show_hidden: bool,
   page:        usize,
   status:      String,
}

#[derive(Default)]
struct State {
   /// Whose quests these are, `None` until the first answer.
   user:          Option<u64>,
   quests:        Vec<Quest>,
   ignored:       Vec<String>,
   fetched:       u64,
   blocked_until: u64,
   /// Excluded quests still to be looked up.
   excluded:      VecDeque<String>,
   looking_up:    bool,
   accepting:     bool,
   /// Quests Discord refused, not asked for again until a restart.
   refused:       Vec<String>,
   in_panel:      Option<String>,
}

impl State {
   fn hidden(&self, quest: &Quest, options: &Options, now: u64) -> bool {
      options.hides(quest.group(&self.ignored, now))
         || quest.filtered(&options.hidden_kinds, &options.hidden_terms)
   }

   fn quiet(&self, quest: &Quest, options: &Options, now: u64) -> bool {
      self.ignored.contains(&quest.id)
         || self.hidden(quest, options, now)
         || quest.filtered(&options.quiet_kinds, &options.quiet_terms)
   }

   fn open(&self, options: &Options, now: u64) -> usize {
      self
         .quests
         .iter()
         .filter(|quest| {
            quest.group(&self.ignored, now) == Group::Unclaimed && !self.quiet(quest, options, now)
         })
         .count()
   }
}

#[derive(Default)]
struct Ui {
   hooks:      Vec<Interceptor>,
   badges:     Option<Interceptor>,
   usage:      Option<Interceptor>,
   /// The sound last played, which stops when this goes.
   sound:      Option<Held>,
   status:     Option<Subscription>,
   command:    Option<Command>,
   dm_row:     Option<Held>,
   button:     Option<(Node, Mounted)>,
   header:     Option<(Node, Mounted)>,
   /// The client has no server list to put a button in.
   no_button:  bool,
   /// The client has no channel header to put a button in.
   no_header:  bool,
   panel:      Option<UserPanel>,
   page:       Option<OpenPage>,
   completing: bool,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::default();
   static UI: RefCell<Ui> = RefCell::default();
}

fn warn(what: &str) {
   write(Level::Warn, &format!("questify: {what}"));
}

fn plural(count: usize) -> String {
   format!("{count} quest{}", if count == 1 { "" } else { "s" })
}

fn play(alert: Alert, volume: f64) {
   let sound = match alert {
      Alert::None => return,
      Alert::Chime => Sound::Chime,
      Alert::Bell => Sound::Bell,
      Alert::Pop => Sound::Pop,
      Alert::Fanfare => Sound::Fanfare,
   };
   match take(&sunbird_sdk::sound(sound, volume.clamp(0.0, 100.0) as u8)) {
      Ok(held) => UI.with_borrow_mut(|ui| ui.sound = Some(held)),
      Err(err) => write(Level::Info, &format!("questify: no sound: {}", err.name())),
   }
}

/// One banner for the whole response, since a phone shows only the newest
/// banner and two lines of its body.
fn banner(new: &[(String, String)], ready: &[(String, String)], options: &Options) {
   let title = match (new.len(), ready.len()) {
      (0, 0) => return,
      (1, 0) => "New quest".to_owned(),
      (count, 0) => format!("{count} new quests"),
      (0, 1) => "Quest ready to claim".to_owned(),
      (0, count) => format!("{count} quests ready to claim"),
      (fresh, done) => format!("{fresh} new, {done} ready to claim"),
   };
   let all = new.iter().chain(ready).collect::<Vec<_>>();
   let body = match all.as_slice() {
      [(name, reward)] => format!("{name}: {reward}"),
      many => {
         let names = many
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
         names.join(", ")
      },
   };
   notify(&title, Some(&body), false);
   if ready.is_empty() {
      play(options.new_sound, options.new_volume);
   } else {
      play(options.completed_sound, options.completed_volume);
   }
}

fn known(me: u64) -> Option<Known> {
   storage::get(&format!("known:{me}")).and_then(|json| Known::parse(&json))
}

fn remember(me: u64, known: &Known) {
   if storage::set(&format!("known:{me}"), &known.to_json()).is_err() {
      warn("couldn't save which quests were announced");
   }
}

/// Announces what changed since the last answer, and queues excluded quests
/// that are new for a lookup of their names.
fn announce(state: &mut State, me: u64, excluded: Vec<String>, options: &Options) {
   // An empty list would forget every quest and announce them all next time.
   if state.quests.is_empty() {
      return;
   }
   let stored = known(me);
   let first = stored.is_none();
   let known = stored.unwrap_or_default();
   let now = now();
   let mut current = Known::default();
   let mut new = Vec::new();
   let mut ready = Vec::new();
   for quest in &state.quests {
      let unseen = !known.seen.contains(&quest.id);
      let completed = quest.status.completed.is_some();
      let finished = completed && !known.ready.contains(&quest.id);
      current.seen.push(quest.id.clone());
      if completed {
         current.ready.push(quest.id.clone());
      }
      if quest.status.claimed.is_some() {
         continue;
      }
      let entry = || (quest.name.clone(), quest.rewards());
      if finished {
         // Finishing one is news even about a kind that is kept quiet, as
         // long as the quest itself is not ignored.
         if options.notify_completed && !state.ignored.contains(&quest.id) {
            ready.push(entry());
         }
      } else if unseen && options.notify_new && !state.quiet(quest, options, now) {
         new.push(entry());
      }
   }
   if options.notify_excluded && !first {
      let fresh = excluded
         .iter()
         .filter(|id| !known.excluded.contains(id) && !state.excluded.contains(id))
         .cloned()
         .collect::<Vec<_>>();
      if !fresh.is_empty() {
         state.excluded.extend(fresh);
         defer(EXCLUDED, 0);
      }
   }
   current.excluded = excluded;
   remember(me, &current);
   if !first {
      banner(&new, &ready, options);
   }
}

/// Takes in an answer to `/quests/@me`.
fn ingest(json: &Value, me: u64, options: &Options) {
   let quests = json
      .get("quests")
      .map(|quests| quests.items())
      .unwrap_or_default()
      .iter()
      .filter_map(Quest::read)
      .collect::<Vec<_>>();
   let excluded = json
      .get("excluded_quests")
      .map(|quests| quests.items())
      .unwrap_or_default()
      .iter()
      .filter_map(|quest| text(quest, &["id"]))
      .collect::<Vec<_>>();
   let blocked = text(json, &["quest_enrollment_blocked_until"]).and_then(|stamp| millis(&stamp));

   STATE.with_borrow_mut(|state| {
      if state.user != Some(me) {
         *state = State {
            user: Some(me),
            ignored: stored_ignored(me),
            accepting: state.accepting,
            looking_up: state.looking_up,
            ..State::default()
         };
      }
      state.fetched = now();
      // The list does not know of a wait an accept was answered with.
      state.blocked_until = state.blocked_until.max(blocked.unwrap_or(0));
      state.quests = quests;
      if !state.quests.is_empty() {
         let before = state.ignored.len();
         let quests = &state.quests;
         state
            .ignored
            .retain(|id| excluded.contains(id) || quests.iter().any(|quest| quest.id == *id));
         if state.ignored.len() != before {
            save_ignored(me, &state.ignored);
         }
      }
      announce(state, me, excluded, options);
   });
   if options.auto_accept {
      defer(ACCEPT, 0);
   }
}

fn stored_ignored(me: u64) -> Vec<String> {
   storage::get(&format!("ignored:{me}"))
      .and_then(|json| Ignored::parse(&json))
      .unwrap_or_default()
      .ids
}

fn save_ignored(me: u64, ids: &[String]) {
   let ignored = Ignored { ids: ids.to_vec() };
   if storage::set(&format!("ignored:{me}"), &ignored.to_json()).is_err() {
      warn("couldn't save the ignored quests");
   }
}

fn change_ignored(change: impl FnOnce(&mut Vec<String>)) {
   STATE.with_borrow_mut(|state| {
      change(&mut state.ignored);
      if let Some(me) = state.user {
         save_ignored(me, &state.ignored);
      }
   });
   redraw(&Options::load());
}

fn toggle_ignored(id: &str) {
   let ignoring = STATE.with_borrow(|state| !state.ignored.iter().any(|known| known == id));
   change_ignored(|ignored| {
      if let Some(at) = ignored.iter().position(|known| known == id) {
         ignored.remove(at);
      } else {
         ignored.push(id.to_owned());
      }
   });
   if ignoring {
      defer(HALT, id.parse().unwrap_or(0));
   }
}

fn ignore_all() {
   let (options, now) = (Options::load(), now());
   let open = STATE.with_borrow(|state| {
      state
         .quests
         .iter()
         .filter(|quest| {
            quest.group(&state.ignored, now) == Group::Unclaimed
               && !state.hidden(quest, &options, now)
         })
         .map(|quest| quest.id.clone())
         .collect::<Vec<_>>()
   });
   let count = open.len();
   change_ignored(|ignored| ignored.extend(open));
   toast(&format!("Ignored {}", plural(count)));
}

/// `quest` as the client gets it: recolored, shareable, and with its mobile
/// video offered on desktop.
fn dress(quest: &Value, group: Group, options: &Options) {
   let Some(config) = quest.get("config") else {
      return;
   };
   if let Some(color) = options.color(group) {
      let second = match options.gradient {
         Gradient::Same => Some(color.clone()),
         Gradient::Black => Some("#000000".to_owned()),
         Gradient::Discord => None,
      };
      let colors = config
         .get("colors")
         .filter(|colors| colors.kind() == sunbird::plugin::json::Kind::Object);
      if let Some(colors) = colors {
         colors.set("primary", &format!("\"{color}\""));
         if let Some(second) = second {
            colors.set("secondary", &format!("\"{second}\""));
         }
      }
   }
   if options.share_all && config.get("share_policy").is_some() {
      config.set("share_policy", "\"shareable_everywhere\"");
   }
   if options.mobile_video
      && let Some(tasks) = field(&config, &["task_config_v2", "tasks"])
      && tasks.get("WATCH_VIDEO").is_none()
      && let Some(mobile) = tasks.get("WATCH_VIDEO_ON_MOBILE")
      && let Some(desktop) = Value::parse(&mobile.to_text())
   {
      desktop.set("type", "\"WATCH_VIDEO\"");
      tasks.set("WATCH_VIDEO", &desktop.to_text());
   }
}

/// Filters, orders and recolors the `quests` of `json`. The Claimed tab's own
/// list is only ordered and recolored, since it was asked for.
fn arrange(json: &Value, claimed_tab: bool, options: &Options) {
   let Some(list) = json.get("quests") else {
      return;
   };
   if options.disable_everything || (options.hide == Hide::All && !claimed_tab) {
      json.set("quests", "[]");
      return;
   }
   let now = now();
   let (raw, quests): (Vec<Value>, Vec<Quest>) = list
      .items()
      .into_iter()
      .filter_map(|value| Quest::read(&value).map(|quest| (value, quest)))
      .unzip();
   let kept = STATE.with_borrow(|state| {
      let order = if options.sort {
         options.order().of(&quests, &state.ignored, now)
      } else {
         (0..quests.len()).collect()
      };
      order
         .into_iter()
         .filter(|&at| claimed_tab || !state.hidden(&quests[at], options, now))
         .map(|at| {
            let group = if claimed_tab {
               Group::Claimed
            } else {
               quests[at].group(&state.ignored, now)
            };
            dress(&raw[at], group, options);
            raw[at].to_text()
         })
         .collect::<Vec<_>>()
   });
   json.set("quests", &format!("[{}]", kept.join(",")));
}

/// Whether an ad is only about quests that are hidden.
fn advertises_hidden(decision: &Value, options: &Options) -> bool {
   let now = now();
   STATE.with_borrow(|state| {
      let hidden = |id: &str| {
         state
            .quests
            .iter()
            .any(|quest| quest.id == id && state.hidden(quest, options, now))
      };
      if text(decision, &["quest", "id"]).is_some_and(|id| hidden(&id)) {
         return true;
      }
      let advertised = field(decision, &["creative", "creative_content", "quest_ids"])
         .map(|ids| ids.items())
         .unwrap_or_default()
         .iter()
         .filter_map(Value::text)
         .collect::<Vec<_>>();
      !advertised.is_empty() && advertised.iter().all(|id| hidden(id))
   })
}

/// Empties an ad decision the settings turn away. `placement` is where the
/// client asked to draw it: 1 and 2 at the account, 3 and 4 on the quests page.
fn screen(json: &Value, placement: Option<&str>, options: &Options) {
   let blocked = options.disable_everything
      || match placement {
         Some("1" | "2") => options.account_promo,
         Some("3" | "4") => options.banner,
         _ => false,
      };
   if let Some(decisions) = json.get("decisions") {
      let kept = decisions
         .items()
         .iter()
         .filter(|decision| !blocked && !advertises_hidden(decision, options))
         .map(Value::to_text)
         .collect::<Vec<_>>();
      json.set("decisions", &format!("[{}]", kept.join(",")));
   } else if blocked || advertises_hidden(json, options) {
      for key in ["quest", "creative", "ad_identifiers", "ad_context"] {
         if json.get(key).is_some() {
            json.set(key, "null");
         }
      }
   }
}

fn strip_badges(json: &Value) {
   let Some(badges) = json.get("badges") else {
      return;
   };
   let badges = badges.items();
   let kept = badges
      .iter()
      .filter(|badge| text(badge, &["id"]).is_none_or(|id| !BADGES.contains(&id.as_str())))
      .map(Value::to_text)
      .collect::<Vec<_>>();
   if kept.len() != badges.len() {
      json.set("badges", &format!("[{}]", kept.join(",")));
   }
}

async fn fetch() -> Result<(), String> {
   let me = current_user().ok_or("not signed in yet")?;
   // Set before the answer, so a failure waits out the interval too.
   STATE.with_borrow_mut(|state| state.fetched = now());
   let answer = get("/quests/@me".to_owned())
      .await
      .map_err(|err| err.name().to_owned())?;
   if !(200..300).contains(&answer.status) {
      return Err(format!("Discord answered {}", answer.status));
   }
   let json = Value::parse(&answer.body).ok_or("Discord's answer is not JSON")?;
   if current_user() != Some(me) {
      return Err("the account changed".to_owned());
   }
   let options = Options::load();
   ingest(&json, me, &options);
   redraw(&options);
   Ok(())
}

/// Names the excluded quests queued by [`announce`], one request a second.
async fn look_up_excluded() {
   if STATE.with_borrow_mut(|state| std::mem::replace(&mut state.looking_up, true)) {
      return;
   }
   let mut found = Vec::new();
   while let Some(id) = STATE.with_borrow_mut(|state| state.excluded.pop_front()) {
      if let Ok(answer) = get(format!("/quests/{id}")).await
         && answer.status == 200
         && let Some(config) = Value::parse(&answer.body)
      {
         let quest = Quest::from_config(id, &config);
         let (options, now) = (Options::load(), now());
         if STATE.with_borrow(|state| !state.quiet(&quest, &options, now)) {
            found.push(quest.name);
         }
      }
      sleep(1000).await;
   }
   STATE.with_borrow_mut(|state| state.looking_up = false);
   let title = match found.len() {
      0 => return,
      1 => "New quest you can't take".to_owned(),
      count => format!("{count} new quests you can't take"),
   };
   notify(&title, Some(&found.join(", ")), false);
   let options = Options::load();
   play(options.excluded_sound, options.excluded_volume);
}

enum Accepted {
   Done,
   /// Discord wants no more for now.
   Wait,
   Refused,
}

async fn accept(id: &str) -> Accepted {
   let user = STATE.with_borrow(|state| state.user);
   let answer = send(Write {
      method: WriteMethod::Post,
      path:   format!("/quests/{id}/enroll"),
      body:   Some(format!("{{\"location\":{QUEST_HOME}}}")),
   })
   .await;
   let answer = match answer {
      Ok(answer) => answer,
      Err(err) => {
         warn(&format!("accepting a quest: {}", err.name()));
         return Accepted::Refused;
      },
   };
   if answer.status == 429 {
      let wait = Value::parse(&answer.body)
         .and_then(|json| json.get("retry_after"))
         .and_then(|wait| wait.number())
         .unwrap_or(60.0);
      STATE.with_borrow_mut(|state| {
         state.blocked_until = now() + (wait.max(1.0) * 1000.0) as u64;
      });
      return Accepted::Wait;
   }
   if !(200..300).contains(&answer.status) {
      warn(&format!(
         "accepting a quest: Discord answered {}",
         answer.status
      ));
      return Accepted::Refused;
   }
   STATE.with_borrow_mut(|state| {
      if state.user == user
         && let Some(quest) = state.quests.iter_mut().find(|quest| quest.id == id)
      {
         let status = Value::parse(&answer.body).map(|json| Status::read(&json));
         quest.status = status.unwrap_or_default();
         quest.status.enrolled.get_or_insert_with(now);
      }
   });
   redraw(&Options::load());
   Accepted::Done
}

fn acceptable(quest: &Quest, ignored: &[String], now: u64) -> bool {
   quest.status.enrolled.is_none()
      && quest.status.completed.is_none()
      && !quest.tasks.is_empty()
      && quest.group(ignored, now) == Group::Unclaimed
}

/// Accepts the quests the settings let through, and stops at the first sign
/// that Discord wants it to.
async fn accept_new() {
   if STATE.with_borrow_mut(|state| std::mem::replace(&mut state.accepting, true)) {
      return;
   }
   loop {
      let (options, now) = (Options::load(), now());
      let next = STATE.with_borrow(|state| {
         if !options.auto_accept
            || options.disable_everything
            || state.blocked_until > now
            || state.user != current_user()
         {
            return None;
         }
         state
            .quests
            .iter()
            .find(|quest| {
               acceptable(quest, &state.ignored, now)
                  && !state.hidden(quest, &options, now)
                  && !state.refused.contains(&quest.id)
            })
            .map(|quest| quest.id.clone())
      });
      let Some(id) = next else {
         break;
      };
      match accept(&id).await {
         Accepted::Done => {},
         Accepted::Wait => break,
         Accepted::Refused => {
            let refused = STATE.with_borrow_mut(|state| {
               state.refused.push(id);
               state.refused.len()
            });
            if refused >= 3 {
               break;
            }
         },
      }
      sleep(5000).await;
   }
   STATE.with_borrow_mut(|state| state.accepting = false);
}

async fn press_accept(id: &str) {
   let (blocked, now) = (STATE.with_borrow(|state| state.blocked_until), now());
   if blocked > now {
      toast(&format!(
         "Discord takes no more quests for {}",
         span(blocked - now)
      ));
      return;
   }
   match accept(id).await {
      Accepted::Done => toast("Quest accepted"),
      Accepted::Wait => toast("Discord wants you to wait before accepting more"),
      Accepted::Refused => toast("Couldn't accept the quest"),
   }
}

fn picked() -> Picked {
   storage::get(PAGE_KEY)
      .and_then(|json| Picked::parse(&json))
      .unwrap_or_default()
}

/// Keeps the sort and filters that the usage events in `json` say were picked.
/// Nothing else in them is read.
fn watch_picks(json: &Value, options: &Options) {
   let before = picked();
   let mut after = picked();
   let events = json
      .get("events")
      .map(|events| events.items())
      .unwrap_or_default();
   for event in events {
      let Some(properties) = event.get("properties") else {
         continue;
      };
      match text(&event, &["type"]).as_deref() {
         Some("quest_home_sort_method_changed") if options.remember_sort => {
            if let Some(sort) = text(&properties, &["sort_method"]) {
               let known = SORTS.contains(&sort.as_str());
               after.sort = if known { sort } else { String::new() };
            }
         },
         Some("quest_home_filters_changed") if options.remember_filters => {
            // Searched as text, so the words are found in any kind of list.
            if let Some(filters) = properties.get("filters") {
               let filters = filters.to_text();
               after.filters = FILTERS
                  .into_iter()
                  .filter(|filter| filters.contains(filter))
                  .map(str::to_owned)
                  .collect();
            }
         },
         _ => {},
      }
   }
   if after != before && storage::set(PAGE_KEY, &after.to_json()).is_err() {
      warn("couldn't save the quests page's sort and filters");
   }
}

/// The quests page's link, with what was last picked there.
fn page_url(options: &Options) -> String {
   let picked = picked();
   let mut query = Vec::new();
   if options.remember_sort && !picked.sort.is_empty() {
      query.push(format!("sort={}", picked.sort));
   }
   if options.remember_filters && !picked.filters.is_empty() {
      query.push(format!("filter={}", picked.filters.join(",")));
   }
   if query.is_empty() {
      PAGE_URL.to_owned()
   } else {
      format!("{PAGE_URL}?{}", query.join("&"))
   }
}

fn open_quests() {
   if let Err(err) = open_url(&page_url(&Options::load())) {
      warn(&format!("opening the quests page: {}", err.name()));
      toast("Couldn't open the quests page");
   }
}

fn button(label: &str, disabled: bool) -> Component {
   styled(label, ButtonStyle::Secondary, disabled)
}

fn styled(label: &str, style: ButtonStyle, disabled: bool) -> Component {
   Component::Button(Button {
      label: label.to_owned(),
      icon: None,
      style,
      active: false,
      disabled,
   })
}

fn words(value: String, style: TextStyle) -> Component {
   Component::Text(Text {
      value,
      style,
      color: None,
   })
}

const fn stack(gap: Space, align: Align, wrap: bool) -> Stack {
   Stack { gap, align, wrap }
}

fn draw_header(ui: &mut Ui, options: &Options) {
   let open = STATE.with_borrow(|state| state.open(options, now()));
   if options.disable_everything {
      ui.header = None;
      return;
   }
   let label = if options.count && open > 0 {
      if open < 100 {
         format!("Quest Manager ({open})")
      } else {
         format!("Quests ({open})")
      }
   } else {
      "Quest Manager".to_owned()
   };
   if let Some((node, _)) = &ui.header {
      if let Err(err) = node.update(&button(&label, false)) {
         warn(&format!("header button: {}", err.name()));
      }
      return;
   }
   if ui.no_header {
      return;
   }
   let made = Node::create(HEADER_BUTTON, &button(&label, false))
      .and_then(|node| mount(Slot::HeaderActions.name(), &node).map(|mounted| (node, mounted)));
   match made {
      Ok(made) => ui.header = Some(made),
      Err(err) => {
         ui.no_header = true;
         write(
            Level::Info,
            &format!("questify: no header button: {}", err.name()),
         );
      },
   }
}

fn draw_button(ui: &mut Ui, options: &Options) {
   draw_header(ui, options);
   let open = STATE.with_borrow(|state| state.open(options, now()));
   let wanted = !options.disable_everything
      && match options.button {
         Display::Always => true,
         Display::Unclaimed => open > 0,
         Display::Never => false,
      };
   if !wanted {
      ui.button = None;
      return;
   }
   let label = if options.count && open > 0 {
      format!("Quests\n{open}")
   } else {
      "Quests".to_owned()
   };
   if let Some((node, _)) = &ui.button {
      if let Err(err) = node.update(&button(&label, false)) {
         warn(&format!("server list button: {}", err.name()));
      }
      return;
   }
   if ui.no_button {
      return;
   }
   let made = Node::create(SERVER_BUTTON, &button(&label, false))
      .and_then(|node| mount(Slot::ServerList.name(), &node).map(|mounted| (node, mounted)));
   match made {
      Ok(made) => ui.button = Some(made),
      Err(err) => {
         ui.no_button = true;
         write(
            Level::Info,
            &format!("questify: no server list button: {}", err.name()),
         );
      },
   }
}

/// A quest's progress as the panel and the manager write it: seconds as a
/// clock, an achievement's count as it is.
fn amount(kind: &str, value: f64) -> String {
   let value = value as u64;
   if kind.starts_with("ACHIEVEMENT") {
      value.to_string()
   } else {
      format!("{}:{:02}", value / 60, value % 60)
   }
}

fn draw_panel(ui: &Ui, options: &Options) {
   let Some(panel) = &ui.panel else {
      return;
   };
   let now = now();
   let drawn = STATE.with_borrow_mut(|state| {
      let open = |quest: &&Quest| quest.group(&state.ignored, now) == Group::Unclaimed;
      let shown = (options.progress && !options.disable_everything)
         .then(|| {
            state
               .quests
               .iter()
               .filter(open)
               .filter(|quest| quest.status.completed.is_some())
               .max_by_key(|quest| quest.status.completed)
               .or_else(|| {
                  state
                     .quests
                     .iter()
                     .filter(open)
                     .filter(|quest| quest.progress().is_some())
                     .max_by_key(|quest| quest.touched())
               })
         })
         .flatten()
         .cloned();
      state.in_panel = shown.as_ref().map(|quest| quest.id.clone());
      shown
   });
   panel.update(
      drawn
         .map(|quest| {
            let prize = quest
               .prize()
               .map(|prize| format!(" for {prize}"))
               .unwrap_or_default();
            let (subtitle, progress) = match quest.progress() {
               Some((task, value)) if quest.status.completed.is_none() => {
                  let share = value / task.target;
                  (
                     format!("{}% done{prize}", (share * 100.0) as u32),
                     Some(PanelProgress {
                        value: share as f32,
                        start: amount(&task.kind, value),
                        end:   amount(&task.kind, task.target),
                     }),
                  )
               },
               _ => (format!("Completed{prize}"), None),
            };
            let button = |tag, label: &str| {
               PanelButton {
                  tag,
                  label: label.to_owned(),
                  icon: None,
                  active: false,
               }
            };
            Panel {
               image: None,
               title: quest.name,
               subtitle,
               progress,
               buttons: vec![button(PANEL_OPEN, "Open"), button(PANEL_IGNORE, "Ignore")],
            }
         })
         .as_ref(),
   );
}

fn standing_of(quest: &Quest, ignored: &[String], now: u64) -> Standing {
   if complete::running(&quest.id) || complete::queued(&quest.id) {
      Standing::Running
   } else {
      quest.standing(ignored, now)
   }
}

fn progress_line(quest: &Quest, standing: Standing, now: u64) -> String {
   match standing {
      Standing::Claimed => "Claimed".to_owned(),
      Standing::Ready => {
         if let Some(left) = quest.claim_by.and_then(|end| end.checked_sub(now)) {
            format!("Completed, claim within {}", span(left))
         } else {
            "Completed, ready to claim".to_owned()
         }
      },
      Standing::Expired => "Expired".to_owned(),
      Standing::Available => {
         if let Some(left) = quest.expires.and_then(|end| end.checked_sub(now)) {
            format!("Not started, ends in {}", span(left))
         } else {
            "Not started".to_owned()
         }
      },
      Standing::Running | Standing::Progress | Standing::Ignored => {
         let queued = complete::queued(&quest.id) && !complete::running(&quest.id);
         let line = if let Some((progress, target)) = complete::active(&quest.id) {
            let pct = if target > 0.0 {
               ((progress / target) * 100.0) as u32
            } else {
               0
            };
            format!(
               "{} of {} ({pct}%)",
               amount(
                  quest.primary().map(|task| task.kind.as_str()).unwrap_or(""),
                  progress
               ),
               amount(
                  quest.primary().map(|task| task.kind.as_str()).unwrap_or(""),
                  target
               )
            )
         } else if let Some((task, value)) = quest.progress() {
            let pct = ((value / task.target) * 100.0) as u32;
            format!(
               "{} of {} ({pct}%)",
               amount(&task.kind, value),
               amount(&task.kind, task.target)
            )
         } else if quest.status.enrolled.is_some() {
            "Enrolled".to_owned()
         } else {
            standing.name().to_owned()
         };
         if queued {
            format!("{line}, queued")
         } else {
            line
         }
      },
   }
}

fn fill_page(page: &mut OpenPage, options: &Options) -> Result<(), String> {
   let fail = |err: sunbird::plugin::ui::UiError| err.name().to_owned();
   let now = now();
   let (quests, hidden, counts) = STATE.with_borrow(|state| {
      let mut hidden = 0;
      let mut counts = [0usize; 7];
      let mut quests = Vec::new();
      for quest in &state.quests {
         let standing = standing_of(quest, &state.ignored, now);
         counts[standing.rank() as usize] += 1;
         let hides = state.hidden(quest, options, now) || standing.hidden_by_default();
         hidden += usize::from(hides);
         if !page.show_hidden && hides {
            continue;
         }
         quests.push((
            quest.clone(),
            standing,
            state.ignored.contains(&quest.id),
            acceptable(quest, &state.ignored, now),
         ));
      }
      quests.sort_by(|a, b| {
         a.1.rank().cmp(&b.1.rank()).then_with(|| {
            a.0.expires
               .unwrap_or(u64::MAX)
               .cmp(&b.0.expires.unwrap_or(u64::MAX))
         })
      });
      (quests, hidden, counts)
   });

   let pages = quests.len().div_ceil(PAGE_SIZE).max(1);
   if page.page >= pages {
      page.page = pages - 1;
   }
   let start = page.page * PAGE_SIZE;
   let page_quests = quests
      .iter()
      .skip(start)
      .take(PAGE_SIZE)
      .cloned()
      .collect::<Vec<_>>();

   let mut rows = Vec::new();
   let summary = format!(
      "{} available, {} in progress, {} ready to claim",
      counts[Standing::Available.rank() as usize],
      counts[Standing::Running.rank() as usize] + counts[Standing::Progress.rank() as usize],
      counts[Standing::Ready.rank() as usize]
   );
   rows.push(Node::create(STILL, &words(summary, TextStyle::Heading)).map_err(fail)?);
   if !page.status.is_empty() {
      rows.push(Node::create(STILL, &words(page.status.clone(), TextStyle::Muted)).map_err(fail)?);
   }

   let actions = Node::create(
      STILL,
      &Component::Row(stack(Space::Sm, Align::Center, true)),
   )
   .map_err(fail)?;
   for (tag, label, style) in [
      (PAGE_COMPLETE_ALL, "Complete All", ButtonStyle::Primary),
      (PAGE_REFRESH, "Refresh", ButtonStyle::Secondary),
      (PAGE_OPEN, "Open Quests", ButtonStyle::Secondary),
      (PAGE_IGNORE_ALL, "Ignore all", ButtonStyle::Secondary),
      (PAGE_RESET, "Clear ignored", ButtonStyle::Secondary),
   ] {
      actions.insert(
         &Node::create(tag, &styled(label, style, false)).map_err(fail)?,
         None,
      );
   }
   if complete::busy() {
      actions.insert(
         &Node::create(
            PAGE_STOP_ALL,
            &styled("Stop All", ButtonStyle::Danger, false),
         )
         .map_err(fail)?,
         None,
      );
   }
   rows.push(actions);
   if hidden > 0 || page.show_hidden {
      let toggle = Component::Toggle(Toggle {
         label: if page.show_hidden {
            "Hide hidden quests".to_owned()
         } else {
            format!("Show hidden ({hidden})")
         },
         on:    page.show_hidden,
      });
      rows.push(Node::create(PAGE_HIDDEN, &toggle).map_err(fail)?);
   }
   if page_quests.is_empty() {
      let empty = words(
         if page.show_hidden {
            "No quests found on your account.".to_owned()
         } else {
            "Nothing to do right now. Use Show claimed to see past quests.".to_owned()
         },
         TextStyle::Muted,
      );
      rows.push(Node::create(STILL, &empty).map_err(fail)?);
   }
   let mut shown = Vec::new();
   for (tag, (quest, standing, ignored, can_enroll)) in
      (ROWS..).step_by(ROW as usize).zip(page_quests)
   {
      let card = Node::create(
         STILL,
         &Component::Column(stack(Space::Xs, Align::Stretch, false)),
      )
      .map_err(fail)?;
      let title = Node::create(
         STILL,
         &Component::Row(stack(Space::Sm, Align::Center, true)),
      )
      .map_err(fail)?;
      title.insert(
         &Node::create(STILL, &words(quest.name.clone(), TextStyle::Heading)).map_err(fail)?,
         None,
      );
      if let Ok(badge) = Node::create_badge(STILL, &Badge {
         text:  standing.name().to_owned(),
         color: None,
      }) {
         title.insert(&badge, None);
      }
      let task = quest
         .primary()
         .map(|task| task_name(&task.kind).to_owned())
         .unwrap_or_else(|| "Quest".to_owned());
      let reward = quest.rewards();
      let detail = if reward.is_empty() {
         task
      } else {
         format!("{task}, reward: {reward}")
      };
      let about = words(detail, TextStyle::Muted);
      let progress = words(progress_line(&quest, standing, now), TextStyle::Body);
      let buttons = Node::create(
         STILL,
         &Component::Row(stack(Space::Sm, Align::Center, true)),
      )
      .map_err(fail)?;
      let actionable = matches!(standing, Standing::Available | Standing::Progress);
      if actionable && can_enroll {
         buttons.insert(
            &Node::create(tag + ENROLL, &button("Enroll", false)).map_err(fail)?,
            None,
         );
      }
      if actionable && quest.completable() {
         buttons.insert(
            &Node::create(
               tag + AUTO,
               &styled("Auto-Complete", ButtonStyle::Primary, false),
            )
            .map_err(fail)?,
            None,
         );
      }
      if standing == Standing::Running {
         buttons.insert(
            &Node::create(tag + STOP, &styled("Stop", ButtonStyle::Danger, false)).map_err(fail)?,
            None,
         );
      }
      if standing != Standing::Claimed {
         let label = if ignored { "Stop ignoring" } else { "Ignore" };
         buttons.insert(
            &Node::create(tag + IGNORE, &button(label, false)).map_err(fail)?,
            None,
         );
      }
      buttons.insert(
         &Node::create(tag + COPY, &button("Copy quest ID", false)).map_err(fail)?,
         None,
      );
      card.insert(&title, None);
      card.insert(&Node::create(STILL, &about).map_err(fail)?, None);
      card.insert(&Node::create(STILL, &progress).map_err(fail)?, None);
      let live = complete::active(&quest.id).map(|(progress, target)| (progress, target.max(1.0)));
      let stored = quest.progress().map(|(task, value)| (value, task.target));
      if let Some((value, target)) = live.or(stored)
         && quest.status.completed.is_none()
         && let Ok(bar) = Node::create_progress(STILL, &Progress {
            value: (value / target) as f32,
            label: progress_line(&quest, standing, now),
         })
      {
         card.insert(&bar, None);
      }
      if actionable && !quest.completable() {
         card.insert(
            &Node::create(
               STILL,
               &words(
                  "Auto-complete not supported for this task. Finish it in Discord.".to_owned(),
                  TextStyle::Muted,
               ),
            )
            .map_err(fail)?,
            None,
         );
      }
      card.insert(&buttons, None);
      rows.push(card);
      shown.push(quest.id);
   }
   if pages > 1 {
      let pager = Node::create(
         STILL,
         &Component::Row(stack(Space::Sm, Align::Center, true)),
      )
      .map_err(fail)?;
      pager.insert(
         &Node::create(
            PAGE_PREV,
            &styled("Prev", ButtonStyle::Secondary, page.page == 0),
         )
         .map_err(fail)?,
         None,
      );
      pager.insert(
         &Node::create(
            STILL,
            &words(
               format!("Page {} / {pages} ({} quests)", page.page + 1, quests.len()),
               TextStyle::Muted,
            ),
         )
         .map_err(fail)?,
         None,
      );
      pager.insert(
         &Node::create(
            PAGE_NEXT,
            &styled("Next", ButtonStyle::Secondary, page.page + 1 >= pages),
         )
         .map_err(fail)?,
         None,
      );
      rows.push(pager);
   }

   for row in &page.rows {
      page.root.remove(row);
   }
   for row in &rows {
      page.root.insert(row, None);
   }
   page.rows = rows;
   page.shown = shown;
   Ok(())
}

fn open_manager() -> Result<(), String> {
   let options = Options::load();
   UI.with_borrow_mut(|ui| {
      ui.page = None;
      let root = Node::create(
         PAGE,
         &Component::Column(stack(Space::Md, Align::Stretch, false)),
      )
      .map_err(|err| err.name().to_owned())?;
      let mounted = open_dialog(
         &Dialog {
            title:    "Quest Manager".to_owned(),
            subtitle: Some("Enroll, auto-complete and track Discord quests".to_owned()),
            size:     DialogSize::Large,
         },
         &root,
         None,
      )
      .map_err(|err| err.name().to_owned())?;
      let mut page = OpenPage {
         root,
         rows: Vec::new(),
         _mounted: mounted,
         shown: Vec::new(),
         show_hidden: false,
         page: 0,
         status: String::new(),
      };
      fill_page(&mut page, &options)?;
      ui.page = Some(page);
      Ok(())
   })
}

fn set_status(text: &str) {
   UI.with_borrow_mut(|ui| {
      if let Some(page) = &mut ui.page {
         page.status = text.to_owned();
      }
   });
   redraw(&Options::load());
}

async fn manage() {
   if let Err(err) = open_manager() {
      warn(&format!("opening the quest manager: {err}"));
      toast("Couldn't open the quest manager");
      return;
   }
   set_status("Refreshing quests…");
   match fetch().await {
      Ok(()) => set_status(""),
      Err(err) => {
         warn(&format!("fetching quests: {err}"));
         set_status("Could not refresh quests from Discord.");
      },
   }
}

fn still_completable(id: &str) -> Result<Quest, String> {
   let now = now();
   STATE.with_borrow(|state| {
      let quest = state
         .quests
         .iter()
         .find(|quest| quest.id == id)
         .cloned()
         .ok_or_else(|| format!("Quest {id} is no longer available."))?;
      let standing = quest.standing(&state.ignored, now);
      if !matches!(standing, Standing::Available | Standing::Progress) {
         return Err(format!(
            "{} is no longer available to auto-complete.",
            quest.name
         ));
      }
      if !quest.completable() {
         return Err(format!(
            "Quest {} has no supported auto-complete task.",
            quest.name
         ));
      }
      Ok(quest)
   })
}

async fn start_complete(id: &str) -> Result<String, String> {
   complete::begin_start(id);
   let started = start_complete_inner(id).await;
   complete::end_start(id);
   started
}

async fn start_complete_inner(id: &str) -> Result<String, String> {
   if complete::start_cancelled(id) {
      return Err("Auto-complete was stopped.".to_owned());
   }
   let quest = still_completable(id)?;
   if quest.status.enrolled.is_none() {
      match accept(id).await {
         Accepted::Done => {},
         Accepted::Wait => {
            return Err("Discord wants you to wait before accepting more.".to_owned());
         },
         Accepted::Refused => return Err(format!("Failed to enroll in {}.", quest.name)),
      }
   }
   if complete::start_cancelled(id) {
      return Err("Auto-complete was stopped.".to_owned());
   }
   let quest = still_completable(id)?;
   let job = job_of(&quest)
      .ok_or_else(|| format!("Quest {} has no supported auto-complete task.", quest.name))?;
   let started = complete::start(job)?;
   if started {
      UI.with_borrow_mut(|ui| {
         if !ui.completing {
            ui.completing = true;
            defer(COMPLETE, 0);
         }
      });
      Ok(format!("Started auto-complete for {}.", quest.name))
   } else {
      Ok(format!("Queued auto-complete for {}.", quest.name))
   }
}

async fn run_completes() {
   loop {
      match complete::step().await {
         Step::Idle => {
            // A stale step returns Idle after Stop. Keep going if a restart
            // already put another job in place.
            if complete::has_job() {
               continue;
            }
            if let Some(id) = complete::take_waiting() {
               if let Err(err) = start_complete(&id).await {
                  warn(&err);
               }
               continue;
            }
            break;
         },
         Step::Running => {
            redraw(&Options::load());
            if let Some(kind) = complete::current_kind() {
               complete::wait_step(kind).await;
            }
         },
         Step::Done { id, name, task } => {
            let more = STATE.with_borrow_mut(|state| {
               let Some(quest) = state.quests.iter_mut().find(|quest| quest.id == id) else {
                  return false;
               };
               quest.finish_task(&task);
               if quest.needs_all() && quest.next_task().is_some() {
                  return true;
               }
               quest.status.completed.get_or_insert_with(now);
               false
            });
            if more {
               if let Err(err) = start_complete(&id).await {
                  warn(&err);
               }
            } else {
               toast(&format!("Questify: completed {name}"));
            }
            redraw(&Options::load());
         },
         Step::Failed { name } => {
            toast(&format!("Questify: auto-complete failed for {name}"));
            redraw(&Options::load());
         },
      }
   }
   UI.with_borrow_mut(|ui| ui.completing = false);
}

async fn complete_all() {
   let show_hidden = UI.with_borrow(|ui| ui.page.as_ref().is_some_and(|page| page.show_hidden));
   let options = Options::load();
   let ids = STATE.with_borrow(|state| {
      let now = now();
      state
         .quests
         .iter()
         .filter(|quest| {
            if !show_hidden && state.hidden(quest, &options, now) {
               return false;
            }
            let standing = standing_of(quest, &state.ignored, now);
            matches!(standing, Standing::Available | Standing::Progress) && quest.completable()
         })
         .map(|quest| quest.id.clone())
         .collect::<Vec<_>>()
   });
   if ids.is_empty() {
      set_status("No quests available to auto-complete.");
      return;
   }
   let mut started = 0;
   let mut queued = 0;
   let mut failed = None;
   for id in ids {
      if complete::running(&id) || complete::queued(&id) {
         continue;
      }
      if started == 0 && !complete::busy() {
         match start_complete(&id).await {
            Ok(_) => started += 1,
            Err(err) => {
               warn(&err);
               failed = Some(err);
            },
         }
      } else {
         complete::enqueue(id);
         queued += 1;
      }
   }
   if started == 0 && queued == 0 {
      set_status(
         failed
            .as_deref()
            .unwrap_or("No quests available to auto-complete."),
      );
      return;
   }
   set_status(&format!(
      "Started auto-complete{}; {queued} more queued.{}",
      if started == 1 { "" } else { "s" },
      failed
         .as_ref()
         .map(|err| format!(" {err}"))
         .unwrap_or_default()
   ));
}

/// Draws the button, the panel and the open manager anew.
fn redraw(options: &Options) {
   UI.with_borrow_mut(|ui| {
      draw_button(ui, options);
      draw_panel(ui, options);
      if let Some(page) = &mut ui.page
         && let Err(err) = fill_page(page, options)
      {
         warn(&format!("drawing the quest manager: {err}"));
      }
   });
}

/// Takes or lets go of what the settings turn on and off.
fn apply(options: &Options) {
   if options.disable_everything {
      defer(COMPLETE, 1);
   }
   UI.with_borrow_mut(|ui| {
      if !options.disable_everything {
         ui.dm_row = None;
      } else if ui.dm_row.is_none() {
         match hide("dm.quests") {
            Ok(held) => ui.dm_row = Some(held),
            Err(err) => {
               write(
                  Level::Info,
                  &format!("questify: the Quests row stays: {}", err.name()),
               )
            },
         }
      }
      let strip = options.badges || options.disable_everything;
      if !strip {
         ui.badges = None;
      } else if ui.badges.is_none() {
         ui.badges = Some(intercept_responses(ON_BADGES, &Route {
            method:   Some(Method::Get),
            endpoint: Endpoint::Named(Api::Profile.name().to_owned()),
         }));
      }
      let watch =
         (options.remember_sort || options.remember_filters) && !options.disable_everything;
      if !watch {
         ui.usage = None;
      } else if ui.usage.is_none() {
         ui.usage = Some(intercept_requests(ON_USAGE, &Route {
            method:   Some(Method::Post),
            endpoint: Endpoint::Path(Pattern {
               prefix: "/science".to_owned(),
               suffix: None,
            }),
         }));
      }
   });
   redraw(options);
}

/// The quest button `tag` is for, and which of its buttons it is.
fn row(tag: u32) -> Option<(String, u32)> {
   let at = tag.checked_sub(ROWS)?;
   let index = usize::try_from(at / ROW).ok()?;
   UI.with_borrow(|ui| {
      let id = ui.page.as_ref()?.shown.get(index)?.clone();
      Some((id, at % ROW))
   })
}

struct Questify;

#[sunbird_sdk::plugin(
   settings: Options,
   grants: [discord_write, gateway],
   description: "Sorts, filters, recolors and announces quests, and hides their promotions",
   version: "0.4.0",
   author: "Glitxh, based on Equicord's Questify by Etorix",
)]
impl Plugin for Questify {
   async fn init() -> Result<(), String> {
      let quests = intercept_responses(ON_QUESTS, &Route {
         method:   Some(Method::Get),
         endpoint: Endpoint::Path(Pattern {
            prefix: "/quests/".to_owned(),
            suffix: None,
         }),
      });
      let everyone = Filter {
         channel: None,
         guild:   None,
         author:  None,
      };
      let status = subscribe(0, STATUS_UPDATE, everyone)
         .inspect_err(|err| write(Level::Info, &format!("questify: no live progress: {err:?}")))
         .ok();
      let command = register(0, "questify", "Open the quest manager", None)
         .inspect_err(|err| write(Level::Info, &format!("questify: no command: {err:?}")))
         .ok();
      UI.with_borrow_mut(|ui| {
         ui.hooks.push(quests);
         ui.status = status;
         ui.command = command;
         ui.panel = add_user_panel(None).ok();
      });
      apply(&Options::load());
      defer(TICK, 0);
      Ok(())
   }

   async fn deferred(tag: u32, id: u64) {
      match tag {
         EXCLUDED => look_up_excluded().await,
         ACCEPT => accept_new().await,
         HALT => {
            complete::stop(&id.to_string()).await;
            redraw(&Options::load());
         },
         COMPLETE if id == 1 => complete::stop_all().await,
         COMPLETE => run_completes().await,
         _ => {
            loop {
               sleep(MINUTE).await;
               let options = Options::load();
               let fetched = STATE.with_borrow(|state| state.fetched);
               let due = options
                  .interval()
                  .is_some_and(|interval| now().saturating_sub(fetched) >= interval);
               if due && let Err(err) = fetch().await {
                  warn(&format!("fetching quests: {err}"));
               }
               // Quests also expire with no answer to say so.
               let options = Options::load();
               UI.with_borrow_mut(|ui| {
                  draw_button(ui, &options);
                  draw_panel(ui, &options);
               });
            }
         },
      }
   }

   async fn discord_rewrite_response(
      tag: u32,
      request: Request,
      status: u16,
      body: &Body,
   ) -> Option<Response> {
      if !(200..300).contains(&status) {
         return None;
      }
      let json = body.json()?;
      let options = Options::load();
      if tag == ON_BADGES {
         strip_badges(&json);
         return None;
      }
      match request.path.split('?').next()? {
         "/quests/@me" => {
            if !options.disable_everything
               && let Some(me) = current_user()
            {
               ingest(&json, me, &options);
               redraw(&options);
            }
            arrange(&json, false, &options);
         },
         "/quests/@me/claimed" => arrange(&json, true, &options),
         "/quests/decision" | "/quests/get-decisions" => {
            let placement = request
               .query
               .iter()
               .find(|(key, _)| key == "placement")
               .map(|(_, value)| value.as_str());
            screen(&json, placement, &options);
         },
         _ => {},
      }
      None
   }

   fn discord_request(_tag: u32, _request: Request, body: &Body) -> RequestVerdict {
      if let Some(json) = body.json() {
         watch_picks(&json, &Options::load());
      }
      RequestVerdict::Keep
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let json = payload.json();
      let Some(status) = json.get("user_status") else {
         return;
      };
      let Some(id) = text(&status, &["quest_id"]) else {
         return;
      };
      let owner = status.get("user_id").and_then(|user| user.unsigned());
      let status = Status::read(&status);
      let options = Options::load();
      let finished = STATE.with_borrow_mut(|state| {
         // Desktop keeps every signed-in account connected.
         if state.user.is_none() || (owner.is_some() && owner != state.user) {
            return None;
         }
         let me = state.user?;
         let quest = state.quests.iter_mut().find(|quest| quest.id == id)?;
         quest.status = status;
         if quest.status.completed.is_none() || quest.status.claimed.is_some() {
            return None;
         }
         let entry = (quest.name.clone(), quest.rewards());
         let mut known = known(me).unwrap_or_default();
         if known.ready.contains(&id) {
            return None;
         }
         known.ready.push(id.clone());
         remember(me, &known);
         (options.notify_completed && !state.ignored.contains(&id)).then_some(entry)
      });
      if let Some(entry) = finished {
         banner(&[], &[entry], &options);
      }
      redraw(&options);
   }

   async fn account_switched(_user: u64) {
      complete::stop_all().await;
      STATE.with_borrow_mut(|state| {
         *state = State {
            accepting: state.accepting,
            looking_up: state.looking_up,
            ..State::default()
         };
      });
      let options = Options::load();
      redraw(&options);
      if options.interval().is_some()
         && let Err(err) = fetch().await
      {
         warn(&format!("fetching quests: {err}"));
      }
   }

   async fn setting_changed(key: OptionsKey, options: Options) {
      apply(&options);
      match key {
         OptionsKey::NewSound | OptionsKey::NewVolume => {
            play(options.new_sound, options.new_volume);
         },
         OptionsKey::CompletedSound | OptionsKey::CompletedVolume => {
            play(options.completed_sound, options.completed_volume);
         },
         OptionsKey::ExcludedSound | OptionsKey::ExcludedVolume => {
            play(options.excluded_sound, options.excluded_volume);
         },
         OptionsKey::AutoAccept if options.auto_accept => {
            defer(ACCEPT, 0);
         },
         _ => {},
      }
   }

   async fn command(_tag: u32, _args: String, _place: Place) -> Outcome {
      manage().await;
      Outcome::None
   }

   async fn ui_event(tag: u32, event: Event, _place: Place) {
      match (tag, event) {
         (PAGE, Event::Dismissed) => UI.with_borrow_mut(|ui| ui.page = None),
         (PAGE_HIDDEN, Event::Toggled(on)) => {
            UI.with_borrow_mut(|ui| {
               if let Some(page) = &mut ui.page {
                  page.show_hidden = on;
                  page.page = 0;
               }
            });
            redraw(&Options::load());
         },
         (HEADER_BUTTON, Event::Press) => manage().await,
         (SERVER_BUTTON, Event::Press) => {
            match Options::load().press {
               Press::OpenQuests => open_quests(),
               Press::Manage => manage().await,
               Press::Nothing => {},
            }
         },
         (PANEL_OPEN | PAGE_OPEN, Event::Press) => open_quests(),
         (PANEL_IGNORE, Event::Press) => {
            if let Some(id) = STATE.with_borrow(|state| state.in_panel.clone()) {
               toggle_ignored(&id);
            }
         },
         (PAGE_REFRESH, Event::Press) => {
            set_status("Refreshing quests…");
            match fetch().await {
               Ok(()) => {
                  set_status("Quests refreshed.");
                  toast("Quests refreshed");
               },
               Err(err) => {
                  warn(&format!("fetching quests: {err}"));
                  set_status("Could not refresh quests from Discord.");
                  toast("Couldn't fetch your quests");
               },
            }
         },
         (PAGE_IGNORE_ALL, Event::Press) => ignore_all(),
         (PAGE_RESET, Event::Press) => {
            change_ignored(Vec::clear);
            toast("No quests are ignored now");
         },
         (PAGE_PREV, Event::Press) => {
            UI.with_borrow_mut(|ui| {
               if let Some(page) = &mut ui.page {
                  page.page = page.page.saturating_sub(1);
               }
            });
            redraw(&Options::load());
         },
         (PAGE_NEXT, Event::Press) => {
            UI.with_borrow_mut(|ui| {
               if let Some(page) = &mut ui.page {
                  page.page = page.page.saturating_add(1);
               }
            });
            redraw(&Options::load());
         },
         (PAGE_COMPLETE_ALL, Event::Press) => complete_all().await,
         (PAGE_STOP_ALL, Event::Press) => {
            complete::stop_all().await;
            set_status("Stopped auto-complete.");
         },
         (tag, Event::Press) => {
            match row(tag) {
               Some((id, ENROLL)) => press_accept(&id).await,
               Some((id, AUTO)) => {
                  match start_complete(&id).await {
                     Ok(message) => set_status(&message),
                     Err(err) => {
                        warn(&err);
                        set_status(&err);
                        toast(&err);
                     },
                  }
               },
               Some((id, STOP)) => {
                  complete::stop(&id).await;
                  set_status("Stopped auto-complete.");
               },
               Some((id, IGNORE)) => toggle_ignored(&id),
               Some((id, _)) => {
                  copy(&id);
                  toast("Copied quest ID");
               },
               None => {},
            }
         },
         _ => {},
      }
   }
}

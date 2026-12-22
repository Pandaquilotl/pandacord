//! Quests as Discord's API describes them, and the rules that group, filter
//! and order them. Nothing here talks to the host beyond reading JSON.

use std::cmp::Reverse;

use crate::{
   Sort,
   sunbird::plugin::json::Value,
};

pub fn field(value: &Value, path: &[&str]) -> Option<Value> {
   let (first, rest) = path.split_first()?;
   let next = value.get(first)?;
   if rest.is_empty() {
      Some(next)
   } else {
      field(&next, rest)
   }
}

pub fn text(value: &Value, path: &[&str]) -> Option<String> {
   field(value, path)?.text().filter(|text| !text.is_empty())
}

/// Milliseconds since the Unix epoch at `stamp`, like
/// `2026-01-02T03:04:05.678+00:00`.
pub fn millis(stamp: &str) -> Option<u64> {
   let number = |from: usize, to: usize| stamp.get(from..to)?.parse::<i64>().ok();
   let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
   let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
   // A civil date to days, after Howard Hinnant's `days_from_civil`.
   let shifted = if month <= 2 { year - 1 } else { year };
   let era = shifted.div_euclid(400);
   let year_of_era = shifted.rem_euclid(400);
   let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
   let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
   let days = era * 146_097 + day_of_era - 719_468;

   let zone = stamp
      .get(19..)?
      .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
   let offset = match zone.split_at_checked(1) {
      Some((sign @ ("+" | "-"), rest)) => {
         let hours = rest.get(0..2)?.parse::<i64>().ok()?;
         let minutes = rest.get(3..5)?.parse::<i64>().ok()?;
         let seconds = (hours * 60 + minutes) * 60;
         if sign == "-" { -seconds } else { seconds }
      },
      _ => 0,
   };
   let seconds = days * 86_400 + hour * 3600 + minute * 60 + second - offset;
   u64::try_from(seconds).ok()?.checked_mul(1000)
}

/// When something happened, `None` when it has not. A time that does not parse
/// still counts as having happened.
fn happened(value: &Value, path: &[&str]) -> Option<u64> {
   text(value, path).map(|stamp| millis(&stamp).unwrap_or(0))
}

#[derive(Clone)]
pub struct Task {
   pub kind:        String,
   pub target:      f64,
   /// The application a play or stream task names, if it names one.
   pub application: Option<String>,
}

#[derive(Clone)]
pub struct Reward {
   kind:    i64,
   name:    String,
   article: String,
}

#[derive(Clone)]
struct Progress {
   kind:    String,
   value:   f64,
   updated: u64,
   done:    bool,
}

#[derive(Clone, Default)]
pub struct Status {
   pub enrolled:  Option<u64>,
   pub completed: Option<u64>,
   pub claimed:   Option<u64>,
   progress:      Vec<Progress>,
}

impl Status {
   pub fn read(value: &Value) -> Self {
      let progress = value
         .get("progress")
         .map(|progress| progress.entries())
         .unwrap_or_default()
         .into_iter()
         .map(|(kind, entry)| {
            Progress {
               value: entry
                  .get("value")
                  .and_then(|value| value.number())
                  .unwrap_or(0.0),
               updated: happened(&entry, &["heartbeat", "last_beat_at"])
                  .or_else(|| happened(&entry, &["updated_at"]))
                  .unwrap_or(0),
               done: text(&entry, &["completed_at"]).is_some(),
               kind,
            }
         })
         .collect();
      Self {
         enrolled: happened(value, &["enrolled_at"]),
         completed: happened(value, &["completed_at"]),
         claimed: happened(value, &["claimed_at"]),
         progress,
      }
   }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
   Unclaimed,
   Claimed,
   Ignored,
   Expired,
}

impl Group {
   const ALL: [Self; 4] = [Self::Unclaimed, Self::Claimed, Self::Ignored, Self::Expired];

   pub const fn name(self) -> &'static str {
      match self {
         Self::Unclaimed => "Unclaimed",
         Self::Claimed => "Claimed",
         Self::Ignored => "Ignored",
         Self::Expired => "Expired",
      }
   }

   /// The groups `listed` names, then the ones it leaves out.
   pub fn order(listed: &str) -> Vec<Self> {
      let mut order = Vec::new();
      for name in listed.split(',') {
         let found = Self::ALL
            .into_iter()
            .find(|group| group.name().eq_ignore_ascii_case(name.trim()));
         if let Some(group) = found
            && !order.contains(&group)
         {
            order.push(group);
         }
      }
      for group in Self::ALL {
         if !order.contains(&group) {
            order.push(group);
         }
      }
      order
   }
}

#[derive(Clone)]
pub struct Quest {
   pub id:          String,
   pub name:        String,
   game:            String,
   publisher:       String,
   starts:          u64,
   pub expires:     Option<u64>,
   pub claim_by:    Option<u64>,
   pub tasks:       Vec<Task>,
   /// Every task has to be done, not any one of them.
   all_tasks:       bool,
   pub rewards:     Vec<Reward>,
   pub status:      Status,
   /// The game or app the quest is for, when Discord names one.
   pub application: Option<String>,
}

impl Quest {
   /// A quest with its config under `config`, as `/quests/@me` lists them.
   pub fn read(value: &Value) -> Option<Self> {
      let id = text(value, &["id"])?;
      let config = value.get("config")?;
      let mut quest = Self::from_config(id, &config);
      if let Some(status) = value.get("user_status") {
         quest.status = Status::read(&status);
      }
      Some(quest)
   }

   /// A quest nobody has accepted, from its config alone, which is what
   /// `/quests/{id}` answers.
   pub fn from_config(id: String, config: &Value) -> Self {
      let message = |key: &str| text(config, &["messages", key]).unwrap_or_default();
      let name = text(config, &["messages", "quest_name"]).unwrap_or_else(|| id.clone());
      let tasks = field(config, &["task_config_v2", "tasks"])
         .map(|tasks| tasks.entries())
         .unwrap_or_default()
         .into_iter()
         .map(|(key, task)| {
            let application = task
               .get("applications")
               .map(|apps| apps.items())
               .unwrap_or_default()
               .iter()
               .find_map(|app| text(app, &["id"]));
            Task {
               kind: text(&task, &["type"]).unwrap_or(key),
               target: task
                  .get("target")
                  .and_then(|target| target.number())
                  .unwrap_or(0.0),
               application,
            }
         })
         .collect();
      // Claimed quests list their rewards straight in the config, with the
      // names outside `messages`.
      let rewards = field(config, &["rewards_config", "rewards"])
         .or_else(|| config.get("rewards"))
         .map(|rewards| rewards.items())
         .unwrap_or_default()
         .iter()
         .map(|reward| {
            let named = |key: &str| {
               text(reward, &["messages", key])
                  .or_else(|| text(reward, &[key]))
                  .unwrap_or_default()
            };
            let name = named("name");
            let article = Some(named("name_with_article"))
               .filter(|article| !article.is_empty())
               .unwrap_or_else(|| name.clone());
            Reward {
               kind: reward
                  .get("type")
                  .and_then(|kind| kind.integer())
                  .unwrap_or(0),
               name,
               article,
            }
         })
         .collect();
      Self {
         game: message("game_title"),
         publisher: message("game_publisher"),
         starts: happened(config, &["starts_at"]).unwrap_or(0),
         expires: text(config, &["expires_at"]).and_then(|stamp| millis(&stamp)),
         claim_by: text(config, &["rewards_config", "rewards_expire_at"])
            .and_then(|stamp| millis(&stamp)),
         all_tasks: text(config, &["task_config_v2", "join_operator"]).as_deref() == Some("and"),
         status: Status::default(),
         id,
         name,
         tasks,
         rewards,
         application: text(config, &["application", "id"]),
      }
   }

   pub fn rewards(&self) -> String {
      let names = self
         .rewards
         .iter()
         .map(|reward| reward.name.as_str())
         .filter(|name| !name.is_empty())
         .collect::<Vec<_>>();
      names.join(", ")
   }

   /// The first reward as it reads in a sentence, like `a Chess Decoration`.
   pub fn prize(&self) -> Option<&str> {
      let reward = self.rewards.first()?;
      Some(reward.article.as_str()).filter(|article| !article.is_empty())
   }

   pub fn group(&self, ignored: &[String], now: u64) -> Group {
      let expired = self.expires.is_some_and(|expires| expires < now);
      let completed = self.status.completed.is_some();
      if self.status.claimed.is_some() {
         Group::Claimed
      } else if ignored.contains(&self.id) && (!expired || completed) {
         Group::Ignored
      } else if completed || !expired {
         Group::Unclaimed
      } else {
         Group::Expired
      }
   }

   /// Quests already under way are never filtered by what they are about.
   fn started(&self) -> bool {
      self.status.completed.is_some()
         || self.status.claimed.is_some()
         || self
            .status
            .progress
            .iter()
            .any(|progress| progress.value > 0.0 || progress.done)
   }

   /// Whether a filter for its kind or its words takes this quest out.
   pub fn filtered(&self, kinds: &str, terms: &str) -> bool {
      !self.started() && (self.is_kind(kinds) || self.has_term(terms))
   }

   /// Whether `kinds`, a list like `orbs:video, any:console`, covers it.
   fn is_kind(&self, kinds: &str) -> bool {
      let kinds = kinds.split(',').filter_map(Kind::parse).collect::<Vec<_>>();
      if kinds.is_empty() || self.rewards.is_empty() || self.tasks.is_empty() {
         return false;
      }
      self.rewards.iter().all(|reward| {
         let covered = |task: &Task| kinds.iter().any(|kind| kind.covers(reward, task));
         // With any one task enough, a task the list misses still leaves a way
         // to do the quest.
         if self.all_tasks {
            self.tasks.iter().any(covered)
         } else {
            self.tasks.iter().all(covered)
         }
      })
   }

   fn has_term(&self, terms: &str) -> bool {
      let (name, game, publisher) = (
         self.name.to_lowercase(),
         self.game.to_lowercase(),
         self.publisher.to_lowercase(),
      );
      terms.to_lowercase().split(',').any(|term| {
         let term = term.trim();
         let (places, word): (&[&String], &str) = match term.split_once(':') {
            Some(("name" | "quest", word)) => (&[&name], word),
            Some(("game" | "title", word)) => (&[&game], word),
            Some(("pub" | "publisher", word)) => (&[&publisher], word),
            _ => (&[&name, &game, &publisher], term),
         };
         let word = word.trim();
         !word.is_empty() && places.iter().any(|place| place.contains(word))
      })
   }

   /// The task last worked on, with how far it got.
   pub fn progress(&self) -> Option<(&Task, f64)> {
      let last = self
         .status
         .progress
         .iter()
         .filter(|progress| progress.value > 0.0)
         .max_by_key(|progress| progress.updated)?;
      let task = self
         .tasks
         .iter()
         .find(|task| task.kind == last.kind)
         .filter(|task| task.target > 0.0)?;
      Some((task, last.value.min(task.target)))
   }

   /// When its progress last moved.
   pub fn touched(&self) -> u64 {
      self
         .status
         .progress
         .iter()
         .map(|progress| progress.updated)
         .max()
         .unwrap_or(0)
   }

   /// The task the manager shows, preferring one auto-complete can do.
   pub fn primary(&self) -> Option<&Task> {
      self
         .tasks
         .iter()
         .find(|task| supported(&task.kind))
         .or_else(|| self.tasks.first())
   }

   /// Whether auto-complete can finish this quest. An `and` quest needs every
   /// task to be one auto-complete can do.
   pub fn completable(&self) -> bool {
      if self.tasks.is_empty() {
         return false;
      }
      if self.all_tasks {
         self.tasks.iter().all(|task| supported(&task.kind))
      } else {
         self.tasks.iter().any(|task| supported(&task.kind))
      }
   }

   /// Every listed task has to be done.
   pub const fn needs_all(&self) -> bool {
      self.all_tasks
   }

   /// The next supported task that is not yet at its target.
   pub fn next_task(&self) -> Option<&Task> {
      self.tasks.iter().find(|task| {
         supported(&task.kind)
            && !self.task_done(&task.kind)
            && self.progress_of(&task.kind) < task.target.max(1.0)
      })
   }

   /// Records that auto-complete finished `kind`, so an `and` quest can start
   /// the next task before Discord's list catches up.
   pub fn finish_task(&mut self, kind: &str) {
      let target = self
         .tasks
         .iter()
         .find(|task| task.kind == kind)
         .map(|task| task.target.max(1.0))
         .unwrap_or(1.0);
      if let Some(progress) = self
         .status
         .progress
         .iter_mut()
         .find(|progress| progress.kind == kind)
      {
         progress.value = target;
         progress.done = true;
      } else {
         self.status.progress.push(Progress {
            kind:    kind.to_owned(),
            value:   target,
            updated: 0,
            done:    true,
         });
      }
   }

   fn task_done(&self, kind: &str) -> bool {
      self
         .status
         .progress
         .iter()
         .any(|progress| progress.kind == kind && progress.done)
   }

   /// How far `kind` has got, or 0 when Discord has no entry for it.
   pub fn progress_of(&self, kind: &str) -> f64 {
      self
         .status
         .progress
         .iter()
         .find(|progress| progress.kind == kind)
         .map(|progress| progress.value)
         .unwrap_or(0.0)
   }

   /// Where the manager puts this quest, ignoring auto-complete that is
   /// running on top of it.
   pub fn standing(&self, ignored: &[String], now: u64) -> Standing {
      if self.status.claimed.is_some() {
         Standing::Claimed
      } else if self.status.completed.is_some() {
         Standing::Ready
      } else if self.expires.is_some_and(|expires| expires <= now) {
         Standing::Expired
      } else if ignored.contains(&self.id) {
         Standing::Ignored
      } else if self.status.enrolled.is_some() || self.progress().is_some() {
         Standing::Progress
      } else {
         Standing::Available
      }
   }
}

/// Video and desktop play tasks auto-complete can finish. Mobile video is
/// included when the quest is dressed to offer it on desktop.
pub fn supported(kind: &str) -> bool {
   matches!(
      kind,
      "WATCH_VIDEO"
         | "WATCH_VIDEO_ON_MOBILE"
         | "PLAY_ON_DESKTOP"
         | "PLAY_ON_DESKTOP_V2"
         | "PLAY_ON_XBOX"
         | "PLAY_ON_PLAYSTATION"
         | "PLAY_ACTIVITY"
   )
}

pub fn watch_task(kind: &str) -> bool {
   matches!(kind, "WATCH_VIDEO" | "WATCH_VIDEO_ON_MOBILE")
}

/// Where a quest stands in the manager, in the order the list draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
   Running,
   Progress,
   Ready,
   Available,
   Ignored,
   Claimed,
   Expired,
}

impl Standing {
   pub const fn name(self) -> &'static str {
      match self {
         Self::Running => "Auto-Completing",
         Self::Progress => "In Progress",
         Self::Ready => "Ready to Claim",
         Self::Available => "Available",
         Self::Ignored => "Ignored",
         Self::Claimed => "Claimed",
         Self::Expired => "Expired",
      }
   }

   pub const fn rank(self) -> u8 {
      match self {
         Self::Running => 0,
         Self::Progress => 1,
         Self::Ready => 2,
         Self::Available => 3,
         Self::Ignored => 4,
         Self::Claimed => 5,
         Self::Expired => 6,
      }
   }

   /// Claimed, expired and ignored stay off the manager until asked for.
   pub const fn hidden_by_default(self) -> bool {
      matches!(self, Self::Claimed | Self::Expired | Self::Ignored)
   }
}

/// One `reward:task` entry of a filter, `None` for `any`.
struct Kind {
   reward: Option<i64>,
   tasks:  Option<&'static [&'static str]>,
}

impl Kind {
   /// `None` for an entry that names no reward or task there is, so a typo
   /// filters nothing.
   fn parse(entry: &str) -> Option<Self> {
      let (reward, task) = entry.split_once(':')?;
      let reward = match reward.trim().to_ascii_lowercase().as_str() {
         "any" | "*" => None,
         "code" => Some(1),
         "game" => Some(2),
         "collectible" => Some(3),
         "orbs" => Some(4),
         "nitro" => Some(5),
         _ => return None,
      };
      let tasks: Option<&'static [&'static str]> = match task.trim().to_ascii_lowercase().as_str() {
         "any" | "*" => None,
         "video" => Some(&["WATCH_VIDEO"]),
         "mobile-video" => Some(&["WATCH_VIDEO_ON_MOBILE"]),
         "desktop" => Some(&["PLAY_ON_DESKTOP", "PLAY_ON_DESKTOP_V2"]),
         "stream" => Some(&["STREAM_ON_DESKTOP"]),
         "playstation" => Some(&["PLAY_ON_PLAYSTATION"]),
         "xbox" => Some(&["PLAY_ON_XBOX"]),
         "console" => Some(&["PLAY_ON_PLAYSTATION", "PLAY_ON_XBOX"]),
         "activity" => Some(&["PLAY_ACTIVITY"]),
         "activity-achievement" => Some(&["ACHIEVEMENT_IN_ACTIVITY"]),
         "game-achievement" => Some(&["ACHIEVEMENT_IN_GAME"]),
         _ => return None,
      };
      Some(Self { reward, tasks })
   }

   fn covers(&self, reward: &Reward, task: &Task) -> bool {
      self.reward.is_none_or(|kind| kind == reward.kind)
         && self
            .tasks
            .is_none_or(|kinds| kinds.contains(&task.kind.as_str()))
   }
}

pub fn task_name(kind: &str) -> &str {
   match kind {
      "WATCH_VIDEO" => "Watch a video",
      "WATCH_VIDEO_ON_MOBILE" => "Watch a video on mobile",
      "PLAY_ON_DESKTOP" | "PLAY_ON_DESKTOP_V2" => "Play on desktop",
      "STREAM_ON_DESKTOP" => "Stream on desktop",
      "PLAY_ON_PLAYSTATION" => "Play on PlayStation",
      "PLAY_ON_XBOX" => "Play on Xbox",
      "PLAY_ACTIVITY" => "Play an activity",
      "ACHIEVEMENT_IN_ACTIVITY" => "Earn an achievement in an activity",
      "ACHIEVEMENT_IN_GAME" => "Earn an achievement in a game",
      other => other,
   }
}

/// How quests are grouped, and ordered in each group.
pub struct Order {
   pub groups:    Vec<Group>,
   pub unclaimed: Sort,
   pub claimed:   Sort,
   pub ignored:   Sort,
   pub expired:   Sort,
}

impl Order {
   /// The indices of `quests` in the order they go in. Ties keep Discord's.
   pub fn of(&self, quests: &[Quest], ignored: &[String], now: u64) -> Vec<usize> {
      let mut order = Vec::with_capacity(quests.len());
      for &group in &self.groups {
         let mut members = (0..quests.len())
            .filter(|&at| quests[at].group(ignored, now) == group)
            .collect::<Vec<_>>();
         let sort = match group {
            Group::Unclaimed => self.unclaimed,
            Group::Claimed => self.claimed,
            Group::Ignored => self.ignored,
            Group::Expired => self.expired,
         };
         let ends = |at: usize| quests[at].expires.unwrap_or(u64::MAX);
         let claimed = |at: usize| quests[at].status.claimed.unwrap_or(0);
         match sort {
            Sort::Oldest => members.sort_by_key(|&at| quests[at].starts),
            Sort::Newest => members.sort_by_key(|&at| Reverse(quests[at].starts)),
            Sort::EndingSoon => members.sort_by_key(|&at| ends(at)),
            Sort::EndingLate => members.sort_by_key(|&at| Reverse(ends(at))),
            Sort::ClaimedFirst => members.sort_by_key(|&at| claimed(at)),
            Sort::ClaimedLast => members.sort_by_key(|&at| Reverse(claimed(at))),
         }
         order.extend(members);
      }
      order
   }
}

/// `left` milliseconds in its two largest units, like `2d 4h`.
pub fn span(left: u64) -> String {
   let minutes = left / 60_000;
   let (days, hours) = (minutes / 1440, minutes / 60 % 24);
   if days > 0 {
      format!("{days}d {hours}h")
   } else if hours > 0 {
      format!("{hours}h {}m", minutes % 60)
   } else {
      format!("{}m", minutes.max(1))
   }
}

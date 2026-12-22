//! User-started quest auto-complete: video timestamps and play heartbeats.
//! Nothing here starts unless the manager asks.

use std::cell::RefCell;

use crate::{
   quest::{
      Quest,
      supported,
      watch_task,
   },
   sunbird::plugin::{
      discord_write::{
         Write,
         WriteMethod,
         send,
      },
      host::sleep,
      json::Value,
      log::{
         Level,
         write,
      },
   },
};

/// Seconds added to a video timestamp on each step, matching Discord's own
/// player ticks.
const VIDEO_STEP: f64 = 7.0;
const VIDEO_WAIT: u32 = 7_000;
const PLAY_WAIT: u32 = 20_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
   Watch,
   Play,
}

#[derive(Clone)]
pub struct Job {
   pub id:          String,
   pub name:        String,
   pub task:        String,
   pub kind:        Kind,
   pub application: Option<String>,
   pub target:      f64,
   pub raw_target:  f64,
   pub progress:    f64,
   cancelled:       bool,
}

#[derive(Default)]
struct Queue {
   jobs:    Vec<Job>,
   waiting: Vec<String>,
}

thread_local! {
   static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
}

fn warn(what: &str) {
   write(Level::Warn, &format!("questify: {what}"));
}

pub fn job_of(quest: &Quest) -> Option<Job> {
   let task = quest.tasks.iter().find(|task| supported(&task.kind))?;
   let raw = task.target.max(1.0);
   Some(Job {
      id:          quest.id.clone(),
      name:        quest.name.clone(),
      task:        task.kind.clone(),
      kind:        if watch_task(&task.kind) {
         Kind::Watch
      } else {
         Kind::Play
      },
      application: task
         .application
         .clone()
         .or_else(|| quest.application.clone()),
      target:      raw,
      raw_target:  raw,
      progress:    quest.progress_of(&task.kind),
      cancelled:   false,
   })
}

pub fn running(id: &str) -> bool {
   QUEUE.with_borrow(|queue| queue.jobs.iter().any(|job| job.id == id))
}

pub fn queued(id: &str) -> bool {
   QUEUE.with_borrow(|queue| queue.waiting.iter().any(|waiting| waiting == id))
}

pub fn active(id: &str) -> Option<(f64, f64)> {
   QUEUE.with_borrow(|queue| {
      queue
         .jobs
         .iter()
         .find(|job| job.id == id)
         .map(|job| (job.progress, job.target))
   })
}

pub fn busy() -> bool {
   QUEUE.with_borrow(|queue| !queue.jobs.is_empty() || !queue.waiting.is_empty())
}

/// Starts `job` now, or queues it when another job is already running.
pub fn start(job: Job) -> Result<bool, String> {
   if running(&job.id) {
      return Err(format!("Already auto-completing {}.", job.name));
   }
   let id = job.id.clone();
   QUEUE.with_borrow_mut(|queue| {
      queue.waiting.retain(|waiting| waiting != &id);
      if queue.jobs.is_empty() {
         queue.jobs.push(job);
      } else {
         queue.waiting.push(id.clone());
      }
   });
   Ok(running(&id))
}

pub fn enqueue(id: String) {
   QUEUE.with_borrow_mut(|queue| {
      if !queue.jobs.iter().any(|job| job.id == id) && !queue.waiting.contains(&id) {
         queue.waiting.push(id);
      }
   });
}

pub fn take_waiting() -> Option<String> {
   QUEUE.with_borrow_mut(|queue| {
      if queue.waiting.is_empty() {
         None
      } else {
         Some(queue.waiting.remove(0))
      }
   })
}

/// Stops `id` if it is running or queued. Play jobs send a terminal heartbeat.
pub async fn stop(id: &str) -> bool {
   let (queued, job) = QUEUE.with_borrow_mut(|queue| {
      let before = queue.waiting.len();
      queue.waiting.retain(|waiting| waiting != id);
      let queued = before != queue.waiting.len();
      let job = queue.jobs.iter().position(|job| job.id == id).map(|at| {
         let mut job = queue.jobs.remove(at);
         job.cancelled = true;
         job
      });
      (queued, job)
   });
   if let Some(job) = job {
      if job.kind == Kind::Play {
         let _ = heartbeat(&job, true).await;
      }
      return true;
   }
   queued
}

pub async fn stop_all() {
   let jobs = QUEUE.with_borrow_mut(|queue| {
      queue.waiting.clear();
      std::mem::take(&mut queue.jobs)
   });
   for job in jobs {
      if job.kind == Kind::Play {
         let _ = heartbeat(&job, true).await;
      }
   }
}

pub enum Step {
   Running,
   Done { id: String, name: String },
   Failed { name: String },
   Idle,
}

/// One video timestamp or play heartbeat for the job running now.
pub async fn step() -> Step {
   let Some(mut job) = QUEUE.with_borrow(|queue| queue.jobs.first().cloned()) else {
      return Step::Idle;
   };
   if job.cancelled {
      return Step::Idle;
   }
   let outcome = match job.kind {
      Kind::Watch => watch_step(&mut job).await,
      Kind::Play => play_step(&mut job).await,
   };
   match outcome {
      Ok(true) => {
         QUEUE.with_borrow_mut(|queue| {
            queue.jobs.retain(|running| running.id != job.id);
         });
         if job.kind == Kind::Play {
            let _ = heartbeat(&job, true).await;
         }
         Step::Done {
            id:   job.id,
            name: job.name,
         }
      },
      Ok(false) => {
         QUEUE.with_borrow_mut(|queue| {
            if let Some(running) = queue.jobs.iter_mut().find(|running| running.id == job.id) {
               running.progress = job.progress;
            }
         });
         Step::Running
      },
      Err(err) => {
         warn(&err);
         QUEUE.with_borrow_mut(|queue| {
            queue.jobs.retain(|running| running.id != job.id);
         });
         Step::Failed { name: job.name }
      },
   }
}

pub async fn wait_step(kind: Kind) {
   sleep(match kind {
      Kind::Watch => VIDEO_WAIT,
      Kind::Play => PLAY_WAIT,
   })
   .await;
}

pub fn current_kind() -> Option<Kind> {
   QUEUE.with_borrow(|queue| queue.jobs.first().map(|job| job.kind))
}

async fn watch_step(job: &mut Job) -> Result<bool, String> {
   let next = (job.progress + VIDEO_STEP).min(job.raw_target);
   let reached = next >= job.target;
   let post = if reached { job.raw_target } else { next };
   let answer = send(Write {
      method: WriteMethod::Post,
      path:   format!("/quests/{}/video-progress", job.id),
      body:   Some(format!("{{\"timestamp\":{post}}}")),
   })
   .await
   .map_err(|err| format!("video progress: {}", err.name()))?;
   if !(200..300).contains(&answer.status) {
      return Err(format!(
         "video progress: Discord answered {}",
         answer.status
      ));
   }
   job.progress = post;
   Ok(reached || job.progress >= job.raw_target)
}

async fn play_step(job: &mut Job) -> Result<bool, String> {
   let answer = heartbeat(job, false).await?;
   if let Some(json) = Value::parse(&answer) {
      if json.get("completed_at").and_then(|at| at.text()).is_some() {
         job.progress = job.target;
         return Ok(true);
      }
      if let Some(progress) = json.get("progress")
         && let Some(entry) = progress.get(&job.task)
         && let Some(value) = entry.get("value").and_then(|value| value.number())
      {
         job.progress = value;
      } else {
         job.progress += 20.0;
      }
   } else {
      job.progress += 20.0;
   }
   Ok(job.progress >= job.target)
}

async fn heartbeat(job: &Job, terminal: bool) -> Result<String, String> {
   let mut body = String::from("{");
   if let Some(application) = &job.application {
      body.push_str(&format!("\"application_id\":\"{application}\","));
   }
   if terminal {
      body.push_str("\"stream_key\":\"call:0:1\",");
   }
   body.push_str(&format!("\"terminal\":{terminal}}}"));
   let answer = send(Write {
      method: WriteMethod::Post,
      path:   format!("/quests/{}/heartbeat", job.id),
      body:   Some(body),
   })
   .await
   .map_err(|err| format!("heartbeat: {}", err.name()))?;
   if !(200..300).contains(&answer.status) {
      return Err(format!("heartbeat: Discord answered {}", answer.status));
   }
   Ok(answer.body)
}

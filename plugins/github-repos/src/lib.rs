// Original authors: talhakf (1140716160560676976), Panniku
// (703634705152606318), Benjii (463702169443368970)
//
// GitHubRepos for Pandacord, a port of GitHubRepos
// https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/githubRepos
//
// Original: Vencord, a modification for Discord's desktop app
// Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
//
// Written in December 2026 for Pandacord, and converted to Rust later that
// month. It does what the original's description says, but none of the
// original's code is used.
//
// This program is free software: you can redistribute it and/or modify it under
// the terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version. It is distributed WITHOUT ANY WARRANTY; see the LICENSE file.

#[path = "../../shared/base.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod base;
#[path = "../../shared/discord.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod discord;
#[path = "../../shared/pages.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod pages;
#[path = "../../shared/web.rs"]
#[allow(dead_code, reason = "each plugin uses its own part")]
mod web;

use std::{
   cell::RefCell,
   collections::HashMap,
};

use base::{
   encode,
   items,
   truthy,
};
use exports::sunbird::plugin::ui_handler::Event as UiEvent;
use pages::{
   Block,
   Entry,
   act,
   say,
};
use sunbird::plugin::{
   types::Place,
   ui::{
      open_url,
      toast,
   },
};

const HEADERS: [(&str, &str); 2] = [
   ("User-Agent", "phoenix-plugin"),
   ("Accept", "application/vnd.github+json"),
];

#[derive(Clone)]
struct Repo {
   name:        String,
   language:    Option<String>,
   description: Option<String>,
   stars:       u64,
   url:         String,
}

thread_local! {
   /// What GitHub answered, by its name for the person.
   static REPOS: RefCell<HashMap<String, Vec<Repo>>> = RefCell::default();
}

async fn repos(name: &str) -> Option<Vec<Repo>> {
   if let Some(held) = REPOS.with_borrow(|repos| repos.get(name).cloned()) {
      return Some(held);
   }
   let url = format!(
      "https://api.github.com/users/{}/repos?sort=pushed&per_page=30",
      encode(name)
   );
   let mut found = web::json(&url, &HEADERS)
      .await?
      .items()
      .iter()
      .filter(|repo| !truthy(repo, "fork"))
      .filter_map(|repo| {
         Some(Repo {
            name:        base::text(repo, "name")?,
            language:    base::text(repo, "language"),
            description: base::text(repo, "description"),
            stars:       base::id(repo, "stargazers_count").unwrap_or(0),
            url:         base::text(repo, "html_url")?,
         })
      })
      .collect::<Vec<_>>();
   found.sort_by_key(|repo| std::cmp::Reverse(repo.stars));
   found.truncate(10);
   REPOS.with_borrow_mut(|repos| repos.insert(name.to_owned(), found.clone()));
   Some(found)
}

fn entry(repo: Repo) -> Block {
   let stars = format!("{} stars", repo.stars);
   Block::Entry(Entry {
      title: repo.name,
      subtitle: repo
         .language
         .map_or_else(|| stars.clone(), |language| format!("{language}, {stars}")),
      text: repo.description.unwrap_or_default(),
      actions: vec![act("Open", move || {
         let url = repo.url.clone();
         async move {
            if open_url(&url).is_err() {
               toast("Could not open it");
            }
         }
      })],
      ..Entry::default()
   })
}

async fn blocks(user: u64) -> Vec<Block> {
   let path = format!("/users/{user}/profile?with_mutual_guilds=false");
   let Ok(profile) = discord::read(&path).await else {
      return vec![say("Could not load this profile.")];
   };
   let name = items(&profile, "connected_accounts")
      .iter()
      .find(|account| base::text(account, "type").as_deref() == Some("github"))
      .and_then(|account| base::text(account, "name"));
   let Some(name) = name else {
      return vec![say("They have not linked a GitHub account.")];
   };
   match repos(&name).await {
      None => vec![say("GitHub did not answer. Try again later.")],
      Some(repos) if repos.is_empty() => {
         vec![say(format!("{name} has no public repositories."))]
      },
      Some(repos) => repos.into_iter().map(entry).collect(),
   }
}

struct GithubRepos;

#[sunbird_sdk::plugin(
   grants: [discord_read, http],
   description: "Adds GitHub Repos to the message menu, which lists the public repositories of the person who wrote it.",
   version: "0.2.0",
   author: "talhakf, Panniku, Benjii",
   platform: "desktop",
   warning: "Experimental, not tested on live Discord yet.",
)]
impl Plugin for GithubRepos {
   async fn init() -> Result<(), String> {
      pages::add(0_u32, "GitHub Repos")
   }

   async fn ui_event(tag: u32, event: UiEvent, _place: Place) {
      match event {
         UiEvent::Opened(user) => pages::show(user, blocks(user).await),
         event => pages::event(tag, &event).await,
      }
   }
}

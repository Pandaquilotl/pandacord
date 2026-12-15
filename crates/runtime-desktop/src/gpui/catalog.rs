//! The Plugin Catalog tab: the site's plugins and those of the repositories
//! the user added, with their install buttons.

use std::collections::HashMap;

use phoenix_runtime::{
   repos::{
      self,
      Fetch,
      Repo,
   },
   update::{
      self,
      Catalog,
      Listed,
   },
};

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   CatalogGroup,
   DesktopCompat,
   Installed,
   RawDiv,
   SWITCH_FN_VTBL,
   UiState,
   matches_query,
   register_action,
};

/// The filters, the user's repositories, then the site's plugins and theirs
/// as a grid of cards, each with its install button.
pub(super) fn render_tab(
   b: &Builder,
   root: RawDiv,
   installed: &HashMap<String, Option<String>>,
   ui: &UiState,
   search: Option<crate::modal::PageField>,
) -> RawDiv {
   const GROUPS: [Option<CatalogGroup>; 4] = [
      None,
      Some(CatalogGroup::Desktop),
      Some(CatalogGroup::Partial),
      Some(CatalogGroup::Other),
   ];
   let dropdown = super::page::Dropdown {
      label:   CatalogGroup::label(ui.catalog_filter),
      open:    ui.catalog_filter_open,
      toggle:  Action::ToggleCatalogFilterMenu,
      options: GROUPS
         .into_iter()
         .map(|group| {
            (
               CatalogGroup::label(group),
               group == ui.catalog_filter,
               Action::SetCatalogFilter(group),
            )
         })
         .collect(),
   };
   let mut buttons = b.h_row(6.0, false);
   buttons = b.push_button(
      buttons,
      "pandacord-catalog-add-repo",
      "+ Repository",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::AddRepository,
   );
   buttons = b.push_button(
      buttons,
      "pandacord-catalog-refresh",
      "Refresh",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::RefreshCatalog,
   );
   let mut actions = b.h_row(12.0, false);
   actions = hide_installed(b, actions, ui.catalog_installed);
   actions = b.push_div(actions, buttons);
   let (mut root, query) = super::page::toolbar(b, root, search, &dropdown, actions);

   repos::fetch_all(false);
   let added = repos::list();
   if !added.is_empty() {
      root = b.push_div(root, repositories(b, &added));
   }

   let (root, official) = official_items(b, root);
   let listed = added.iter().flat_map(|repo| {
      match &repo.state {
         Fetch::Loaded(items) => items.as_slice(),
         Fetch::Unfetched | Fetch::Loading | Fetch::Failed(_) => &[],
      }
   });
   let mut items = official.iter().chain(listed).peekable();
   if items.peek().is_none() && official.is_empty() {
      return root;
   }

   // A plugin counts as this entry's only when it came from the same
   // catalog, so the official card of a plugin installed from a repository
   // still offers the official one.
   let sources = repos::sources();
   let cards = items
      .filter(|item| {
         ui.catalog_filter
            .is_none_or(|group| CatalogGroup::of(item) == group)
            && matches_query(&item.name, Some(&search_text(item)), &query)
      })
      .filter_map(|item| {
         let running = installed.get(&item.name);
         let ours = running.is_some() && sources.get(&item.name) == item.repo.as_ref();
         let update = ours && has_update(item, running.and_then(Option::as_deref));
         (!ours || update || ui.catalog_installed == Installed::Shown)
            .then(|| item_card(b, item, ours, update))
      })
      .collect();
   b.push_div(
      root,
      super::plugins::grid(
         b,
         "Plugin Catalog",
         cards,
         "No plugins match the current filters.",
      ),
   )
}

/// Adds the Hide Installed tick box to `row`, or on a build without
/// Discord's `Checkbox` a button that does the same.
fn hide_installed(b: &Builder, row: RawDiv, installed: Installed) -> RawDiv {
   const ID: &str = "pandacord-catalog-hide-installed";
   let (hidden, press) = match installed {
      Installed::Shown => (false, Action::SetCatalogInstalled(Installed::Hidden)),
      Installed::Hidden => (true, Action::SetCatalogInstalled(Installed::Shown)),
   };
   if b.sym.div_push_any.is_some()
      && let Some(mut tick) = super::hosted::checkbox(
         ID,
         "Hide Installed",
         hidden,
         &raw const SWITCH_FN_VTBL,
         register_action(press.clone()),
      )
   {
      let mut wrap = b.h_row(0.0, false);
      if b.push_any(&mut wrap, &mut tick) {
         return b.push_div(row, wrap);
      }
   }
   b.push_button(
      row,
      ID,
      if hidden {
         "Show Installed"
      } else {
         "Hide Installed"
      },
      BtnVariant::Secondary,
      BtnSize::Small,
      press,
   )
}

/// The site's plugins, or under `root` a card saying why there are none yet.
/// One unreachable catalog leaves the others listed.
fn official_items(b: &Builder, root: RawDiv) -> (RawDiv, Vec<Listed>) {
   let catalog = update::catalog();
   if matches!(catalog, Catalog::Unfetched) {
      update::fetch_catalog();
   }
   match catalog {
      Catalog::Unfetched | Catalog::Loading => {
         let mut message = b.card(8.0, 14.0, 8.0, 0.18);
         message = b.push_div(
            message,
            b.text_block(
               "Fetching catalog...",
               "Loading the plugin list.",
            ),
         );
         (b.push_div(root, message), Vec::new())
      },
      Catalog::Failed(err) => {
         let mut message = b.card(8.0, 14.0, 8.0, 0.22);
         message = b.push_div(
            message,
            b.action_row(
               "pandacord-catalog-retry",
               "Could not reach catalog",
               &err,
               "Retry",
               BtnVariant::Primary,
               BtnSize::Small,
               Action::RefreshCatalog,
            ),
         );
         (b.push_div(root, message), Vec::new())
      },
      Catalog::Loaded(items) => (root, items),
   }
}

/// The repositories the user added, each with what its last fetch found and
/// a button that removes it.
fn repositories(b: &Builder, added: &[Repo]) -> RawDiv {
   let mut card = b.card(10.0, 14.0, 8.0, 0.22);
   card = b.push_div(
      card,
      b.text_block(
         "Plugin Repositories",
         "Pandacord does not review plugins from these. Install only from people you trust.",
      ),
   );
   for (index, repo) in added.iter().enumerate() {
      let label = repo.label();
      let (status, color) = match &repo.state {
         Fetch::Unfetched | Fetch::Loading => ("Loading...".to_owned(), b.theme.muted),
         Fetch::Loaded(items) => {
            (
               format!(
                  "{} plugin{}",
                  items.len(),
                  if items.len() == 1 { "" } else { "s" }
               ),
               b.theme.muted,
            )
         },
         Fetch::Failed(err) => (format!("Could not load: {err}"), b.theme.danger),
      };
      let mut text = b.v_stack(2.0);
      match (
         b.text_line_weighted(&label, b.theme.text, 14.0, Some(600.0)),
         b.text_line(&status, color, 13.0),
      ) {
         (Some(title), Some(line)) => {
            text = b.push_div(text, title);
            text = b.push_div(text, line);
         },
         _ => text = b.push_div(text, b.text_block(&label, &status)),
      }
      b.style_div(&mut text, |s| {
         s.length(s.at.min_size[0], super::gpui_px(0.0));
         s.float(s.at.flex_shrink, 1.0);
      });
      let mut row = b.h_row(12.0, true);
      row = b.push_div(row, text);
      row = b.push_button(
         row,
         &format!("pandacord-repo-remove-{index}"),
         "Remove",
         BtnVariant::Critical,
         BtnSize::Small,
         Action::RemoveRepository(repo.url.clone()),
      );
      card = b.push_div(card, row);
   }
   card
}

/// A listed plugin's card: its name, description and note, and its install
/// button over its desktop support and, for a repository's, a warning that
/// it is not official.
/// What the search box matches besides the name: the description, author and
/// tags.
fn search_text(item: &Listed) -> String {
   let originals = item
      .original_authors
      .iter()
      .map(|credit| credit.name.as_str())
      .collect::<Vec<_>>();
   format!(
      "{} {} {} {}",
      item.description,
      item.author.as_deref().unwrap_or_default(),
      originals.join(" "),
      item.tags.join(" ")
   )
}

/// Whether the catalog lists a newer version than the `running` one.
fn has_update(item: &Listed, running: Option<&str>) -> bool {
   matches!(
      (item.version.as_deref(), running),
      (Some(listed), Some(running)) if update::newer_version(listed, running) == Some(true)
   )
}

/// A piece of the line under a card's description.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
   Plain(String),
   /// Someone's name, with the address of their profile when known.
   Name(String, Option<String>),
}

/// The "by author · vX" line under a card's description, naming who wrote the
/// original for a port. The search box still finds a plugin by its tags.
fn byline(item: &Listed) -> Vec<Piece> {
   /// How many names a card has room for.
   const NAMED: usize = 4;
   let mut line = Vec::new();
   let more = item.original_authors.len().saturating_sub(NAMED);
   let last = item.original_authors.len().min(NAMED).saturating_sub(1);
   for (at, credit) in item.original_authors.iter().take(NAMED).enumerate() {
      if at == 0 {
         line.push(Piece::Plain("Original by".to_owned()));
      }
      let comma = if at < last { "," } else { "" };
      line.push(Piece::Name(format!("{}{comma}", credit.name), credit.profile()));
   }
   if more > 0 {
      line.push(Piece::Plain(format!("+{more} more")));
   }
   if line.is_empty()
      && let Some(author) = &item.author
   {
      line.push(Piece::Plain("by".to_owned()));
      line.push(Piece::Name(author.clone(), None));
   }
   if let Some(version) = &item.version {
      let dot = if line.is_empty() { "" } else { "\u{b7} " };
      line.push(Piece::Plain(format!("{dot}v{version}")));
   }
   line
}

/// Draws [`byline`] in small print, wrapping between names. Names are bold,
/// and those with a profile open it when pressed.
fn draw_byline(b: &Builder, pieces: &[Piece]) -> Option<RawDiv> {
   const FLEX_WRAP: u8 = 1;
   let mut row = b.h_row(4.0, false);
   b.style_div(&mut row, |s| s.set(s.at.flex_wrap, FLEX_WRAP));
   let link = crate::markup::palette().link;
   for piece in pieces {
      let drawn = match piece {
         Piece::Plain(text) => b.text_line(text, b.theme.muted, 12.0)?,
         Piece::Name(name, profile) => {
            let color = if profile.is_some() { link } else { b.theme.text };
            let name = b.text_line_weighted(name, color, 12.0, Some(700.0))?;
            match profile {
               Some(url) => b.clickable(name, Action::OpenLink(url.clone())),
               None => name,
            }
         },
      };
      row = b.push_div(row, drawn);
   }
   Some(row)
}

fn item_card(b: &Builder, item: &Listed, installed: bool, update: bool) -> RawDiv {
   let mut desc = item.description.clone();
   let compat = b.compat_badge(DesktopCompat::of(&item.name, &item.platform));
   let unofficial = item
      .repo
      .as_deref()
      .filter(|repo| !repos::is_builtin(repo))
      .map(|repo| {
         let label = format!("Unofficial repository: {}", repos::label(repo));
         let chip = b.chip(&label, b.theme.danger, 0.16);
         // Without the styled line, the description carries the warning.
         if chip.is_none() {
            desc = format!("{label} · {desc}");
         }
         chip
      });
   let badge = match (compat, unofficial.flatten()) {
      (Some(compat), Some(chip)) => {
         let mut row = b.h_row(6.0, false);
         row = b.push_div(row, chip);
         Some(b.push_div(row, compat))
      },
      (compat, chip) => chip.or(compat),
   };
   let mut text = super::plugins::card_text(b, &item.name, &desc, None);
   if let Some(note) = item.warning.as_deref().filter(|note| !note.is_empty()) {
      text = super::plugins::card_line(b, text, &format!("Note: {note}"));
   }
   let line = byline(item);
   if !line.is_empty()
      && let Some(line) = draw_byline(b, &line)
   {
      text = b.push_div(text, line);
   }
   if let Some(badge) = badge {
      text = b.push_div(text, badge);
   }

   let variant = if installed && !update {
      BtnVariant::Secondary
   } else {
      BtnVariant::Primary
   };
   // Nothing this platform cannot run offers an install.
   let mut controls = b.h_row(8.0, false);
   if item.platform.supported() {
      controls = b.push_button(
         controls,
         &format!("pandacord-cat-{}", item.name),
         match (installed, update) {
            (_, true) => "Update",
            (true, false) => "Reinstall",
            (false, false) => "Install",
         },
         variant,
         BtnSize::Small,
         item.repo.as_ref().map_or_else(
            || Action::InstallCatalog(item.name.clone()),
            |repo| Action::InstallFromRepo(repo.clone(), item.name.clone()),
         ),
      );
   }
   super::plugins::frame(b, text, controls)
}

#[cfg(test)]
mod tests {
   use super::*;

   fn listed(version: Option<&str>) -> Listed {
      serde_json::from_value(serde_json::json!({
         "name": "silent-typing",
         "description": "Hides your typing.",
         "author": "Pandacord",
         "tags": ["privacy", "chat"],
         "version": version,
      }))
      .unwrap()
   }

   #[test]
   fn offers_an_update_only_for_a_newer_listed_version() {
      assert!(has_update(&listed(Some("1.1.0")), Some("1.0.0")));
      assert!(!has_update(&listed(Some("1.0.0")), Some("1.0.0")));
      assert!(!has_update(&listed(Some("0.9.0")), Some("1.0.0")));
      assert!(!has_update(&listed(None), Some("1.0.0")));
      assert!(!has_update(&listed(Some("2.0.0")), None));
      assert!(!has_update(&listed(Some("two")), Some("1.0.0")));
   }

   #[test]
   fn the_byline_names_author_and_version_and_search_finds_tags() {
      let item = listed(Some("1.2.0"));
      let plain = |text: &str| Piece::Plain(text.to_owned());
      let name = || Piece::Name("Pandacord".to_owned(), None);
      assert_eq!(byline(&item), [plain("by"), name(), plain("\u{b7} v1.2.0")]);
      assert!(search_text(&item).contains("privacy"));
      assert_eq!(byline(&listed(None)), [plain("by"), name()]);
   }

   #[test]
   fn a_port_credits_the_original_authors_and_links_their_profiles() {
      let credit = |name: &str, id: Option<&str>| {
         update::Credit {
            name: name.to_owned(),
            id:   id.map(str::to_owned),
         }
      };
      let mut item = listed(None);
      item.original_authors = vec![credit("V", Some("343383572805058560")), credit("rini", None)];
      assert_eq!(byline(&item), [
         Piece::Plain("Original by".to_owned()),
         Piece::Name(
            "V,".to_owned(),
            Some("https://discord.com/users/343383572805058560".to_owned())
         ),
         Piece::Name("rini".to_owned(), None),
      ]);
      assert!(search_text(&item).contains("rini"));

      item.original_authors = vec![credit("a", None); 6];
      assert_eq!(byline(&item).last(), Some(&Piece::Plain("+2 more".to_owned())));
      assert_eq!(byline(&item).len(), 6);
   }
}

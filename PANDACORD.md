# Pandacord

Pandacord is a fork of [Sunbird](https://github.com/sunbird-tools/sunbird), a runtime for Discord Phoenix, the
native desktop client. It adds its own launcher and runtime, a theme browser, built-in plugin sources and an
installer window. It is not Sunbird and is not made by or endorsed by Sunbird's authors. Sunbird's name and
trademarks are not used.

## License

Like Sunbird, Pandacord is under the European Union Public Licence v1.2 (see `LICENSE`). Anyone who has the
runtime or launcher from Pandacord's site can get the matching source here: the site's `version.json` names the
build, which is the `<date>-<hash>` of a commit in this repository.

## What is different from Sunbird

- Named Pandacord: the launcher, its folders (`%LOCALAPPDATA%\Pandacord`, `DiscordPhoenix\pandacord`) and the
  Start Menu entries. A first start moves an old `Sunbird` install over.
- **Its own update site**, `xbandaku.github.io/pandacord-runtime`, for the runtime (`phoenix.dll`) and launcher.
  Nothing from Sunbird's site is used for them. Plugins still come from Sunbird's official catalog and from any
  repository the user adds. `scripts/publish-runtime.py` builds the site.
- A theme browser on the Themes tab, backed by Ultracord's public index with SHA-256 checks.
- Plugin catalog cards that show author, version and tags, and an Update button.
- `xBandaku/pandacord-plugins` as a built-in plugin repository, added once and removable.
- `Pandacord.exe --manage`, an installer window. `--switch phoenix|stock` switches between Discord Phoenix and a
  standard Discord without removing either.

## Building

See `AGENTS.md`. The Windows runtime and launcher are `cargo build --release -p phoenix-loader -p phoenix-inject`.

## Publishing a runtime

    python scripts/publish-runtime.py --dll phoenix.dll --launcher phoenix-inject.exe --out site

then serve `site` over https at the address named in `crates/inject/src/main.rs` and
`crates/runtime/src/update.rs`.

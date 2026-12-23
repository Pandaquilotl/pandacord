# Pandacord

A launcher, plugin runtime and theme browser for Discord Phoenix, the native desktop client. Windows only for now.

- Its own plugins built in, all off until you turn them on, and more in JavaScript or WebAssembly from any repository
  you add.
- Themes, with a browser on the Themes tab that checks each download's SHA-256.
- Modify or Uninstall on Pandacord in Windows' installed apps opens the installer window, as `Pandacord.exe --manage`
  does. `--switch phoenix|stock` switches between Discord Phoenix and standard Discord without removing either.
- The installer window can also load Pandacord inside Discord, off until you turn it on. It changes one byte of your
  `Discord.exe` and puts a `version.dll` beside it, so Pandacord loads whichever way Discord is opened. It only does so
  on Discord Stable versions Pandacord supports, and turning it off or uninstalling undoes both.

The launcher and runtime update from `pandaquilotl.github.io/pandacord-runtime`. The site's `version.json` names the build
as `<date>-<hash>`, and the hash is a commit in this repository.

## Building

With [binaryen](https://github.com/WebAssembly/binaryen/releases)'s `wasm-opt` on PATH, pack the plugins into an empty
folder:

    cargo build --release -p plugin-pack
    python scripts/carry-plugins.py --packer target/release/plugin-pack --out carried

Build the loader and launcher with `PANDACORD_CARRY` set to that folder. Without it the loader carries no plugins:

    cargo build --release -p phoenix-loader -p phoenix-inject -p pandacord-version

Then build the update site with:

    python scripts/publish-runtime.py --dll phoenix.dll --launcher phoenix-inject.exe --version-dll pandacord_version.dll --plugins carried --out site

See `AGENTS.md` for how the code is laid out.

## License

European Union Public Licence v1.2, see `LICENSE`. Pandacord is a modified version of
[Sunbird](https://github.com/sunbird-tools/sunbird), changed since December 2026, and is not made or endorsed by its
authors. The plugin interface keeps its original `sunbird:plugin` name so existing plugins still load.

Plugins whose source names the GNU General Public License are under GPL-3.0-or-later instead, see `LICENSE-GPL`.
`CREDITS.md` lists the Vencord and Equicord plugins they follow.

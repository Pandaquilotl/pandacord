# Pandacord

A launcher, plugin runtime and theme browser for Discord Phoenix, the native desktop client. Windows only for now.

- Plugins in JavaScript or WebAssembly, from `Pandaquilotl/pandacord-plugins` or any repository you add.
- Themes, with a browser on the Themes tab that checks each download's SHA-256.
- `Pandacord.exe --manage` opens the installer window. `--switch phoenix|stock` switches between Discord Phoenix and
  standard Discord without removing either.

The launcher and runtime update from `pandaquilotl.github.io/pandacord-runtime`. The site's `version.json` names the build
as `<date>-<hash>`, and the hash is a commit in this repository.

## Building

`cargo build --release -p phoenix-loader -p phoenix-inject`, then build the update site with:

    python scripts/publish-runtime.py --dll phoenix.dll --launcher phoenix-inject.exe --out site

See `AGENTS.md` for how the code is laid out.

## License

European Union Public Licence v1.2, see `LICENSE`. Pandacord is a modified version of
[Sunbird](https://github.com/sunbird-tools/sunbird), changed since December 2026, and is not made or endorsed by its
authors. The plugin interface keeps its original `sunbird:plugin` name so existing plugins still load.

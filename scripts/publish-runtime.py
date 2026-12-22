"""Builds Pandacord's update site from a built loader and launcher.

The launcher and the runtime read `version.json`, then download the loader and launcher from
`plugins/` and check them against the CRC-32s it lists. Serve the folder this writes over https
(GitHub Pages does) at the address in `SITE` in `crates/inject/src/main.rs` and `ASSETS` in
`crates/runtime/src/update.rs`.

    python scripts/publish-runtime.py --dll phoenix.dll --launcher phoenix-inject.exe --plugins carried --out site

`carried` is the folder `scripts/carry-plugins.py` wrote and the loader was built with.
"""

import argparse
import json
import re
import zlib
from pathlib import Path

LOADER_ASSET = "phoenix-windows-x86_64.dll"
LAUNCHER_ASSET = "pandacord-windows-x86_64.exe"


def crc32(data: bytes) -> int:
    return zlib.crc32(data) & 0xFFFFFFFF


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--dll", required=True, type=Path, help="the built phoenix.dll")
    parser.add_argument("--launcher", required=True, type=Path, help="the built launcher .exe")
    parser.add_argument("--plugins", required=True, type=Path, help="the plugins the loader carries")
    parser.add_argument("--out", required=True, type=Path, help="the folder to write the site to")
    args = parser.parse_args()

    dll = args.dll.read_bytes()
    launcher = args.launcher.read_bytes()
    if not dll.startswith(b"MZ") or not launcher.startswith(b"MZ"):
        raise SystemExit("both files must be Windows executables")
    # A loader built without PANDACORD_CARRY runs, and would take everyone's plugins away.
    carried = {path.stem: path.read_bytes() for path in args.plugins.glob("*.wasm")}
    missing = sorted(name for name, code in carried.items() if code not in dll)
    if not carried or missing:
        raise SystemExit(f"the loader does not carry {missing or 'any plugins'}")
    # `<UTC commit date>-<short hash>`, as build.rs stamps it. The DLL also holds the bare text
    # `phoenix-version:`, which is not a marker, so only the full shape counts.
    found = set(re.findall(rb"phoenix-version:(\d{4}\.\d{2}\.\d{2}\.\d{4}-[0-9a-f]{7,40});", dll))
    if len(found) != 1:
        raise SystemExit(f"expected one version marker in the DLL, found {len(found)}")
    version = found.pop().decode()

    plugins = args.out / "plugins"
    plugins.mkdir(parents=True, exist_ok=True)
    (plugins / LOADER_ASSET).write_bytes(dll)
    (plugins / LAUNCHER_ASSET).write_bytes(launcher)
    manifest = {
        "loader": version,
        "loader_crcs": {LOADER_ASSET: crc32(dll)},
        "launcher_crcs": {LAUNCHER_ASSET: crc32(launcher)},
        "plugins": {},
    }
    (args.out / "version.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf8", newline="\n")
    # The loader carries Pandacord's plugins, so the site lists none.
    (plugins / "index.json").write_text("[]\n", encoding="utf8", newline="\n")
    # The Discord builds this runtime is tested with.
    builds = Path(__file__).resolve().parent.parent / "web" / "discord.json"
    (args.out / "discord.json").write_bytes(builds.read_bytes())
    (args.out / ".nojekyll").write_text("", encoding="utf8")
    (args.out / "index.html").write_text(
        "<!doctype html><meta charset=utf-8><title>Pandacord runtime</title>"
        f"<p>Pandacord's runtime, version {version}. Pandacord downloads it from here.</p>\n",
        encoding="utf8",
        newline="\n",
    )
    print(f"loader {version}: {len(dll):,} bytes, crc {manifest['loader_crcs'][LOADER_ASSET]}")
    print(f"carried: {len(carried)} plugins")
    print(f"launcher: {len(launcher):,} bytes, crc {manifest['launcher_crcs'][LAUNCHER_ASSET]}")


if __name__ == "__main__":
    main()

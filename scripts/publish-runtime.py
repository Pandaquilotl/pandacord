"""Builds Pandacord's update site from a built loader and launcher.

The launcher and the runtime read `version.json`, then download the loader and launcher from
`plugins/` and check them against the CRC-32s it lists. Serve the folder this writes over https
(GitHub Pages does) at the address in `SITE` in `crates/inject/src/main.rs` and `LOADER_SITE` in
`crates/runtime/src/update.rs`.

    python scripts/publish-runtime.py --dll phoenix.dll --launcher phoenix-inject.exe --out site
"""

import argparse
import json
import re
import zlib
from pathlib import Path

LOADER_ASSET = "phoenix-windows-x86_64.dll"
LAUNCHER_ASSET = "sunbird-windows-x86_64.exe"


def crc32(data: bytes) -> int:
    return zlib.crc32(data) & 0xFFFFFFFF


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--dll", required=True, type=Path, help="the built phoenix.dll")
    parser.add_argument("--launcher", required=True, type=Path, help="the built launcher .exe")
    parser.add_argument("--out", required=True, type=Path, help="the folder to write the site to")
    args = parser.parse_args()

    dll = args.dll.read_bytes()
    launcher = args.launcher.read_bytes()
    if not dll.startswith(b"MZ") or not launcher.startswith(b"MZ"):
        raise SystemExit("both files must be Windows executables")
    marker = re.search(rb"phoenix-version:([^;]+);", dll)
    if not marker:
        raise SystemExit("the DLL carries no version marker, so it is not a Pandacord loader")
    version = marker[1].decode()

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
    (args.out / ".nojekyll").write_text("", encoding="utf8")
    (args.out / "index.html").write_text(
        "<!doctype html><meta charset=utf-8><title>Pandacord runtime</title>"
        f"<p>Pandacord's runtime, version {version}. Pandacord downloads it from here.</p>\n",
        encoding="utf8",
        newline="\n",
    )
    print(f"loader {version}: {len(dll):,} bytes, crc {manifest['loader_crcs'][LOADER_ASSET]}")
    print(f"launcher: {len(launcher):,} bytes, crc {manifest['launcher_crcs'][LAUNCHER_ASSET]}")


if __name__ == "__main__":
    main()

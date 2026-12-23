"""Packs the plugins Pandacord carries inside its loader.

Builds every plugin in `plugins/` that Pandacord offers with `plugin-pack` into the folder `--out`
names, one `<name>.wasm` each. Build the loader with `PANDACORD_CARRY` set to that folder to have it
carry them, and pass the folder to `scripts/publish-runtime.py`, which checks that it does. Needs
binaryen's `wasm-opt` on PATH.

    cargo build --release -p plugin-pack
    python scripts/carry-plugins.py --packer target/release/plugin-pack --out carried
"""

import argparse
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# In the repository, but never offered to Pandacord's users.
LEFT_OUT = {
    "desktop-themes",
    "font-changer",
    "native-titlebar",
    "no-ads",
    "no-haptics",
    "scroll-speed-fix",
    "send-timestamps",
    "spotify-tweaks",
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--packer", required=True, type=Path, help="the built plugin-pack")
    parser.add_argument("--out", required=True, type=Path, help="a new folder to write the plugins to")
    args = parser.parse_args()

    # A plugin left from an earlier run would be carried too.
    if args.out.exists() and any(args.out.iterdir()):
        raise SystemExit(f"{args.out} is not empty")
    names = sorted(path.parent.name for path in (ROOT / "plugins").glob("*/Cargo.toml"))
    unknown = LEFT_OUT.difference(names)
    if unknown:
        raise SystemExit(f"LEFT_OUT names plugins that do not exist: {sorted(unknown)}")
    names = [name for name in names if name not in LEFT_OUT]
    out = args.out.resolve()
    packed = subprocess.run(
        [args.packer.resolve(), *names, "--out", out],
        cwd=ROOT / "plugins",
        check=True,
        stdout=subprocess.PIPE,
        encoding="utf8",
    )
    carried = 0
    for line in packed.stdout.splitlines():
        plugin = json.loads(line)
        if plugin["manifest"].get("unlisted"):
            (out / f"{plugin['name']}.wasm").unlink()
        else:
            carried += 1
    files = list(out.glob("*.wasm"))
    if len(files) != carried:
        raise SystemExit(f"plugin-pack listed {carried} plugins and wrote {len(files)}")
    print(f"{carried} plugins, {sum(file.stat().st_size for file in files):,} bytes")


if __name__ == "__main__":
    main()

// @description Shows open folders' servers in a second sidebar, opens and closes folders for you as you switch servers, and names a server's folder in its tooltip and right-click menu
// @version 3.0.0
// @author ported from Equicord's Better Folders (juby, AutumnVN, Nuckyz) for Pandacord
// @permissions gateway
// @platform desktop
// @ts-check
/// <reference path="./phoenix.d.ts" />

/*
 * Better Folders for Pandacord, a port of Equicord's Better Folders
 * https://github.com/Equicord/Equicord/tree/main/src/plugins/betterFolders
 *
 * Original: Vencord, a modification for Discord's desktop app
 * Copyright (c) 2023 Vendicated and contributors
 * Better Folders by juby, AutumnVN and Nuckyz, with changes by Equicord
 *
 * Changed in December 2026 by xBandaku: rewritten for Pandacord's plugin API.
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

// The sidebar and opening and closing folders need a Pandacord with
// phoenix.ui.showFolderSidebar, onServerFolders and setServerFolder. On an
// older one those settings do nothing and the rest still works. Folder names and members come from the account's settings
// protobuf in Phoenix's cache.

const settings = phoenix.settings.define({
  sidebar: {
    type: "switch",
    title: "Folder sidebar",
    description: "Show the servers of open folders in a second column beside the server list",
    default: true,
    onChange() {
      drawSidebar();
    },
  },
  closeOthers: {
    type: "switch",
    title: "One folder at a time",
    description: "Close other folders when opening a folder",
    default: false,
  },
  forceOpen: {
    type: "switch",
    title: "Open a server's folder",
    description: "Open a server's folder when switching to that server",
    default: false,
  },
  closeServerFolder: {
    type: "switch",
    title: "Close a server's folder",
    description: "Close a server's folder when switching to that server. A closed one still opens if the setting above is on",
    default: false,
  },
  closeAllFolders: {
    type: "switch",
    title: "Close all on other servers",
    description: "Close all folders when switching to a server that is in no folder",
    default: false,
  },
  closeAllHomeButton: {
    type: "switch",
    title: "Close all on Home",
    description: "Close all folders when going to your direct messages",
    default: false,
  },
  buttons: {
    type: "select",
    title: "Server list buttons",
    description: "Buttons under Home that list a folder's servers",
    options: [
      { value: "one", label: "One Folders button" },
      { value: "each", label: "A button for each folder" },
      { value: "none", label: "None" },
    ],
    default: "one",
    onChange() {
      drawButtons();
    },
  },
  tooltip: {
    type: "switch",
    title: "Folder in server tooltip",
    description: "Name the folder a server is in at the bottom of its tooltip",
    default: true,
    onChange() {
      tooltip?.update?.();
    },
  },
  jump: {
    type: "switch",
    title: "Open the picked server",
    description:
      "Open a server picked from a folder's list through a discord:// link. Windows hands that link to whichever Discord registered it last",
    default: true,
  },
});

// --- protobuf ----------------------------------------------------------------

// PreloadedUserSettings.guild_folders (14) is GuildFolders { repeated GuildFolder
// folders = 1; }, and GuildFolder is { repeated fixed64 guild_ids = 1;
// Int64Value id = 2; StringValue name = 3; UInt64Value color = 4; }.
const GUILD_FOLDERS = 1;

/** @param {Uint8Array} buf */
function* fields(buf) {
  let at = 0;
  const varint = () => {
    let value = 0n;
    let shift = 0n;
    for (;;) {
      if (at >= buf.length) throw new Error("truncated varint");
      const byte = buf[at++];
      value |= BigInt(byte & 0x7f) << shift;
      if (byte < 0x80) return value;
      shift += 7n;
    }
  };
  while (at < buf.length) {
    const key = varint();
    const number = Number(key >> 3n);
    const wire = Number(key & 7n);
    if (wire === 0) {
      yield { number, wire, value: varint() };
    } else if (wire === 1) {
      yield { number, wire, bytes: buf.subarray(at, at + 8) };
      at += 8;
    } else if (wire === 2) {
      const length = Number(varint());
      yield { number, wire, bytes: buf.subarray(at, at + length) };
      at += length;
    } else if (wire === 5) {
      at += 4;
    } else {
      throw new Error(`unsupported wire type ${wire}`);
    }
    if (at > buf.length) throw new Error("truncated field");
  }
}

/** @param {Uint8Array} bytes */
function fixed64(bytes) {
  let value = 0n;
  for (let i = 7; i >= 0; i--) value = (value << 8n) | BigInt(bytes[i]);
  return value.toString();
}

/** @param {Uint8Array} bytes */
function utf8(bytes) {
  let out = "";
  for (let i = 0; i < bytes.length; ) {
    const b = bytes[i++];
    let cp;
    if (b < 0x80) cp = b;
    else if (b < 0xe0) cp = ((b & 0x1f) << 6) | (bytes[i++] & 0x3f);
    else if (b < 0xf0) cp = ((b & 0x0f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f);
    else
      cp =
        ((b & 0x07) << 18) | ((bytes[i++] & 0x3f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f);
    out += String.fromCodePoint(cp);
  }
  return out;
}

/** The `value` (field 1) of a google.protobuf wrapper message. @param {Uint8Array} bytes */
function wrapped(bytes) {
  for (const f of fields(bytes)) if (f.number === 1) return f;
  return null;
}

/**
 * @typedef {{ id: string, name: string, color: number | null, guildIds: string[] }} Folder
 * @param {Uint8Array} proto
 * @returns {Folder[]}
 */
function parseFolders(proto) {
  /** @type {Uint8Array | null} */
  let section = null;
  for (const f of fields(proto)) if (f.number === 14 && f.bytes) section = f.bytes;
  if (!section) return [];
  /** @type {Folder[]} */
  const out = [];
  for (const f of fields(section)) {
    if (f.number !== GUILD_FOLDERS || !f.bytes) continue;
    const folder = { id: "", name: "", color: /** @type {number | null} */ (null), guildIds: /** @type {string[]} */ ([]) };
    for (const g of fields(f.bytes)) {
      if (g.number === 1 && g.bytes) {
        if (g.wire === 2) {
          for (let i = 0; i + 8 <= g.bytes.length; i += 8) folder.guildIds.push(fixed64(g.bytes.subarray(i, i + 8)));
        } else {
          folder.guildIds.push(fixed64(g.bytes));
        }
      } else if (g.number === 2 && g.bytes) {
        const v = wrapped(g.bytes);
        if (v && v.value !== undefined) folder.id = v.value.toString();
      } else if (g.number === 3 && g.bytes) {
        const v = wrapped(g.bytes);
        if (v && v.bytes) folder.name = utf8(v.bytes);
      } else if (g.number === 4 && g.bytes) {
        const v = wrapped(g.bytes);
        if (v && v.value !== undefined) folder.color = Number(v.value & 0xffffffn);
      }
    }
    // An entry without an id is a lone server in the rail, not a folder.
    if (folder.id && folder.guildIds.length > 0) out.push(folder);
  }
  return out;
}

// --- cache -------------------------------------------------------------------

/** @type {Folder[]} */
let folders = [];
/** @type {Map<string, Folder>} */
let folderOf = new Map();
/** @type {Map<string, string>} */
let guildNames = new Map();

async function load() {
  const [proto] = await phoenix.stores.sql(
    "SELECT v FROM user_settings_proto WHERE k = 'settings.preloaded'"
  );
  if (!proto || !Array.isArray(proto.v)) {
    throw new Error("no settings.preloaded row in Phoenix's cache yet");
  }
  const parsed = parseFolders(Uint8Array.from(/** @type {number[]} */ (proto.v)));

  const rows = await phoenix.stores.sql(
    "SELECT k, json_extract(CAST(v AS TEXT), '$.properties.name') AS name FROM guilds"
  );
  const names = new Map();
  for (const row of rows) if (typeof row.name === "string") names.set(String(row.k), row.name);

  folders = parsed;
  guildNames = names;
  folderOf = new Map();
  for (const folder of folders) for (const id of folder.guildIds) folderOf.set(id, folder);

  drawButtons();
  tooltip?.update?.();
  phoenix.log.info(`${folders.length} folders, ${names.size} servers`);
}

let reloading = false;

/** READY and settings updates reach plugins before Phoenix writes them to its cache. */
async function reloadSoon() {
  if (reloading) return;
  reloading = true;
  try {
    await phoenix.sleep(2000);
    await load();
  } catch (err) {
    phoenix.log.error(`loading folders failed: ${err}`);
  } finally {
    reloading = false;
  }
}

// --- open folders ------------------------------------------------------------

/** What the server list last showed. @type {{ open: string[], guildId: string | null } | null} */
let shown = null;

/** @param {string} id @param {boolean} open */
function setFolder(id, open) {
  phoenix.ui.setServerFolder?.(id, open);
}

/** @param {{ open: string[], guildId: string | null }} next */
function onFolders(next) {
  const last = shown;
  shown = next;
  // The first call says how things stand, which is no reason to change them.
  if (!last) return;

  const opened = next.open.filter((id) => !last.open.includes(id));
  if (settings.closeOthers && opened.length > 0) {
    const keep = opened[opened.length - 1];
    for (const id of next.open) if (id !== keep) setFolder(id, false);
  }

  if (next.guildId === last.guildId) return;
  if (next.guildId === null) {
    if (settings.closeAllHomeButton) for (const id of next.open) setFolder(id, false);
    return;
  }
  const folder = folderOf.get(next.guildId);
  if (!folder) {
    // Unread folders would make every server look like it is in none.
    if (settings.closeAllFolders && folders.length > 0) {
      for (const id of next.open) setFolder(id, false);
    }
  } else if (next.open.includes(folder.id)) {
    if (settings.closeServerFolder) setFolder(folder.id, false);
  } else if (settings.forceOpen) {
    setFolder(folder.id, true);
  }
}

const watching = phoenix.ui.onServerFolders?.(onFolders);
if (!watching) phoenix.log.warn("this Pandacord can't open or close server folders");

/** @type {Phoenix.Remover | undefined} */
let sidebar;

function drawSidebar() {
  sidebar?.();
  sidebar = settings.sidebar ? phoenix.ui.showFolderSidebar?.() : undefined;
}
drawSidebar();

// --- UI ----------------------------------------------------------------------

/** @param {string} id */
function guildName(id) {
  return guildNames.get(id) ?? `Server ${id}`;
}

/** Discord labels an unnamed folder with its first servers' names. @param {Folder} folder */
function folderName(folder) {
  if (folder.name) return folder.name;
  const shown = folder.guildIds.slice(0, 3).map(guildName).join(", ");
  return folder.guildIds.length > 3 ? `${shown}, ...` : shown;
}

/** @param {Folder} folder */
async function pickServer(folder) {
  const picked = await phoenix.ui.choose({
    title: folderName(folder),
    options: folder.guildIds.map(guildName),
  });
  if (picked < 0 || !settings.jump) return;
  const id = folder.guildIds[picked];
  if (!phoenix.ui.openUrl) {
    phoenix.ui.toast("This Pandacord build can't open links");
    return;
  }
  phoenix.ui.openUrl(`discord://-/channels/${id}`);
}

async function pickFolder() {
  if (folders.length === 0) {
    phoenix.ui.toast("No server folders found");
    return;
  }
  const picked = await phoenix.ui.choose({
    title: "Folders",
    options: folders.map((f) => `${folderName(f)} (${f.guildIds.length})`),
  });
  if (picked >= 0) await pickServer(folders[picked]);
}

/** @param {() => Promise<void>} run */
function report(run) {
  run().catch((err) => phoenix.log.error(`${err}`));
}

/** @type {Phoenix.ButtonRemover[]} */
let buttons = [];

function drawButtons() {
  for (const remove of buttons) remove();
  buttons = [];
  const add = phoenix.ui.addServerListButton;
  if (!add) return;
  if (settings.buttons === "one") {
    buttons.push(add({ label: "Folders", onPress: () => report(pickFolder) }));
  } else if (settings.buttons === "each") {
    for (const folder of folders) {
      buttons.push(add({ label: folderName(folder), onPress: () => report(() => pickServer(folder)) }));
    }
  }
}

const tooltip = phoenix.ui.addServerTooltip?.({
  render(ctx) {
    if (!settings.tooltip) return null;
    const folder = folderOf.get(ctx.guildId);
    if (!folder) return null;
    return {
      text: `In ${folderName(folder)}`,
      color: folder.color === null ? 0xff949ba4 : 0xff000000 + folder.color,
    };
  },
});

const menu = phoenix.ui.addMenuAction?.({
  target: "guild",
  label: "Servers in this folder",
  visible: (ctx) => ctx.guildId !== undefined && folderOf.has(ctx.guildId),
  onPress(ctx) {
    const folder = ctx.guildId && folderOf.get(ctx.guildId);
    if (folder) report(() => pickServer(folder));
  },
});

// --- events ------------------------------------------------------------------

for (const name of ["ready", "userSettingsProtoUpdate", "guildCreate", "guildUpdate", "guildDelete"]) {
  const sig = phoenix.gateway[name];
  if (sig) phoenix.on(sig, () => void reloadSoon());
}
phoenix.onAccountSwitch?.(() => void reloadSoon());

phoenix.onUnload(() => {
  for (const remove of buttons) remove();
  buttons = [];
  watching?.();
  sidebar?.();
  tooltip?.();
  menu?.();
});

load().catch((err) => phoenix.log.warn(`folders not loaded yet: ${err}`));

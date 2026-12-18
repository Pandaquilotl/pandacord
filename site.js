"use strict";
const $ = (id) => document.getElementById(id);

// The theme: the system's until the button is used, then whatever was picked last.
const dark = matchMedia("(prefers-color-scheme: dark)");
const theme = () => document.documentElement.dataset.theme ?? (dark.matches ? "dark" : "light");
const label = () => $("theme").setAttribute("aria-label", `Use the ${theme() === "dark" ? "light" : "dark"} theme`);
$("theme").addEventListener("click", () => {
  const next = theme() === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = next;
  try { localStorage.setItem("theme", next); } catch {}
  label();
});
dark.addEventListener("change", label);
label();

// The bar gets a line under it once the page scrolls.
const bar = document.querySelector(".top");
addEventListener("scroll", () => bar.classList.toggle("scrolled", scrollY > 8), { passive: true });

// The message box: runs the published plugin files against a stand-in for Pandacord's API.
const DEMO = [
  ["clear-urls", true],
  ["polish-wording", true],
  ["write-upper-case", true],
  ["talk-in-reverse", false],
  ["signature", false, { signature: "Sent by a panda" }],
];

async function start(name, values = {}) {
  const answer = await fetch(`demo/${name}.js`);
  if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
  const handlers = [];
  const phoenix = {
    settings: { define: (schema) => Object.fromEntries(Object.entries(schema).map(([key, { default: value }]) => [key, values[key] ?? value])) },
    messages: { onSend: (handler) => handlers.push(handler) },
  };
  new Function("phoenix", await answer.text())(phoenix);
  return (text) => handlers.reduce((now, handler) => handler(now, {}) ?? now, text);
}

async function demo() {
  const parts = await Promise.all(DEMO.map(async ([name, on, values]) => ({ name, on, run: await start(name, values) })));
  const show = () => {
    const text = $("say").value;
    $("sent").textContent = parts.reduce((now, { on, run }) => (on ? run(now) : now), text) || "Nothing yet";
    const along = Math.min(text.length / 80, 1);
    $("eyes").style.transform = `translate(${along * 14 - 7}px, 7px)`;
  };
  for (const part of parts) {
    const label = document.createElement("label");
    const box = Object.assign(document.createElement("input"), { type: "checkbox", checked: part.on });
    box.addEventListener("change", () => { part.on = box.checked; show(); });
    label.append(box, Object.assign(document.createElement("span"), { textContent: part.name }));
    $("switches").append(label);
  }
  $("say").addEventListener("input", show);
  show();
}
demo().catch(() => { $("sent").textContent = "The demo didn't load. Reload the page to try again."; });

// The latest plugin changes, from GitHub, without merge commits.
const ago = (when) => {
  const minutes = Math.round((Date.now() - when) / 60000);
  const say = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  if (minutes < 60) return say.format(-minutes, "minute");
  if (minutes < 60 * 24) return say.format(-Math.round(minutes / 60), "hour");
  return say.format(-Math.round(minutes / 60 / 24), "day");
};

async function changes() {
  const answer = await fetch("https://api.github.com/repos/Pandaquilotl/pandacord-plugins/commits?per_page=12");
  if (!answer.ok) throw new Error(answer.status);
  const commits = (await answer.json()).filter((commit) => commit.parents.length === 1).slice(0, 4);
  if (!commits.length) throw new Error("no commits");
  $("changes").replaceChildren(...commits.map((commit) => {
    const item = document.createElement("li");
    const when = new Date(commit.commit.committer.date);
    const link = Object.assign(document.createElement("a"), { href: commit.html_url, textContent: commit.commit.message.split("\n")[0] });
    const time = Object.assign(document.createElement("time"), { dateTime: when.toISOString(), textContent: `Changed ${ago(when)}` });
    item.append(link, time);
    return item;
  }));
}
changes().catch(() => {
  const item = document.createElement("li");
  item.className = "empty";
  item.append("GitHub didn't answer. See the changes in the ", Object.assign(document.createElement("a"), { href: "https://github.com/Pandaquilotl/pandacord-plugins/commits/main", textContent: "plugin repository" }), ".");
  $("changes").replaceChildren(item);
});

// The plugin list: the newest from GitHub, or the copy published with this page.
const NEWEST = "https://raw.githubusercontent.com/Pandaquilotl/pandacord-plugins/main/external.json";
const FIRST = 12;
const read = async (url) => { const answer = await fetch(url); if (!answer.ok) throw new Error(url); return answer.json(); };

async function list() {
  const plugins = await read(NEWEST).catch(() => read("plugins.json"));
  let all = false;
  for (const total of document.querySelectorAll(".total")) total.textContent = plugins.length;
  const draw = () => {
    const words = $("search").value.toLowerCase().split(/\s+/).filter(Boolean);
    const found = plugins.filter((plugin) => {
      const text = [plugin.name, plugin.description, ...(plugin.tags ?? [])].join(" ").toLowerCase();
      return words.every((word) => text.includes(word));
    });
    const shown = all || words.length ? found : found.slice(0, FIRST);
    $("list").replaceChildren(...shown.map((plugin) => {
      const item = document.createElement("li");
      item.append(
        Object.assign(document.createElement("b"), { textContent: plugin.name }),
        Object.assign(document.createElement("p"), { textContent: plugin.description }),
      );
      if (plugin.warning) item.append(Object.assign(document.createElement("small"), { textContent: "Experimental", title: plugin.warning }));
      return item;
    }));
    $("count").textContent = !words.length ? "" : found.length ? `${found.length} found` : "No plugin matches that. Try a shorter word.";
    $("more").hidden = shown.length === found.length;
    $("more").textContent = `Show all ${plugins.length}`;
  };
  $("search").addEventListener("input", draw);
  $("more").addEventListener("click", () => { all = true; draw(); $("search").focus({ preventScroll: true }); });
  draw();
}
list().catch(() => { $("list").textContent = "The plugin list didn't load. It's also in the plugin repository on GitHub."; });

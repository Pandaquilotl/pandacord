"use strict";
const $ = (id) => document.getElementById(id);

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

// The plugin list: the newest from GitHub, or the copy published with this page.
const NEWEST = "https://raw.githubusercontent.com/Pandaquilotl/pandacord-plugins/main/external.json";
const FIRST = 16;
const read = async (url) => { const answer = await fetch(url); if (!answer.ok) throw new Error(url); return answer.json(); };

async function list() {
  const plugins = await read(NEWEST).catch(() => read("plugins.json"));
  let all = false;
  $("total").textContent = plugins.length;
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
      if (plugin.warning) item.append(Object.assign(document.createElement("small"), { textContent: plugin.warning }));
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
list().catch(() => { $("list").textContent = "The plugin list didn't load. It's also on GitHub, under Plugin source below."; });

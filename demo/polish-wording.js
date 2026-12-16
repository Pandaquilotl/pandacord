// @description Fixes small mistakes in messages you send, such as "dont" and a lowercase "i".
// @version 0.1.1
// @author Samwich, WKoA
// @original-authors Samwich (976176454511509554), WKoA (724416180097384498)
// @platform desktop
// @tags chat, text
// @permissions messages
// @ts-check

/*
 * PolishWording for Pandacord, a port of PolishWording
 * https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/polishWording
 *
 * Original: Vencord, a modification for Discord's desktop app
 * Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
 *
 * Written in December 2026 for Pandacord's plugin API. It does what the original's description
 * says, but none of the original's code is used.
 *
 * This program is free software: you can redistribute it and/or modify it under the terms of the
 * GNU General Public License as published by the Free Software Foundation, either version 3 of
 * the License, or (at your option) any later version. It is distributed WITHOUT ANY WARRANTY;
 * see the LICENSE file.
 */

const settings = phoenix.settings.define({
  apostrophes: { type: "switch", title: "Add missing apostrophes", description: "dont becomes don't", default: true },
  pronoun: { type: "switch", title: "Capitalize I", default: true },
  period: { type: "switch", title: "End messages with a period", default: false },
});

/** Only words that mean nothing else without the apostrophe, so no "its", "were", "well" or "ill". */
const WORDS = new Map(
  Object.entries({
    im: "I'm", ive: "I've", dont: "don't", doesnt: "doesn't", didnt: "didn't", cant: "can't", isnt: "isn't",
    arent: "aren't", wasnt: "wasn't", werent: "weren't", hasnt: "hasn't", havent: "haven't", hadnt: "hadn't",
    wouldnt: "wouldn't", couldnt: "couldn't", shouldnt: "shouldn't", youre: "you're", youve: "you've",
    youll: "you'll", theyre: "they're", theyve: "they've", theyll: "they'll", weve: "we've", thats: "that's",
    whats: "what's", theres: "there's", heres: "here's", wheres: "where's", hes: "he's", shes: "she's",
  }),
);

/** Code, links, mentions and emojis stay as they are. */
const KEEP = /(```[\s\S]*?```|`[^`]*`|https?:\/\/\S+|<[^>\s]+>|:\w+:)/;

/** @param {string} word */
function apostrophe(word) {
  const fixed = WORDS.get(word.toLowerCase());
  if (!fixed) return word;
  if (word === word.toUpperCase()) return fixed.toUpperCase();
  return /^[A-Z]/.test(word) ? fixed[0].toUpperCase() + fixed.slice(1) : fixed;
}

/** @param {string} text */
function polish(text) {
  let out = text;
  if (settings.apostrophes) out = out.replace(/(?<![\w'’])[a-z]+(?![\w'’])/gi, apostrophe);
  if (settings.pronoun) out = out.replace(/(?<![\w.'’/-])i(?=['’]|[\s,!?;]|$)/g, "I");
  return out;
}

phoenix.messages.onSend((text) => {
  let out = text
    .split(KEEP)
    .map((part, at) => (at % 2 ? part : polish(part)))
    .join("");
  if (settings.period && /[\p{L}\p{N}]$/u.test(out) && !/https?:\/\/\S+$/.test(out)) out += ".";
  if (out !== text) return out;
});

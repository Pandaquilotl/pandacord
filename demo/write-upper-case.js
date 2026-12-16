// @description Starts your messages, and optionally every sentence, with a capital letter.
// @version 0.1.3
// @author Samwich, krystalskullofficial
// @original-authors Samwich (976176454511509554), krystalskullofficial (929208515883569182)
// @platform desktop
// @tags chat, text
// @permissions messages
// @ts-check

/*
 * WriteUpperCase for Pandacord, a port of WriteUpperCase
 * https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/writeUpperCase
 *
 * Original: Vencord, a modification for Discord's desktop app
 * Copyright (c) 2022 Vendicated and contributors, with changes by Equicord
 *
 * Changed in December 2026: rewritten for Pandacord's plugin API. It does what the original's
 * description says, but none of the original's code is used.
 *
 * This program is free software: you can redistribute it and/or modify it under the terms of the
 * GNU General Public License as published by the Free Software Foundation, either version 3 of
 * the License, or (at your option) any later version. It is distributed WITHOUT ANY WARRANTY;
 * see the LICENSE file.
 */

/** Runs `fn` on the parts of `text` that are not code, links, mentions or custom emoji.
 * @param {string} text
 * @param {(plain: string) => string} fn
 */
function mapPlain(text, fn) {
  return text
    .split(/(```[\s\S]*?```|`[^`\n]*`|https?:\/\/\S+|<[^>\s]+>|:\w+:)/)
    .map((part, i) => (i % 2 ? part : fn(part)))
    .join("");
}

const settings = phoenix.settings.define({
  sentences: {
    type: "switch",
    title: "Capitalize every sentence",
    description: "Also capitalizes the first letter after a full stop, ! or ?",
    default: false,
  },
});

/** The capital of `letter`, or `letter` when its capital is more than one letter, like the SS of ß.
 * @param {string} letter
 */
function capital(letter) {
  const upper = letter.toUpperCase();
  return upper.length === letter.length ? upper : letter;
}

phoenix.messages.onSend((text) => {
  let first = true;
  const out = mapPlain(text, (plain) => {
    let result = plain.replace(/^(\s*)(\p{Ll})/u, (_all, space, letter) => {
      if (!first) return _all;
      return space + capital(letter);
    });
    if (settings.sentences) {
      result = result.replace(/([.!?]\s+)(\p{Ll})/gu, (_all, end, letter) => end + capital(letter));
    }
    first = false;
    return result;
  });
  return out === text ? undefined : out;
});

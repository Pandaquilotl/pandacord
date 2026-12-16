// @description Sends your messages backwards. Off until you turn it on.
// @version 0.1.2
// @author ✨Tolgchu✨
// @original-authors ✨Tolgchu✨ (329671025312923648)
// @platform desktop
// @tags chat, fun
// @permissions messages
// @enabled false
// @ts-check

/*
 * TalkInReverse for Pandacord, a port of TalkInReverse
 * https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/talkInReverse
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
  words: {
    type: "switch",
    title: "Reverse the order of the words instead of the letters",
    default: false,
  },
});

phoenix.messages.onSend((text) => {
  const out = mapPlain(text, (plain) =>
    settings.words
      ? plain.split(/(\s+)/).reverse().join("")
      : plain.replace(/^(\s*)([\s\S]*?)(\s*)$/, (_all, lead, body, tail) => lead + Array.from(body).reverse().join("") + tail),
  );
  return out === text ? undefined : out;
});

// @description Adds a signature of your choice to the end of your messages.
// @version 0.1.2
// @author V, rini, Im_Banana, krystalskullofficial
// @original-authors V (343383572805058560), rini, Im_Banana (635250116688871425), krystalskullofficial (929208515883569182)
// @platform desktop
// @tags chat, text
// @permissions messages
// @ts-check

/*
 * Signature for Pandacord, a port of Signature
 * https://github.com/Equicord/Equicord/tree/main/src/equicordplugins/signature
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

const settings = phoenix.settings.define({
  signature: {
    type: "text",
    title: "Signature",
    description: "Added to the end of each message you send. Empty adds nothing.",
    default: "",
  },
  newLine: {
    type: "switch",
    title: "On its own line",
    description: "Off puts it after a space at the end of the last line",
    default: true,
  },
});

phoenix.messages.onSend((text) => {
  const signature = settings.signature.trim();
  if (!signature || text.trim() === "" || text.trimEnd().endsWith(signature)) return;
  return text.trimEnd() + (settings.newLine ? "\n" : " ") + signature;
});

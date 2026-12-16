// @description Removes tracking codes from links you send.
// @version 0.1.1
// @author adryd, thororen
// @original-authors adryd, thororen (848339671629299742)
// @platform desktop
// @tags privacy, links
// @permissions messages
// @ts-check

/*
 * ClearURLs for Pandacord, a port of ClearURLs
 * https://github.com/Vendicated/Vencord/tree/main/src/plugins/clearURLs
 *
 * Original: Vencord, a modification for Discord's desktop app
 * Copyright (c) 2022 Vendicated and contributors
 *
 * Written in December 2026 for Pandacord's plugin API. It does what the original's description
 * says, but none of the original's code is used.
 *
 * This program is free software: you can redistribute it and/or modify it under the terms of the
 * GNU General Public License as published by the Free Software Foundation, either version 3 of
 * the License, or (at your option) any later version. It is distributed WITHOUT ANY WARRANTY;
 * see the LICENSE file.
 */

/** Parameters that only track, on any site. */
const ANYWHERE = /^(utm_\w+|fbclid|gclid|gclsrc|dclid|gbraid|wbraid|msclkid|yclid|twclid|ttclid|igsh|igshid|mc_cid|mc_eid|mkt_tok|_hsenc|_hsmi|_branch_match_id|_branch_referrer|vero_id|oly_anon_id|oly_enc_id|ref_src|ref_url)$/i;

/** More of them that mean something else on other sites. @type {[RegExp, RegExp][]} */
const BY_SITE = [
  [/(^|\.)(youtube\.com|youtu\.be)$/, /^(si|pp|feature|embeds_referring_\w+|source_ve_path)$/i],
  [/(^|\.)spotify\.com$/, /^(si|context|nd|pt|dlsi)$/i],
  [/(^|\.)(twitter|x)\.com$/, /^(s|t|cxt)$/i],
  [/(^|\.)tiktok\.com$/, /^(_r|_t|_d|is_from_webapp|is_copy_url|sender_device|sender_web_id|share_\w+|tt_from|u_code|user_id|sec_user_id)$/i],
  [/(^|\.)reddit\.com$/, /^(share_id|rdt|ref|ref_source)$/i],
  [/(^|\.)instagram\.com$/, /^(ig_rid|ig_mid)$/i],
  [/(^|\.)facebook\.com$/, /^(mibextid|rdid|share_url|__tn__|__cft__.*|paipv|eav)$/i],
  [/(^|\.)amazon\.[a-z.]+$/, /^(tag|ref|ref_|qid|sr|crid|sprefix|dib|dib_tag|linkcode|linkid|creative\w*|content-id|pf_rd_\w+|pd_rd_\w+|_encoding|ascsubtag)$/i],
  [/(^|\.)aliexpress\.[a-z.]+$/, /^(spm|scm|algo_\w+|aff_\w+|sk|pvid|btsid|ws_ab_test|gatewayadapt)$/i],
  [/(^|\.)ebay\.[a-z.]+$/, /^(_trkparms|_trksid|mkcid|mkevt|mkrid|campid|toolid|customid|amdata)$/i],
  [/(^|\.)google\.[a-z.]+$/, /^(ved|ei|sei|gs_lcp|gs_lcrp|gs_l|sca_esv|sca_upv|sxsrf|sclient|uact|iflsig|oq|aqs)$/i],
  [/(^|\.)soundcloud\.com$/, /^(si|in_system_playlist)$/i],
];

/** @param {string} url */
function clean(url) {
  const parts = /^(https?:\/\/([^/?#:]+)[^?#]*)\?([^#]*)(#.*)?$/i.exec(url);
  if (!parts) return url;
  const [, base, host, query, hash = ""] = parts;
  const site = BY_SITE.filter(([hosts]) => hosts.test(host.toLowerCase())).map(([, params]) => params);
  const pairs = query.split("&");
  const kept = pairs.filter((pair) => {
    const name = pair.split("=")[0];
    return !ANYWHERE.test(name) && !site.some((params) => params.test(name));
  });
  if (kept.length === pairs.length) return url;
  return base + (kept.length ? `?${kept.join("&")}` : "") + hash;
}

phoenix.messages.onSend((text) => {
  const cleaned = text.replace(/https?:\/\/[^\s<>]*[^\s<>.,:;"')|\]]/g, clean);
  if (cleaned !== text) return cleaned;
});

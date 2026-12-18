---
schema: knowledge/v1
id: market-study-2026-12-18
kind: knowledge
class: fact
title: "Market study: who else answers 'what happens when I cannot act' (2026-12-18)"
description: "The offers around Grand Finale, their trigger and trust model and price as their own pages stated them on 2026-12-18, the gap only Grand Finale fills, and the legal frame it must not overstep."
status: candidate
epistemics: inferred
date: 2026-12-18
tags: [product, market, positioning]
route: project
provenance:
  origin: authored
---

# Market study (2026-12-18)

Read from each vendor's or authority's own page on 2026-12-18 by a research agent; prices are as
those pages stated them and are not verified further. ADR 0013 rests on this note. No page cites a
figure here before it is checked again on the day of publication.

## The field

| Offer | Trigger and trust | What it gets wrong for this product | Source |
|---|---|---|---|
| Google Inactive Account Manager | inactivity across Google services; up to 10 contacts | silence is the trigger; Google data only | https://support.google.com/accounts/answer/3036546 |
| Apple Legacy Contact | access key plus a death certificate | death only; a lost key leaves no path | https://support.apple.com/102678 |
| Meta legacy contact | memorialisation on documentation | the contact cannot read messages | https://transparency.meta.com/policies/community-standards/memorialization |
| Bitwarden Emergency Access | granted after a wait unless the owner rejects | silence grants; one grantee; no quorum | https://bitwarden.com/help/emergency-access/ |
| Proton emergency access | up to 5 contacts; granted after 0-30 days unless the owner acts | silence grants | https://proton.me/support/emergency-access |
| deadmansswitch.net | a click on an e-mailed link is the check-in; sends at 60 days | a mail scanner's click counts as life | https://www.deadmansswitch.net/pricing |
| LastSignal (MIT, self-hosted) | e-mail check-ins; one contact can pause; browser encryption | no quorum, no evidence semantics; but it delivers | https://github.com/giovantenne/lastsignal |
| Dark Crystal | Shamir shares among trusted peers; audited | recovery only, no trigger | https://leastauthority.com/blog/dark-crystal-social-backup-using-magic-wormhole/ |
| Casa, Nunchuk, Vault12, Safe RecoveryHub, Ledger Recover | multisig, guardians, shards, identity-verified custody | one asset class (crypto); identity becomes the root of trust | vendors' pricing and help pages |
| Everplans, GoodTrust | document vaults and will tools | no detection logic | https://help.everplans.com/hc/en-us/articles/215665778 |
| Czech notarial will | a legal instrument, registered | executes nothing digital | https://portal.gov.cz/sluzby-vs/S8616 |

**Patterns.** Silence or inactivity is the trigger; one person or one vendor is the root of trust;
death is the only case; no offer explains or replays its verdict; each is siloed to one platform or
asset.

## The gap

Nothing irreversible on silence alone (silence is `unknown`, which pauses), a signed k-of-n quorum,
node agreement, a hold a signed stand-down overrides, a deterministic replay of why, and all of it
open source and simulated before anything is entrusted.

## The legal frame

- Not a will: Grand Finale transfers no ownership and sits beside a will or a Czech advance
  declaration, § 38 občanského zákoníku (předběžné prohlášení).
- GDPR recital 27 leaves data of the deceased to member states; the core case, incapacity, concerns
  living people, so GDPR applies in full. https://gdpr-text.com/read/recital-27
- Cross-border succession: Regulation (EU) 650/2012. https://eur-lex.europa.eu/eli/reg/2012/650/oj
- Heirs may take accounts (German BGH III ZR 183/17, 2018), so a plan's recipients can conflict with
  heirs; the site must say so.
- eIDAS 2 (Regulation (EU) 2024/1183) and the EU Digital Identity Wallet are a later path for
  qualified attestations; a hypothesis, not a plan.

## Audiences by fit

Solo maintainers, founders and infrastructure owners first (truck factor 1 is common:
https://peerj.com/preprints/1233; a forge's own successor policy covers only part of their assets:
https://docs.github.com/en/site-policy/other-site-policies/github-deceased-user-policy; a succession
path can itself be attacked: https://research.swtch.com/xz-timeline). Czech lawyers and notaries as
a channel. Families second. Journalists, whistleblowers and people in conflict zones only after an
external review.

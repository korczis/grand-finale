---
schema: adr/v1
id: adr-0027
kind: adr
title: "A connector is tried for real in the reader's browser, or its page says why it cannot be"
status: accepted
date: 2026-12-26
tags:
  - connectors
  - site
  - evidence
provenance:
  origin: authored
---

# 27. A connector is tried for real in the reader's browser, or its page says why it cannot be

- **Status:** accepted; the place of the trial is the owner's answer below.
- **Date:** 2026-12-26
- **Scope:** `modules/connectors/`, `crates/gf-connect`, `crates/gf-wasm`,
  `site/templates/gf/parts/`, `site/static/js/`. Issue I0512.

## Context

The owner on 2026-12-26, verbatim: "idealne by mel byt kazdy konektor live otestovatelny bez
nastaveni, proste generovany form - musi to byt real, zadny mock, tested, documented, presented,
ui/ux, elan". Asked where the real trial runs, the owner chose "V prohlížeči, bez serveru
(Recommended)", at its stated cost: mail and SMS do not leave by themselves, receiving is not
automatic, and a connector the browser cannot run says so and is not marked as verified live.

The form of a connector (ADR 0026) judges a configuration and sends nothing. The connectors' own
code has been run only against emulated providers. The site is static and has no server that could
hold a secret or receive a message.

A connector reads a provider's event in steps: who delivered it (the provider's signature), who
wrote it (DMARC, the account), and what it says (the code or the signature over the challenge). A
browser has the third. It has neither of the first two, because the provider's secret and its
verdict are never in the reader's hands.

## Decision

1. **A trial is one of three means, declared by the connector's own code** beside its reading.
   Nothing else is called a trial.

   | Means | What really happens | What it proves |
   |---|---|---|
   | `message` | The reader's own mail, SMS or messenger application opens with the message ready. The reader sends it, and pastes back what arrived. | The text a person returns is read by the connector's own code, and the engine accepts or refuses it for this challenge, now. |
   | `signature` | A key made in this browser signs this challenge. | The signature is checked by the connector's own code; a changed character refuses it. |
   | `file` | The file the connector would hand over is made and saved. | Its bytes and digest are the connector's. It is not published. |

2. **The challenge is fresh and the time is real.** The engine derives a challenge's nonce from the
   plan's digest, so each trial gets a plan of its own: the example plan, under an id with 128 bits
   from the browser's random source, whose first cycle starts at the reader's own clock. Both are
   inputs, so the engine stays pure, and an answer to one trial is refused by every other.
3. **What was not checked is part of the verdict.** After an accepted answer the page lists the
   steps the browser had to skip, each by name. The connector's own code decides which they are: a
   trial goes through a separate entry that cannot return evidence for a gateway's journal, so a
   skipped check can never be mistaken for a passed one.
4. **A trial can fail.** Its verdict is `confirmed`, `late` or `refused`, with the reason. An answer
   without the code or with another challenge's code is refused; one after the window is late, even
   where the engine still accepts it to stand the cycle down. The page offers no button that
   supplies an answer.
5. **Nothing is kept or sent.** No recipient is asked for: the reader picks one in their own
   application. The challenge, key and answer live in the page's memory until it closes, and never
   in its address, its storage or a request.
6. **A connector outside these means says why, in both languages, and has no live mark.** The
   reason is a field of its folder, and the generator refuses a built connector with neither a
   trial nor a reason. An emulator stays a tool of the tests.

## Which connector, by what means

| Means | Connectors |
|---|---|
| `message` | email-check-in, sms-check-in, telegram-bot, matrix-check-in, team-chat-check-in, email-message, sms-retrieval-notice, secure-messenger-notice, team-notification, team-escalation |
| `signature` | signed-webhook, git-signed-commit, trusted-friend-attestation, emergency-contact, independent-witness |
| `file` | public-document, public-evidence-archive, content-addressed-storage, blog-post, static-website |
| None: the browser cannot receive a request | event-webhook, scheduled-heartbeat |
| None: needs independent machines or a long watch | distributed-node-observation, monitoring-window-observer, provider-health-observer |
| None: needs an application and a relay of ours | mobile-push |
| None: needs an account's secret, or changes something public | github-release, pages-publication, social-post, external-workflow-webhook, emergency-escalation |

Every built connector is in one row. The reason of a connector with no trial is `untried` in its
`module.toml`, shown on its page where the trial would be; the matrix of parts counts it as 0. A
pending connector is placed when it is built.

## How a message is handed over

| Application | Way | Source |
|---|---|---|
| mail | `mailto:?subject=&body=` | RFC 6068 |
| SMS | `sms:?&body=` | RFC 5724 asks for a recipient; without one it is a convention of phones, not the standard. The page does not ask for the reader's number, so it accepts this and offers the message for copying. |
| Telegram | `tg://msg_url?url=&text=` | Telegram's share link; the address is required and is the connector's page. Its `https://t.me` form is not used, because it would send the challenge to a server. |
| Matrix, Slack, Discord | the system's share sheet, or the clipboard where the browser has none | Web Share API; none of the three is known to take a ready message from a link |

## How a sent message is judged

A connector that sends has no answer to read, so its trial asks another question: does the message
arrive whole? The example plan runs to its action over synthetic evidence, with its release turned
into a notice, and the connector's own code words the message. The reader sends it to themselves and
pastes what arrived. Quoting and line breaks do not count; a missing or changed character does. That
the plan's conditions came true is assumed, and the page says so.

## How a published file is judged

A connector that publishes makes its file from the example plan's invented document, and the browser
saves it. The reader brings it back, changed or not, and the browser computes its SHA-256 itself
(Web Crypto), apart from the engine that made the first one. The file is never uploaded.

## How a challenge is signed

The page makes an Ed25519 key that cannot be exported and puts its public half into the trial's plan
as the person's key. The key authorizes that plan and signs its challenge, over the texts the engine
gives for both. The answer is then the reader's to change before the connector's code reads it. For
`git-signed-commit` it stands in a commit message, as the trailer the connector reads; no commit is
made.

An attestation is asked for only after a silence. Its trial starts the first cycle one window ago and
takes as given that every channel worked and nobody answered; the page names this among what it did
not check. The key is then the first friend's, and the plan is authorized with the public test key.

## Consequences

- A `message` trial does not prove that the message travelled: a reader can paste the text without
  sending it. The page says so.
- "Verified live" stays unused for a connector until a run against its real provider exists.
- The emulated run of a connector stays what the tests rest on, and is named as such.

## Alternatives

- **A test service of our own.** Refused by the owner's choice: it would hold secrets and receive
  strangers' messages.
- **A program on the reader's computer.** Refused by the owner's choice: it is a setup.
- **An emulated provider on the page.** Refused: it is the mock the owner excluded.

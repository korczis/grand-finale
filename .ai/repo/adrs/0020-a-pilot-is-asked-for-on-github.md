---
schema: adr/v1
id: adr-0020
kind: adr
title: "A future customer's next step is a pilot asked for on GitHub, and the site still collects nothing"
status: accepted
date: 2026-12-19
tags:
  - site
  - product
provenance:
  origin: authored
---

# 20. A pilot is asked for on GitHub

- **Status:** accepted. The owner decided it on 2026-12-19 (question and answer below).
- **Date:** 2026-12-19
- **Scope:** the home page's next step (`site/templates/gf/home.html`, `#pilot`), the issue forms
  `.github/ISSUE_TEMPLATE/pilot.yml` and `pilot-cs.yml`, written by `cargo xtask gen` from
  `registry/site.toml` (`[pilot]`, `[[need]]`), issue I0432.

## Context

An external review of the home page (2026-12-19) recommended ending the demonstration with "a clear
and truthful next step for a future customer". The site says it collects no e-mail, and the call for
design partners (ADR 0013) speaks only to people a project rests on.

## Question and answer

Asked with AskUserQuestion in session d9c5357a-9355-4dbd-8bac-f5a2a81c54f7 on 2026-12-19, verbatim:

> Review homepage Grand Finale doporučuje na konec ukázky „jasný a pravdivý další krok pro budoucího
> zákazníka". Web dnes říká, že nesbírá e-maily. Co má ten další krok nabídnout?

Answer, verbatim: **"Zájem o pilot přes GitHub"** (the option: an issue template or discussion
category "chci pilot / ověřit svůj případ" with a truthful text about the project's state; the site
still collects no e-mail).

## Decision

1. **The next step is a public issue form on GitHub**, "I want a pilot / to check my case", in the
   reader's language. The home page's `#pilot` section links it from its heading and its button.
2. **The form is derived.** `cargo xtask gen` writes both forms from `registry/site.toml`; the need a
   visitor chooses in the form is one of the three needs the home page starts from, so the page and the
   form never name different ones. `gen --check` refuses a stale form.
3. **The text says what a pilot is today:** the project only simulates; the author walks the situation
   through the simulation in public and writes down what the plan lacks; nothing is paid, signed or
   promised by a date; the issue is public.
4. **The site still collects nothing.** No form, no field and no e-mail on the page;
   `tests/e2e/home-first-decision.spec.mjs` refuses one, and the FAQ "Does this site collect anything
   about me?" says so.
5. **The call for design partners stays** under the pilot, for the people ADR 0013 names.

## Alternatives rejected

- **A GitHub Discussions category.** Discussions are not enabled on the repository; an issue form exists
  today and can be checked by a test.
- **A form or a mailing list on the site.** It would make the statement that the site collects no e-mail
  untrue.

## Consequences

Accepting pilot requests means the owner answers them in public. A request is a GitHub issue, so it can
be closed, labelled and linked like any other.

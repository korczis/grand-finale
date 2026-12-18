---
schema: knowledge/v1
id: one-shell-decision-2026-12-18
kind: knowledge
class: fact
title: "Owner decision: one shell on every page, the sidebar everywhere (2026-12-18)"
description: "The landing and inner pages had two shells (top menu and drawer versus sidebar), so the logo, menu and search jumped between pages; the owner chose the sidebar shell on every page, the landing included."
status: verified
epistemics: decided
date: 2026-12-18
tags: [site, shell, owner]
route: project
provenance:
  origin: authored
---

# One shell on every page

**Observed** on production (commit served 2026-12-18, Chrome, 1440 px wide window): the landing
showed a menu button, the logo at x=68, five section links in the top bar, a narrow search and no
sidebar; `/jak-to-funguje/` showed no menu button, the logo at x=20, a persistent sidebar and a
wide search field. The owner, verbatim: "https://korczis.github.io/grand-finale/jak-to-funguje/
VS https://korczis.github.io/grand-finale/ ma nejspis jiny layout a uskakuje top navabar/drawer +
top menu vs sidebar".

**Question** (AskUserQuestion, session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e, 2026-12-18): which one
shell should every page get, enforced by a test? Options: sidebar everywhere (recommended), top
menu everywhere, top menu plus sidebar.

**Answer, verbatim:** "Sidebar everywhere (Recommended)".

**Consequence:** the same navbar (menu button only below lg, logo, search, theme, language) and
the same sidebar (persistent from lg) on every page; the landing's hero fills the content column.
Enforced by tests/e2e/reader.spec.mjs "one shell at 1024px / 1440px" and "one shell on a phone",
which compare the navbar, logo, search, sidebar and content edge across the landing and inner
pages in both languages. Issue I0101.

---
id: project.audience-pages-meet-the-bar
version: 2
kind: rule
title: "Every \"who it is for\" page meets one measured bar: story, long text, links, QA"
description: "Each audience page tells a fictional story with a named character, a deciding moment and three consequences, leads into its simulation, links similar situations derived from what the audiences share, carries a long text of two to three A4 pages with a fixed schema, and passes one browser walk in both languages."
statement: "An audience is published only when its registry entry holds the story's parts (a situation of at least 25 words, 3 to 4 steps, a deciding moment of at least 12 words, the three consequences) in Czech and English, at least two rules and one feature, and shares a use case, rule or feature with another audience; its page links its simulation and up to three similar situations, each with the shared items named, and every link inside the page leads to a page the sitemap lists. Every audience and the hub carry a long text as project.long-texts-follow-a-skeleton demands, at least 7200 characters in each language, citing its simulation, rules and features and at least one help outside this site."
status: active
class: blocking
depends_on: [project.long-texts-follow-a-skeleton@1, project.bilingual-parity@1, project.stories-are-fictional-and-dignified@1, project.honest-status@2]
tags: [product, atlas, quality]

x-majordomus:
  reviewed_because: "enforced by the registry check in xtask/src/site.rs (cargo xtask gen --check) and by tests/e2e/audiences.spec.mjs over every audience page of the sitemap"
---

# Rationale

The owner, 2026-12-18: "každá https://korczis.github.io/grand-finale/pro-koho/** musí být
kodifikovaná a splňovat lepší kvality, lepší příběhy, lepší prolinky, lepší QA". Measured on
production e62af61 the same day: the hub had 170 words, no audience page linked another
audience, and the self-hosters story had no character.

What is measured, and where:

- **Story.** The registry check refuses a situation under 25 words, a deciding moment under 12
  words, steps outside 3 to 4, and a missing language.
- **Four lengths.** Each story is told as a sentence (the hub's card and every link to the page),
  a lead (under the title), a paragraph (the situation) and one A4 sheet (`?view=a4`, printed
  alone). The sheet is composed from the fields above and from the engine's run. The generator
  refuses a length outside its limits, a text over LIX 40, a duration the plan and its run do not
  have, a hold or a "two of three" that is not the plan's, a challenge said to have arrived, an
  effect not called simulated and a character not introduced as made up (`xtask/src/stories.rs`,
  I0194).
- **Limit.** Each audience says what Grand Finale does not do for its person (it is not a will,
  it protects no one in the field, it checks nothing for a friend). The registry check refuses a
  `limit` that is missing or under 8 words in either language (`limit_problems` in
  `xtask/src/site.rs`, with unit tests). The page puts it first in "what it does not do for you
  yet", above the limits derived from its features, so nothing is said twice (I0150).
- **Hub.** The hub opens with an intro, shows the simulation-only notice above the fold, and
  labels each card with the persona, the made-up character's name and one "this is you if" line,
  all registry data.
- **Links.** The similar situations are derived, not typed. They are the audiences sharing the
  most use cases, rules and features, each shown with what it shares. The registry check refuses
  an audience that shares nothing with any other, because its page would be a dead end. The page
  also links its simulation, its rules, its features and the connectors.
- **The long text (version 2, I0219).** `registry/articles/audience/<id>.toml`, and
  `registry/articles/hub/list-audiences.toml` for the hub. The skeletons `audience` and `hub` say
  what it has; `project.long-texts-follow-a-skeleton` says how it is held to it.
- **QA.** `tests/e2e/audiences.spec.mjs` walks every audience page the sitemap lists, in both
  languages. It checks the story's sections and the three consequences, that the call to action
  opens a listed simulation, that each similar situation carries its reason, the rules and
  features, the person's own limit at the top of "what it does not do", that every internal link
  is listed in the sitemap, the language twin, the hub's link to every audience, its intro,
  notice and card labels, and that a phone at 390 px never scrolls sideways.

# Source

Version 2: the owner, 2026-12-18, session 7e027337-ddf9-4ee4-950f-b0d29373962b, verbatim: "kazda
stranka si zaslouzi nejmin 2-3 A4 Textu + kvalitni prolinkovani, vsechny stranky v
https://korczis.github.io/grand-finale/pro-koho/** by meli mit enforced schema, enforcuji kvalitu +
generovane testy, + be part of .ai".

Version 1: the owner's message of 2026-12-18 in session 0c79eb9d-1937-449e-be67-a377694e6c2f, quoted
above.

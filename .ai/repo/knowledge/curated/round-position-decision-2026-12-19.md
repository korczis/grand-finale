---
schema: knowledge/v1
id: round-position-decision-2026-12-19
kind: knowledge
class: fact
title: "Owner answer of 2026-12-19: a round's evidence position counts only the seconds before it opened"
description: "The owner's answer, verbatim, on the defect the review of #143 found: the evidence position a coordination round announces counted every entry of the second it opened, so an entry later in that second changed an announcement already made. The answer: count only entries received before that second (I0493)."
status: verified
epistemics: decided
date: 2026-12-19
tags: [decision, owner, engine, coordination]
route: project
provenance:
  origin: authored
---

# Owner answer of 2026-12-19: the evidence position of a round

Asked through the question dialog in session 93e53061-3596-4464-986d-2a5835852dce (process
90751, transcript 1525d18f-515a-45f3-ac12-a4c67895e127). Question, options and answer are quoted
verbatim; the time is UTC.

## Why it was asked

The review of #143 asked for a test of an acknowledgment in the second its round opens. Writing
it showed that `position_at(open)` in `crates/gf-engine/src/eval.rs` counted every entry received
at or before the opening second, so entries of that second that came after the round opened
counted too. A probe evaluated the log of `silent-release` at the opening second
(2027-01-14T09:00:00Z), first without and then with one more entry in that second: the round
announced "coordinators must acknowledge evidence position 5", and then position 6 for the same
round at the same moment. A coordinator that acknowledged the announced 5 is then judged a
disagreement. The wiki (Coordination-and-Distribution) defines the position as the number of log
entries received when the round opened. Session 92693 judged it a defect independently: an
announcement a coordinator has acted on must never change afterwards. It is a change of the
engine's semantics, so it is the owner's decision.

## The question

- When: answered about 2026-12-19T18:40Z.
- Question: "Při revizi #143 se ukázala vada v enginu grand-finale. Když se otevře kolo
  koordinace, engine ohlásí „potvrďte pozici důkazu P“. P ale počítá všechny záznamy logu až do
  konce sekundy, ve které se kolo otevřelo. Pokud v téže sekundě dorazí další záznam, už vydané
  ohlášení se dodatečně změní: sonda na scénáři silent-release ukázala změnu z 5 na 6.
  Koordinátor, který potvrdil ohlášenou pětku, pak vyjde jako nesouhlas. Wiki přitom definuje
  pozici jako počet záznamů přijatých v okamžiku otevření kola. Session 92693 to nezávisle
  posoudila jako vadu. Žádné chování enginu jsem zatím neměnil. Jak to opravit?"
- Options offered:
  - "Jen uzavřené sekundy (Recommended)": "Pozice bude počítat jen záznamy z doby před sekundou, ve
    které se kolo otevřelo, takže se ohlášení po otevření už nezmění. Půjde to samostatným PR s
    nezávislou revizí, testem, který dnešní chování odmítne, a úpravou wiki. Cena: otisk trace se
    změní u 2 z 22 fixture scénářů (evening-walk-missed, ride-without-a-return), jejich výsledný
    stav zůstane stejný. Stránky pravidel se přegenerují."
  - "Vyhodnocovat po sekundách": "Celý engine bude číst jen uzavřené sekundy: evaluate(log, now)
    nebude číst záznamy ze sekundy now a host i simulátor to budou vynucovat. Cena: širší změna
    kontraktu napříč všemi kroky enginu, víc testů a změněných trace, delší revize."
  - "Nechat a zdokumentovat": "Engine zůstane, jak je. Do ADR a wiki se zapíše, že host smí
    vyhodnocovat až po uzavření sekundy. Cena: vada zůstane pro každého hosta, který vyhodnocuje
    průběžně, a definice pozice ve wiki se musí změnit."
- Answer: "Jen uzavřené sekundy (Recommended)"

## What follows from it

- `position_at(open)` counts the entries received before the second in which the round opened.
  Nothing that comes later in that second, an acknowledgment of the round included, changes what
  the round announced. The Lean model's `positionAt` says the same, and its proofs are checked
  again.
- A test that fails on the old count pins it, and a second one checks every fixture scenario:
  evaluated after each entry, a round keeps the position and the opening it announced.
- The two fixture traces that change (`evening-walk-missed`, `ride-without-a-return`) are pinned
  again, with their final state unchanged. The wiki's definition names the closed seconds.
- One correction to the question: it did not mention the formal model, and the session's prose
  before it said that the model does not model the position. It does (`positionAt` in
  `formal/GrandFinale/GrandFinale/Eval.lean`), so the model changes with the engine.
- It lands as its own pull request, stacked on #143, reviewed by a session that did not write it.

## The independent review (session 92693, about 19:05Z)

- The change holds: the engine's `x < t` and the model's `decide (x < t)` agree, the proofs treat
  the position as opaque, and the first test and the acknowledgment test fail on the old count.
- A cost the question did not name: an entry of the opening second is outside the position even
  when it came before the round opened. In `evening-walk-missed` and `ride-without-a-return` the
  channel health entry that closed the window falls in that second, so round 0 announces position
  0 and its acknowledgments bind no log entry; they still bind the plan digest, the cycle and the
  action. An entry that arrives after the window closed is outside the position under either
  count. The wiki and the glossary say so.
- The simulator's divided view (`stale_rounds`) acknowledged one position fewer, stopping at 0, so
  against a round that announces 0 it agreed by accident. It now acknowledges one more where there
  is nothing fewer, and a test that fails on the old knob pins it.
- Not fixed here: an entry refused as out of order counts by the time it claims, so one that comes
  later with a claim before the opening second still changes an announced position. It did so
  before this change too. Which entries the position counts then changes the semantics of refused
  entries, so it waits for the owner's answer, as I0494.

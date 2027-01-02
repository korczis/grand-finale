---
title: "Ověření"
description: "Jak se ověřuje Grand Finale: jeden příkaz spustí testy, pokrytí, kontrolu nejstarší verze Rustu, scénáře, důkazy a prohlížeč a zprávu posoudí podle předem deklarované matice."
---

# Ověření

Jeden příkaz spustí každého producenta důkazů, uloží jeho vlastní výstup a výsledek posoudí podle
matice, která je deklarovaná dřív, než existuje jakýkoli výsledek. CI spouští stejný příkaz a stejný
kód. Všechny scénáře produktu jsou syntetické a každý účinek je simulovaný. Rozhodnutí:
[ADR 0023](../../.ai/repo/adrs/0023-verification-is-reported-from-real-runs.md); úkol I0450.
Technické podrobnosti v angličtině:
[Verification Reports](../wiki/Verification-Reports.md).

## Spuštění na vlastním počítači

```sh
rustup component add llvm-tools
cargo install --locked cargo-nextest@0.9.154 cargo-llvm-cov@0.9.1
cargo xtask verify run --step rust,doctests,msrv,scenarios,lean   # bez prohlížeče
node scripts/site-build.mjs && cargo build -p gf-cli     # krok prohlížeče testuje sestavený web
GF_CLI="$PWD/target/debug/grand-finale" cargo xtask verify run      # všechny kroky
```

Verze nástrojů jsou připnuté v `registry/verification.toml`. Když se nainstalovaná verze liší, krok
`rust` se nespustí a vypíše příkaz, který nainstaluje tu správnou. Výsledky jsou v
`target/verification/`: `raw/<krok>/` (vlastní výstup producentů a `step.json` s commitem,
návratovými kódy, verzemi a časy), `report.json` (zpráva), `judgement.json` (verdikt), `digest` a `summary.md`.

## Co znamená verdikt

- **Selhalo** (failed): selhal test, scénář nebo věta, nebo se producent zastavil dřív, než testoval.
  Selhání má vždy přednost před chybějícím důkazem.
- **Neúplné** (incomplete): nic neselhalo, ale povinný producent chybí, doběhl jen zčásti nebo nic
  nenahlásil, test ze seznamu se nespustil, nebo selhal příkaz, ačkoli žádný test neselhal.
  Neúplná zpráva není úspěch.
- **Prošlo** (passed): každý očekávaný producent doběhl do konce a nic neselhalo. Nestabilní
  (flaky) test se uvede jménem.

Druhy důkazů se nikdy nesčítají:

- test spouští kód proti očekávaným výsledkům;
- pokrytí je podíl kódu, který testy prošly;
- důkaz je věta o formálním modelu, ne o kódu v Rustu;
- kontrola překladu ukazuje, že kód jde přeložit nejstarší deklarovanou verzí Rustu;
- scénář přehrává syntetické události se simulovanými účinky.

Nic z toho není pozorování skutečného předání.

Pokrytí se ukládá jako celá čísla po souborech, nikdy jako průměr procent. Větve se neměří, protože
stabilní rustc žádné neinstrumentuje. Každý odkaz do zdrojového
kódu vede na testovaný commit, nikdy na větev.

## Důkaz o verdiktu

Samotný verdikt je modelovaný v Leanu (`formal/GrandFinale/GrandFinale/Verdict.lean`). Věty
dokazují, že selhaný test, odmítnutý důkaz ani rozbitý běh nikdy nevedou na „prošlo“ a že povinné
očekávání bez běhu také ne. Důkazy se týkají modelu; kód v Rustu k němu drží testy, které modul
jmenuje, ne důkaz.

## V CI

Každý krok běží v jobu, který tytéž kontroly dělal vždycky, a svůj výstup uloží jako artefakt
`verification-raw-<jméno>`, i když selhal. Na `main` je drží jeden běh. Jeho job `report` z nich složí
zprávu, souhrn zapíše do běhu a zprávu uloží na 90 dní jako `verification-report`. Když zpráva
neprošla, a tedy i když je jen neúplná, job selže a nasazení neproběhne.

## Stránka s výsledky

Stránka <https://ifever.dev/overeni/> říká, jak dopadly kontroly právě nasazené verze. Stejná data jsou
v souboru <https://ifever.dev/verification/report.json>. Web se sestaví a projde v prohlížeči ještě
s textem „zatím nesebráno“ místo výsledků. Teprve když zpráva projde, příkaz `cargo xtask verify publish`
doplní výsledky do připravených míst a nic jiného nezmění, což job ověří otiskem každého souboru.

Nepovedený běh se nenasadí, a proto na stránce nikdy není. Takové běhy i jejich historie jsou
v [seznamu běhů](https://github.com/korczis/grand-finale/actions/workflows/pages.yml?query=branch%3Amain).

Pull request vlastní zprávu nemá, protože jeho kontroly jsou samostatné běhy.

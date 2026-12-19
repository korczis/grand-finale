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
cargo xtask verify run --step rust,msrv,scenarios,lean   # bez prohlížeče
node scripts/site-build.mjs && cargo build -p gf-cli     # krok prohlížeče testuje sestavený web
GF_CLI="$PWD/target/debug/grand-finale" cargo xtask verify run      # všechny kroky
```

Verze nástrojů jsou připnuté v `registry/verification.toml`. Když se nainstalovaná verze liší, krok
`rust` se nespustí a vypíše příkaz, který nainstaluje tu správnou. Výsledky jsou v
`target/verification/`: `raw/<krok>/` (vlastní výstup producentů a `step.json` s návratovými kódy,
verzemi a časy), `report.json` (zpráva), `judgement.json` (verdikt), `digest` a `summary.md`.

## Co znamená verdikt

- **Selhalo** (failed): selhal test, scénář nebo věta, nebo se producent zastavil dřív, než testoval.
  Selhání má vždy přednost před chybějícím důkazem.
- **Neúplné** (incomplete): nic neselhalo, ale povinný producent chybí, doběhl jen zčásti, byl zrušen
  nebo vypršel jeho čas, test ze seznamu se nespustil, nebo selhal příkaz, ačkoli žádný test neselhal.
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
stabilní rustc žádné neinstrumentuje. Změna pokrytí proti základu se počítá jen z čisté zprávy přesně
toho základního commitu; jinak souhrn řekne, že není k dispozici, a proč. Každý odkaz do zdrojového
kódu vede na testovaný commit, nikdy na větev.

## Jak dlouho hlášení trvá

`cargo xtask verify bench` změří každý krok zpracování na vstupech posledního lokálního běhu a na
syntetickém souboru JUnit s 50 000 testy. Vypíše tabulku a zapíše `bench.json`. Je to jen
diagnostika, ne brána: časy na sdíleném stroji kolísají, takže na číslu nic neselže. Paměť se
neměří.

Samotný verdikt je modelovaný v Leanu (`formal/GrandFinale/GrandFinale/Verdict.lean`). Věty
dokazují, že selhaný test, odmítnutý důkaz ani rozbitý běh nikdy nevedou na „prošlo“ a že povinné
očekávání bez běhu také ne. Důkazy se týkají modelu; kód v Rustu k němu drží testy, které modul
jmenuje, ne důkaz.

## V CI a v pull requestu

Workflow `pages` běží jednou pro každý pull request a každý push do `main`. Volá `ci.yml` a `lean.yml`
a jeho job `site` spouští testy v prohlížeči. Job `report` z výstupů složí zprávu i tehdy, když
některý job selhal. Souhrn zapíše do běhu a zprávu uloží jako artefakt `verification-report`.
Nasazení na něj čeká.

Workflow `verification` běží z výchozí větve a kód pull requestu nikdy nespouští. Zprávu čte jen jako
data a ověří, že patří k běhu a commitu, které uvádí GitHub. Na pull request pak napíše jeden
komentář, který udržuje aktuální, a kontrolu (check run) `verification report`. Ta je zelená jen pro
zprávu, která prošla.

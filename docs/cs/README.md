---
title: "Rychlý start (česky)"
description: "Rychlý start v češtině: co Grand Finale je, v jakém je stavu, jak sestavit web, udržet rozcestníky a spustit simulaci jádra."
---

# Rychlý start

**Vaše rozhodnutí. I když už je nemůžete udělat sami.**

Grand Finale je samohostovatelný systém pro kroky, které člověk předem autorizoval pro případ,
že ztratí kontakt se světem: je nezvěstný, zadržený, v nemocnici, izolovaný, pod tlakem nebo
prostě nedosažitelný. Člověk, kterému plán patří (principál), v něm určí, jak často potvrzuje,
že je v pořádku, koho se má systém zeptat, když se neozve, jak se odpovědi ověřují a co se smí
stát, za jakých podmínek a s jakým oprávněním.

Ztráta kontaktu je stav scénáře, nikdy ne prohlášení o smrti. Zmeškané potvrzení vede k
eskalaci nebo k pauze. Mlčení na kanálu, jehož zdraví nebylo ověřené po celé okno, je
**neznámý stav** a neznámý stav plán pozastaví. Smrt je samostatná událost, kterou musí doložit
nezávislý důkaz; plán ji z mlčení nikdy neodvozuje.

> [!IMPORTANT]
> Projekt je ve fázi simulace. Všechny kanály a účinky jsou simulované, data syntetická a
> každý skutečný adaptér je registrovaný jako neaktivní: popíše, co by potřeboval, a odmítne se
> vytvořit. Nepoužívejte ho k ochraně skutečných lidí, důkazů ani přístupových údajů.

Pojmy, které tu potkáte, vysvětluje [slovník](slovnik.md). Jak jeden cyklus rozhoduje, ukazuje
web na stránce [Jak to funguje](https://korczis.github.io/grand-finale/jak-to-funguje/).

## Co je dnes na `main`

| Část | Kde je | Stav (štítek podle `project.honest-status`) |
|---|---|---|
| Dokumentační web (Zola, Flowbite 4, Alpine.js, ECharts) | `main` | implemented (implementováno) |
| Rozcestníky `README.md` v každé složce | `main` | implemented (implementováno) |
| Git hooky a vrstva Majordomus (`.ai/`) | `main` | implemented (implementováno) |
| Jádro, simulátor, CLI a sestavení pro WASM | `main` | simulated (simulace) |

## Co budete potřebovat

- **Node.js 24** nebo novější (`package.json` vyžaduje `>=24.2`).
- **Zola** přesně ve verzi ze souboru `.zola-version`; sestavení webu jinou verzi odmítne.
- **`rsvg-convert`** (librsvg) pro obrázky sociálních karet.
- **[Majordomus](https://majordomus.dev)**: bez něj oba Git hooky odmítnou běžet.
- **Rust** jen pro jádro: rustup si verzi přečte ze souboru `rust-toolchain.toml`.

## Stažení a hooky

```sh
git clone https://github.com/korczis/grand-finale.git
cd grand-finale
git config core.hooksPath .githooks       # pre-commit a pre-push z repozitáře
```

Hook pre-commit spustí `majordomus doctor` a kontrolu rozcestníků nad tím, co je připravené ke
commitu; pre-push spustí `majordomus finish --check`. Hooky se neobcházejí (`--no-verify`).

## Web

Web se sestavuje jediným skriptem, stejně jako v CI:

```sh
npm ci                                    # závislosti webu podle package-lock.json
npm run site                              # node scripts/site-build.mjs: sestavení do site/public
npm run site:serve                        # totéž přes zola serve, pro lokální náhled
```

Sestavení nejdřív odmítne zastaralý rozcestník nebo ilustraci, pak Zola zkontroluje interní
odkazy a nakonec site-kit doplní SEO soubory a ověří výstup.

## Rozcestníky

Každá složka má `README.md` s front matter pro Zolu a generovanou oblastí, která vypisuje její
podsložky a soubory. Po přidání, přesunu nebo popisu souboru či složky:

```sh
npm run readme                            # přepíše rozcestníky všech složek
npm run readme:check                      # nic nezapíše; selže, když je některý zastaralý
```

Text mimo generovanou oblast píše autor, generovanou oblast nikdo ručně neupravuje.

## Jádro a simulace

Tyto příkazy spouští i CI:

```sh
cargo test --workspace --locked                           # všechny testy
cargo xtask gen --check                                   # vygenerované soubory jsou aktuální
cargo run --quiet --locked -p gf-cli -- check fixtures/scenarios   # každý scénář splní očekávání
```

Jeden scénář krok po kroku přehrajete příkazem `simulate` binárky `grand-finale` (crate
`gf-cli`), například ověřené mlčení, které skončí simulovaným předáním:

```sh
cargo run -p gf-cli -- simulate fixtures/scenarios/silent-release.scenario.json
```

nebo scénář, ve kterém principál odpoví včas a nic neeskaluje:

```sh
cargo run -p gf-cli -- simulate fixtures/scenarios/timely-confirmation.scenario.json
```

Výstupem je rozhodovací stopa: co by systém udělal a proč. Stejné scénáře běží v prohlížeči
na stránce [Simulace](https://korczis.github.io/grand-finale/simulace/).

Nic neodejde: simulované účinky zůstanou v lokální schránce (outbox), a s volbou
`--state <adresář>` se uloží do zadaného adresáře spolu s logem a stopou.

## Co dál

- [Jeden plán v prohlížeči a v příkazové řádce](../wiki/One-Plan-in-Browser-and-CLI.md):
  postup krok za krokem s otisky, které musí vyjít (anglicky).
- [Slovník pojmů](slovnik.md) s anglickými ekvivalenty, které používá kód a web.
- [CONTRIBUTING.md](../../CONTRIBUTING.md): jak navrhnout změnu (anglicky).
- [SECURITY.md](../../SECURITY.md): jak soukromě nahlásit zranitelnost (anglicky).
- Web projektu česky: <https://korczis.github.io/grand-finale/>, anglicky:
  <https://korczis.github.io/grand-finale/en/>.
- Pravidla, která jádro vynucuje: [Pravidla](https://korczis.github.io/grand-finale/pravidla/).

<!-- readme-index:begin: generated by scripts/readme-index.mjs, edit outside -->

**Path:** [Grand Finale](../../README.md) / [docs](../README.md) / Rychlý start (česky)

| File | What it is |
|---|---|
| [overeni.md](overeni.md) | Jak se ověřuje Grand Finale: jeden příkaz spustí testy, pokrytí, kontrolu nejstarší verze Rustu, scénáře, důkazy a prohlížeč a zprávu posoudí podle předem deklarované matice. |
| [slovnik.md](slovnik.md) | Slovník pojmů Grand Finale: český termín, anglický termín, který používá kód a web, a definice jednou větou. |

<!-- readme-index:end -->

# Vyhodnocení cyklu: jak plán dospěje k rozhodnutí

Plán říká, co se má stát, když se jeho principál přestane ozývat. Tato kapitola popisuje funkci, která plán čte a rozhoduje jeden cyklus za druhým. Tvrdí o ní tři věci: stejný vstup dá vždy stejné rozhodnutí, mlčení se počítá jen tehdy, když kanály prokazatelně fungovaly, a pochybnost plán zastaví, místo aby ho posunula dál. U každého tvrzení stojí, o co se opírá, a poslední oddíl říká, na co se nevztahuje.

## Tvrzení a jejich opora {#claim-and-ground}

Jde o funkci `evaluate(plan, log, now)` ve {{repo:crates/gf-engine/src/eval.rs|zdrojovém kódu jádra}}. Tvrdíme o ní trojí.

| Tvrzení | Opora |
|---|---|
| Stejný plán, záznam a okamžik dají stejnou stopu a restart na tom nic nezmění. | Testy `evaluation_is_deterministic_and_replays_from_the_log` a `restart_replays_the_log_and_runs_each_effect_once` |
| Mlčení se počítá jen na kanálech, které byly ověřeně zdravé po celé okno. | Věta `inv003_unknown_completeness_pauses` nad formálním modelem a testy uvedené u ní |
| Zmeškané potvrzení se nikdy nezmění v tvrzení, že někdo zemřel. | Věta `inv002_missed_checkin_never_asserts_death` nad formálním modelem |

Návrh je deterministický stavový automat, který se pokaždé znovu přehraje nad uspořádaným záznamem {{ref:schneider-1990}}. Stav se nikam neukládá, vždy se spočítá ze záznamu. Po restartu proto není co obnovovat a rozhodnutí si může zopakovat každý, kdo má plán a záznam.

Stejně důležité je, co záznam říct nemůže. V systému, kde zpoždění nemá žádnou mez, se ze samotného mlčení nepozná, jestli se účastník zastavil, nebo je jen pomalý {{ref:fischer-1985}}. Jádro proto chce ještě jiný druh důkazu, zdraví kanálů, a výsledek `unknown` vede jako samostatný. Všechny věty i s testy a mezerami jsou v {{repo:formal/invariants.toml|soupisu invariantů}}.

## Průchod vyhodnocením {#the-evaluation-loop}

Jedno volání má čtyři kroky a pokaždé začíná na začátku záznamu.

1. **Plán.** Neplatný plán skončí stavem `invalid` (`plan.invalid`). Revize bez platné autorizace skončí stavem `paused` (`plan.unauthorized`). Politiky plánu se načtou jednou za volání.
2. **Příjem záznamu.** Čtení končí u první položky přijaté po okamžiku `now`. Položka se špatným časem, na špatné pozici nebo s časem přijetí, který jde pozpátku, se odmítne. Opakování, které už žádný krok nemůže potřebovat, se zahodí. Která kopie podepsaného prohlášení platí, rozhodne krok, který ji čte ({{wiki:Evidence-and-Trust|Evidence and Trust}}, anglicky).
3. **Cykly.** Každý cyklus, který se otevřel nejpozději v okamžiku `now`, projde jádro od uzlu plánovače. V každém uzlu se vydá po hraně podle jeho výsledku, dokud cyklus neskončí jedním ze způsobů v tabulce.
4. **Stopa.** Události se seřadí podle času a události ze stejného okamžiku si nechají pořadí, ve kterém vznikly. Stopa obsahuje cykly s jejich cestami a termíny, každou událost s označením pravidla, záměry a žádosti, na které odpovídají simulované strany. Její otisk je SHA-256 nad kanonickým JSON celé stopy.

| Jak cyklus skončí | Výsledek cyklu | Stav stopy, je-li cyklus poslední |
|---|---|---|
| Uzel ještě čeká a jeho termín je až po `now` | `pending` | `awaiting` s termínem v `next_deadline` |
| Dojde do uzlu `complete` | `confirmed` nebo `missed` | vyhodnotí se další cyklus |
| Principál ho odvolá | `cancelled` (`cycle.stood_down`) | vyhodnotí se další cyklus |
| Pozastaví se | `paused` | `paused` s uzlem a důvodem |
| Akce má svůj účinek | `effected` | `effected`: plán končí |

Když se další cyklus otevírá až po `now`, stav je `awaiting` a termínem je toto otevření. Jedno volání vyhodnotí nejvýš {{n:max_cycles}} cyklů. Pak skončí stavem `paused` a důvod žádá, aby se záznam rozdělil.

## Stav jednotlivých částí {#status}

Části vyhodnocení nejsou stejně daleko a v ostrém provozu neběží žádná.

| Část | Stav |
|---|---|
| Plánovač cyklů, okna, počítadlo zmeškání, eskalace, meze lhůty pro přátele | {{status:implemented}} |
| Výzvy a dotazy na přátele (záměry `simulated_challenge` a `simulated_escalation_notice`) | {{status:simulated}} |
| Služba, která jádro volá podle skutečných hodin | {{status:proposed}} |

## Cyklus {#the-cycle}

Plán je graf jednoho cyklu a opakuje ho plánovač; žádná hrana nevede zpátky. Na obrázku je referenční plán. Kudy jím cyklus projde, závisí na třech otázkách v tomto pořadí: odpověděl principál vědomě, byly kanály ověřeně zdravé a zastihli principála přátelé?

<!-- figure -->

## Kdy je cyklus na řadě {#when-a-cycle-is-due}

Cyklus *k* je na řadě v čase `first + k * every`; obě hodnoty určuje uzel `schedule`. Dlouhá eskalace může cyklus uzavřít až po začátku dalšího termínu. Další cyklus se pak otevře v prvním termínu, který není dřív než toto uzavření. Dva cykly tedy nikdy neběží zároveň.

## Okno {#the-window}

Okno čeká na vědomé potvrzení a jeho konec sám o sobě nic nedokazuje. Uzel `challenge` nejdřív pošle na své kanály čerstvou výzvu. Uzel `window` pak čeká po dobu `duration` a skončí jedním ze čtyř způsobů.

| Výsledek | Kdy nastane | Označení pravidla |
|---|---|---|
| `confirmed` | Přišlo tolik vědomých odpovědí na různých kanálech, kolik žádá `required_confirmations` | `window.confirmed` |
| `elapsed` | Potvrzení nepřišlo a aspoň `min_healthy_channels` kanálů bylo po celé okno ověřeně zdravých a úplných | `window.elapsed_healthy` |
| `unknown` | Potvrzení nepřišlo a ověřených kanálů je méně | `window.unknown_observation` |
| `sos` | V otevřeném okně přišlo platné podepsané volání o pomoc a plán pro ně má cestu | `window.sos` |

Okno, které skončilo bez potvrzení, čeká na hlášení o zdraví kanálů, nejdéle {{n:health_settle_hours}} h. Pokud mezitím uplyne další termín, otevře se další cyklus později, jak je popsáno výše. Okno dlouhé jako celá perioda tak může vynechat každý druhý cyklus a plán se pak ptá jen v polovině termínů; validátor na to upozorní (`window_fills_the_period`).

I ověřené mlčení se dá vzít zpět. Když pozdější hlášení ukáže, že v okně byl výpadek, plán se kdykoli před účinkem pozastaví (`pause.silence_withdrawn`). Bez odborných slov to vysvětluje pravidlo {{rule:unknown-is-not-silence|Neznámý stav není mlčení}}.

## Počítadlo zmeškání {#the-miss-counter}

Jádro počítá, kolik cyklů po sobě zůstalo bez odpovědi, aby politika mohla počkat na víc než jeden. Cyklus uzavřený jako `confirmed` i cyklus odvolaný počítadlo vynuluje, cyklus `missed` ho zvýší. S počtem se uchovávají i okna započtených cyklů. Když se později ukáže, že jedno z nich byl výpadek, plán se pozastaví, jakmile současné okno skončí bez odpovědi.

## Větvení {#the-branch}

Po ověřeném mlčení se plán může zeptat politiky, kudy dál. Uzel `branch` v referenčním plánu nabízí tři cesty: `escalate` se zeptá přátel, `recheck` uzavře cyklus jako zmeškaný a zkusí to v dalším a `review` plán pozastaví, aby se na něj podíval člověk. Počítadlo zmeškání čte politika jako `ctx.missed_cycles`. Selhání politiky nebo cesta, kterou plán nezná, znamená `unknown` ({{wiki:Rhai-Policy-Sandbox|Rhai Policy Sandbox}}, anglicky).

## Dotaz na přátele {#escalation-to-friends}

Přátel se plán ptá, jestli principála zastihli, nikdy na to, jestli zemřel. Uzel `attestation` zaznamená dotaz (`attestation.escalated`) a čeká, dokud neuplyne lhůta.

- **Lhůta.** Výchozí délku určuje `duration`. Politika smí navrhnout jinou v hodinách a hostitel ji přijme jen mezi `min_grace` a `max_grace`.
- **Kontakt.** Když aspoň tolik přátel, kolik říká `contact_threshold`, potvrdí, že principála zastihli, cyklus se uzavře jako potvrzený (`attestation.contact_confirmed`).
- **Konec sběru.** Když lhůta uplyne bez toho (`attestation.collected`), uzel `quorum` spočítá různé přátele, kteří potvrdili `no_contact`. Politika smí jeho práh jen zvýšit, nikdy snížit.
- **Pozdní odpověď.** Principál může cyklus odvolat i během dotazování (`evidence.accepted.late_confirmation`), a to vlastním klíčem nebo kódem. Odpověď klíčem určeným jen pro odpovědi nestačí (`evidence.rejected.response_key_cannot_stand_down`).

| Výsledek shody přátel | Označení pravidla | Co následuje v referenčním plánu |
|---|---|---|
| `met` | `quorum.met` | předání, před kterým se ještě musí shodnout koordinátoři a uplynout ochranná lhůta ({{wiki:Actions-and-Recovery|Actions and Recovery}}, anglicky) |
| `unmet` | `quorum.unmet` | pauza: chybějící shoda nikdy nic nepovolí |
| `unknown` | `quorum.conflict`, nebo selhání politiky | pauza |

## Pauzy {#pauses}

Pauza plán zastaví, dokud principál neautorizuje novou revizi. Záměrně ji vyvolá uzel `pause`. Stejně skončí i výsledek `unknown`, pro který plán nemá hranu (`pause.implicit_unknown`), takže k účinku nevede ani pochybnost, na kterou autor plánu nepomyslel. Pozastavená stopa nese důvod a nic dalšího se už nevyhodnotí.

## Referenční plán v číslech {#the-reference-plan-in-numbers}

Tabulka se čte přímo z plánu na obrázku, tedy z {{repo:fixtures/plans/journalist.plan.json|plánu vymyšleného novináře}}. Vymyšlení jsou i všichni lidé v něm.

{{table:plan}}

## Situace, které to prověřují {#scenarios-that-exercise-it}

Každý řádek je běh jádra pořízený při sestavení této stránky a jeho název vede tam, kde si ho můžeš přehrát. Otisk patří celé stopě: změní ho změna kterékoli události.

{{table:results}}

Stejné běhy jde zopakovat v příkazové řádce; příkazy jsou na stránce {{wiki:Build-and-Verify|Build and Verify}} (anglicky).

## Meze {#limits}

Tvrzení výše platí pro samotné vyhodnocení a pro to, co dostane na vstupu. Čtyři věci stojí mimo ně.

- **Hlášením o zdraví kanálů se věří.** Hrají roli detektoru selhání, a ten se může mýlit {{ref:chandra-1996}}. Když hlášení označí mrtvý kanál za zdravý, z výpadku se stane ověřené mlčení. Požadavek na víc zdravých kanálů jen znamená, že takových omylů musí být víc.
- **Ověřené mlčení vypovídá o kanálech, ne o člověku.** Říká, že odpověď by dorazila. Neříká, proč žádná nepřišla.
- **Věty mluví o modelu.** Formální model popisuje jádro znovu a ručně. Spojují je testy; že se kód v Rustu modelu rovná, nedokazuje nic ({{repo:formal/README.md|meze důkazů}}, anglicky).
- **Jádro se samo nezavolá.** Dokud není služba, která ho volá, je neprovedené volání termínem, kterého si nikdo nevšimne. Cena jednoho volání navíc roste s počtem cyklů krát délka záznamu.

---
title: "Slovník"
description: "Slovník pojmů Grand Finale: český termín, anglický termín, který používá kód a web, a definice jednou větou."
---

# Slovník

Každý pojem má český termín, anglický termín, který používají kód, schémata plánu a anglický
web, a definici jednou větou. Názvy v `kódu` jsou identifikátory a nepřekládají se.

## Lidé a role

<!-- glossary:begin people (generated from registry/glossary.toml) -->
| Česky | Anglicky | Definice |
|---|---|---|
| principál | principal | Člověk, kterému plán patří: předem rozhodl, co se má stát, a jen on smí plán autorizovat, potvrzovat výzvy a odvolat účinek. |
| přítel, důvěryhodný kontakt | friend, trusted contact | Registrovaná osoba s vlastním klíčem, kterou se plán zeptá, zda principála zastihla, když se principál neozve. |
| ověřovatel | verifier | Kdokoli, jehož podepsaná prohlášení plán přijímá (principál, přítel, koordinátor), vždy s registrovaným veřejným klíčem a rolí. |
| koordinátor | coordinator | Nezávislý uzel, který potvrzuje, že vidí stejný stav plánu, než smí účinek pokračovat; v této verzi je simulovaný. |
<!-- glossary:end people -->

## Plán

<!-- glossary:begin plan (generated from registry/glossary.toml) -->
| Česky | Anglicky | Definice |
|---|---|---|
| plán | plan | Typovaný acyklický graf jednoho cyklu (`grand-finale.plan/v1`), který říká, kdy se ověřuje, koho se systém ptá, jak se důkazy ověřují a co se za jakých podmínek smí stát. |
| scénář | scenario | Popis situace v čase (`grand-finale.scenario/v1`), kterým simulátor přehraje plán se syntetickými událostmi a ověří očekávaný výsledek. |
| revize plánu | plan revision | Konkrétní verze plánu; běžet smí jen revize, kterou principál autorizoval. |
| otisk plánu | plan digest | SHA-256 kanonické podoby plánu bez autorizace a bez rozložení v editoru, tedy přesně to, co principál podepsal. |
| autorizace | authorization | Podpis principála nad otiskem plánu; jakákoli změna obsahu ho zneplatní a plán se pozastaví. |
| kanonický JSON GF-CJ1 | GF-CJ1 canonical JSON | Jednoznačný zápis JSON, nad kterým se počítají otisky a podpisy, aby stejný obsah dal vždy stejné bajty. |
| politika | policy | Skript v jazyce Rhai, který navrhuje cestu nebo hodnotu v mezích uzlu; rozhoduje a vynucuje vždy Rust hostitel. |
| validátor | validator | Statická kontrola plánu před spuštěním, která mimo jiné odmítne plán porušující invariant S1. |
<!-- glossary:end plan -->

## Cyklus a jeho uzly

<!-- glossary:begin cycle (generated from registry/glossary.toml) -->
| Česky | Anglicky | Definice |
|---|---|---|
| cyklus | cycle | Jedno opakování plánu od výzvy po uzavření; opakování nese uzel `schedule`, nikdy hrana grafu. |
| plánovač | schedule | Vstupní uzel každého cyklu, podle kterého je cyklus *k* na řadě v čase `first + k * every`. |
| výzva | challenge | Čerstvá žádost o potvrzení s vlastním jednorázovým kódem (nonce), vázaná na plán, cyklus a účel, takže stará odpověď neplatí. |
| okno | window | Doba, po kterou plán čeká na vědomé potvrzení principála. |
| potvrzení | confirmation | Vědomá podepsaná odpověď principála na čerstvou výzvu doručená v okně; aktivita ani otevření odkazu potvrzením nejsou. |
| větvení | branch | Uzel, ve kterém politika vybere jednu z deklarovaných cest. |
| atestace | attestation | Podepsané prohlášení přítele, zda principála zastihl (`contact`) nebo ne (`no_contact`), vázané na plán, cyklus a výzvu. |
| akce, účinek | action, effect | Předem autorizovaný krok plánu (zpráva, předání, zveřejnění), který má vlastní podmínky a v této verzi je vždy simulovaný. |
| pauza | pause | Bezpečné zastavení plánu, dokud principál neautorizuje novou revizi. |
| uzavření cyklu | complete | Konec cyklu: `confirmed` vynuluje počítadlo zmeškání, `missed` ho zvýší. |
<!-- glossary:end cycle -->

## Stavy a výsledky

<!-- glossary:begin states (generated from registry/glossary.toml) -->
| Česky | Anglicky | Definice |
|---|---|---|
| ztráta kontaktu | loss of contact | Stav scénáře, kdy plán nedostal platné potvrzení; vede k eskalaci nebo k pauze a nikdy není prohlášením o smrti. |
| ověřené mlčení | verified silence (`elapsed`) | Okno skončilo bez potvrzení a všechny požadované kanály byly po celé okno prokazatelně zdravé a úplné. |
| neznámý stav | unknown (`unknown`) | Výsledek, kdy nelze doložit, že pozorování bylo úplné (nebo politika selhala); neznámý stav plán pozastaví a nikdy nevede k účinku. |
| zdraví kanálu | channel health | Hlášení, zda kanál po dané období doručoval zdravě a úplně; bez něj se mlčení nepočítá. |
| eskalace | escalation | Přechod od mlčení principála k dotazu na registrované přátele. |
| shoda přátel | friends' quorum (`quorum`) | Splněna (`met`), když aspoň *k* různých přátel s různými klíči atestuje, že principála nezastihli. |
| shoda uzlů (serverů) | node agreement | Nezávislí koordinátoři podepíšou stejnou revizi plánu, cyklus, akci, kolo, pozici důkazů a termín; bez shody nastává pauza. |
| ochranná lhůta | hold (grace period) | Čas mezi shodou a účinkem, během kterého může principál účinek ještě zrušit. |
| odvolání | stand-down | Podepsané prohlášení principála, které účinek zruší, pokud dorazí do konce ochranné lhůty; pozdější odvolání se jen zaznamená. |
| invarianty S1 a R1 | safety invariants S1 and R1 | Každá cesta k akci projde ověřeným mlčením a splněnou shodou přátel a nikdy neznámým stavem: S1 to kontroluje validátor staticky, R1 runtime na skutečné cestě (v rozhodovací stopě jako `invariant.r1`). |
<!-- glossary:end states -->

## Důkazy a běh

<!-- glossary:begin running (generated from registry/glossary.toml) -->
| Česky | Anglicky | Definice |
|---|---|---|
| log důkazů | evidence log | Jen připisovaný záznam podepsaných důkazů, ve kterém pozici a čas přijetí přiděluje hostitel, nikdy odesílatel. |
| kanál | channel | Cesta, kterou chodí výzvy a odpovědi (e-mail, SMS, Git a další); v této verzi jsou všechny kanály simulované. |
| rozhodovací stopa | trace | Deterministický výstup vyhodnocení: co by systém udělal a proč, se svým otiskem. |
| záměr | intent | Účinek, který by vyhodnocení spustilo; jádro záměry jen vytváří a samo nic neodesílá. |
| adaptér | adapter | Typovaná hranice mezi jádrem a okolím (hodiny, důkazy, úložiště, koordinace, akce). |
| neaktivní adaptér | inert adapter | Skutečný adaptér registrovaný jen jako popis toho, co by potřeboval; odmítne se vytvořit, takže skutečný účinek nevznikne. |
| simulovaný účinek | simulated effect | Účinek zapsaný do lokální schránky (`effect.simulated_release`, `effect.simulated_notify`), který neopustí proces. |
| testovací klíč | test key | Veřejně odvoditelný klíč, kterým podepisují fixtures a simulátor; neplatí pro žádnou službu a skutečný plán ho nesmí použít. |
<!-- glossary:end running -->

## Stav schopností

Každá funkce, integrace a stránka uvádí právě jeden z těchto pěti štítků (pravidlo
`project.honest-status`). Štítek se píše v kanonické anglické podobě, česky je jen vysvětlen.

| Štítek | Česky | Definice |
|---|---|---|
| proposed | návrh | Popsáno slovy, nic není postaveno. |
| illustrated | ilustrováno | Ukázka nebo obrázek, které nepohání jádro. |
| simulated | simulace | Poháněno jádrem nad syntetickými daty, bez možnosti skutečného účinku. |
| implemented | implementováno | Skutečný kód existuje a je otestovaný, ale ještě neběžel v provozu. |
| operationally verified | ověřený provoz | Běželo v provozu a je to doložené důkazy. |

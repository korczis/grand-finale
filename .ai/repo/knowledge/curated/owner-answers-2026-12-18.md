---
schema: knowledge/v1
id: owner-answers-2026-12-18
kind: knowledge
class: fact
title: "Owner answer of 2026-12-18: the remaining work is split into .ai plan issues"
description: "The owner's answer, verbatim, to how the request to split the work into smaller tasks is meant: each remaining step becomes its own issue in .ai/repo/project, with its own branch, pull request and CI."
status: verified
epistemics: decided
date: 2026-12-18
tags: [planning, decision, owner]
route: project
provenance:
  origin: authored
---

# Owner answer of 2026-12-18

Asked through the question dialog in session 0c79eb9d-1937-449e-be67-a377694e6c2f on
2026-12-18, after the owner had written "rozdel si na mensi ukoly" (split it into smaller
tasks) three times. Question and answer are quoted verbatim.

## Smaller tasks

- Question: "Píšeš „rozděl si na menší úkoly“ už potřetí a moje tabulky kroků to zřejmě
  neřeší. Jak to myslíš?"
- Answer: "Issues v .ai plánu (Recommended)"
- Consequence: milestone M005 and issues I0020-I0028 under `.ai/repo/project/`; each issue
  lands from its own `<type>/<slug>` branch and pull request with its own CI, and is stamped
  done only with its served commit and a real-browser check as evidence.

## Standing order: interlink, derive, enforce, close (chat, same session)

Written by the owner in chat on 2026-12-18, together with the PRE-ALPHA ship mission, quoted
verbatim:

> vsude kudy jdes, tak propojuj linky, pridavej interaktivotu, sjednocuj, unifikuj, uzavirej
> issues, milestones / vse zhutnuj, propojuj, odvozuj, derive, infere, dynamic, generic,
> documentuj v .ai, enforce, updatuj veskre pages, public homepage, hezky to promo, moc moc
> pekny

Applied as a working rule for every change in this repository:

- Every change links what it touches: each mention leads to its page, source or record, and a
  connection inside a page is a link to both ends.
- Whatever data can give is derived through `cargo xtask gen`, never typed, and `gen --check`
  refuses stale output.
- A capability with state to show gets an interactive view on the page that explains it.
- Each landed change stamps its issue done once production serves it and a real browser checked
  it, and the milestone closes with its last issue.
- Pages, the public homepage and its promotion are kept at the owner's bar with each change;
  the mission's own record is `pre-alpha-mission-2026-12-18`.

## Safety Sessions and geofencing: when

Asked through the question dialog in session 0c79eb9d-1937-449e-be67-a377694e6c2f on
2026-12-18, after the owner pasted "GRAND FINALE — SAFETY SESSIONS & GEOFENCING" (the text
arrived cut off after its section 1). Question and answer verbatim:

- Question: "Zadání „SAFETY SESSIONS & GEOFENCING“ přišlo useknuté (končí v sekci 1 u
  „Previously observed HEAD“). Je to nová produktová oblast se sledováním polohy, novou knihovnou
  MapLibre (blokující pravidlo visual-stack ji nezná) a výstrahami. Kdy ji máme začít?"
- Answer: "Zapsat teď, stavět po pre-alpha (Recommended)"
- Consequence: ADR 0015 (proposed) and milestone M014 with issues I0111-I0123, sliced in the
  brief's delivery order once its full text arrived; no code before the pre-alpha journey test
  passes on production.
- Superseded later the same day: the owner ran `/orchestrate` with the full brief and the words
  "udelej kompoennty, layoutu, sjednot, rozvin, paramtrizuj, derived, infered, dynamic, generic
  + poctivivy pribeh" (session 0c79eb9d-1937-449e-be67-a377694e6c2f). Building M014 starts now,
  in the brief's order, beside the pre-alpha queue; every page states what is built and what is
  not.

## Hosted CI stall: wait, no self-hosted runner

2026-12-18 about 02:35Z, session 0c79eb9d-1937-449e-be67-a377694e6c2f. GitHub Actions had run
almost no hosted job on the korczis account for about an hour (grand-finale: 37 runs queued, one
job started in that hour; prismatic-majordomus and korczis.github.io stalled too). Actions were
enabled and the account's Actions usage cost nothing. Question and answer verbatim:

- Question: "GitHub Actions má na účtu korczis skoro hodinu 0 běžících jobů (grand-finale: 37 ve
  frontě, za hodinu se rozběhl jediný job; prismatic-majordomus a korczis.github.io stojí taky).
  Actions jsou zapnuté a vyúčtování ukazuje 0 Kč. Čekají na to #48 (graf), #52 (laťka
  /pro-koho/) a 11 PR Safety enginu. Co s tím?"
- Answer: "Čekat na hosted (Recommended)"
- Consequence: no self-hosted runner is registered for this public repository and no queued run
  is cancelled; the merge queue waits, and work continues locally with the site build and the
  Playwright suite run as CI runs them.

## Safety Sessions brief pasted into the homenet loop: handed to this repository

2026-12-18, relayed by the homenet session ("Majordomus tailnet dokumentace"), which asked the
owner through AskUserQuestion where the pasted Grand Finale Safety Sessions brief should run.
Answer as relayed verbatim: "Hand it to that session (Recommended)", meaning the session that owns
~/dev/grand-finale. The homenet session touches nothing here and records the same answer in its
own repository. Consequence: the brief is the same mission already sliced as M014 (ADR 0015,
issues I0111-I0146); its order, two reference scenarios first, is the order the engine stack
(#47 to #59) follows.

## The "next clean push" plan: branches, lanes and merges

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 02:38Z, because the plan's rule 0.1 asks to stop on a conflict with a repository rule.
The plan is quoted in [next-clean-push-2026-12-18](next-clean-push-2026-12-18.md).

- Question: "The \"next clean push\" plan asks for one branch, push/clean-integration, with one
  draft PR for S00–S50. The repo rule fleet.landed-work-names-its-issue requires one issue per
  branch, with the issue's slug in the branch name. Which should win?"
- Answer: "Small PRs per issue (Recommended)"
- Question: "Three sessions work in the repo (engine/integrator, me on site/docs, the Lean/mesh
  peer). Who takes which parts of the plan?"
- Answer: "By current lanes (Recommended)"
- Question: "The plan says to ask you before every merge or Pages deploy. Today the integrator
  merges the queue and Pages deploys from main on its own. How should merges go for this plan's
  PRs?"
- Answer: "Ask at milestones (Recommended)"
- Consequence: a branch and pull request per plan issue; the engine session takes S04 and
  S06-S22 (S21 with the formal session), the site and docs session S00-S03, the site-side
  derivations of S23-S34 and S35-S50; the owner approves before the safety fixes land and
  before S49. The ADR the plan calls 0011 is 0016 (0011 is taken).

## The "next clean push" plan: S03, the order of the site lane

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 03:40Z, after a fifteen-point summary of S01-S02 ([Derivation Map](../../../../docs/wiki/Derivation-Map.md)),
as the plan's S03 asks.

- Question: "S03 of the \"next clean push\" plan: do you approve the summary above (15 points)
  and this order for my lane?"
- Answer: "First path, then derivations (Recommended)"
- Consequence: the site lane first delivers the first person's path of the owner's brief of
  2026-12-18 and S35/S36 (M001); then the derivations by staleness: S33 (Roadmap, ADR index,
  status notes), S26a (the false "schemas generated" claim), S23, S24/S25, S27/S30, S28/S29, S32,
  S34, then S37-S48.

## The stand-down repair of #84 and the old stack #8, #10, #12

Asked through the question dialog in session df513bc2-5945-44b5-ba6d-cea781777b2e on 2026-12-18
at about 04:45Z, in Czech; quoted as asked.

- Question: "PR #84 opravuje chybu enginu: podepsané odvolání (stand-down) se neuplatní, když v
  daném kole už některý server nesouhlasil, a simulované předání pak přesto proběhne. Oprava mění,
  co engine rozhodne, proto potřebuje tvůj souhlas. Mám ji sloučit do main, až projdou její
  kontroly?"
- Answer: "Ano, sloučit (Recommended)"
- Question: "Staré PR #8 (katalog entit), #10 (vzhled odvozený z AlgoGlyphu) a #12 (typografie)
  nejsou v main a kolidují s webem, který mezitím vznikl jinak. Co s nimi?"
- Answer: "Převzít jen užitečné (Recommended)"
- Consequence: #84 lands once its checks pass. What today's site lacks is carried over from #8,
  #10 and #12 into new pull requests, and the three are closed with a link to them; the old
  design does not replace today's.

## The site's palette: today's blue

In the same session, typed by the owner in the chat at about 06:15Z, after being told that #10
left one choice, AlgoGlyph's orange palette or today's blue.

- Owner, verbatim: "dnesni modra"
- Consequence: the site keeps its blue brand. #10 (the palette and surfaces derived from
  AlgoGlyph) is closed unmerged, and no generator recolours the site from AlgoGlyph. AlgoGlyph
  stays the source of kernels, not of colours.

## Build folders of merged branches, deleted for disk space

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18 at
about 07:35Z, in Czech; quoted as asked.

- Question: "Na disku je 30,5 GiB volných, pod tvou hranicí 35 GiB pro stavby, takže testy Grand
  Finale stojí. Smím smazat překladové složky `target` ve třech pracovních stromech už sloučených
  větví: feat/bilingual-site (3,5 GB), feature/every-facet-value-is-a-route (2,1 GB) a
  feat/simulation-story (1,0 GB)? Nejsou moje ani orchestračního sezení. Git je ignoruje, stromy
  nemají necommitované změny a žádný proces v nich neběží."
- Answer: "Smazat ty tři složky (Recommended)"
- Consequence: the folder of feat/bilingual-site was deleted; the other two were already gone by
  then. The answer covers these three folders only.

## A health report that promises the future (I0204)

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18 at
about 09:30Z, in Czech; quoted as asked.

- Question: "V enginu Grand Finale jsme našli bezpečnostní mezeru (I0204). Hlášení „kanál je zdravý“
  smí pokrýt i čas, který ještě nenastal. Když monitor v den 0 ohlásí zdraví na celý týden a v den 3
  spadne, engine bere ticho jako ověřené a začne se ptát přátel; správně by se měl zastavit. Ověřeno
  v příkazové řádce. Předání je dnes jen simulované, nikomu tedy nic nehrozí. Oprava ale změní
  zaznamenané otisky simulací. Jak s ní naložit?"
- Answer: "Opravit hned (Recommended)"
- What the option said: "Hlášení bude platit jen do chvíle, kdy přišlo. Cena: změní se otisky
  uložených scénářů a simulátor musí posílat hlášení průběžně. Uděláme to jako samostatný PR se
  záznamem rozhodnutí a nezávislou kontrolou."
- Consequence: the repair lands as its own pull request with a decision record and an independent
  review; the recorded digests of the scenarios may change in it.

## The finished repairs land and are deployed

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18
at about 14:05Z, in Czech; quoted as asked.

- Question: "Smím sloučit hotové opravy Grand Finale a nasadit je na web? Balík #117 (větev
  integrate/second-train) blokovaly testy písma na Linuxu. Oprava #121 je teď v CI celá zelená, ale
  její sloučení do větve balíku mi oprávnění dvakrát odmítlo. Na webu běží verze 26a9529c a její
  produkční kontrola je červená kvůli jednomu testu, který opravuje #122."
- Answer: "Sloučit celou řadu (Recommended)"
- What the option said: "#121 do větve integrate/second-train, pak do main postupně #122, #117, #118
  a #119. Každý až se zeleným CI a až web poslouží předchozí verzi. Každé sloučení do main nasadí
  veřejný web; po každém zkontroluji produkci."
- Consequence: the five land in that order, each with a green CI and after production serves the
  one before it. The answer covers these five pull requests only.

## The wiki is published once, after the approved pull requests

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 14:45Z, in Czech; quoted as asked.

- Question: "Smím zveřejnit wiki projektu Grand Finale na GitHubu? Naposledy se publikovala dnes v
  01:32 a chybí v ní mimo jiné návod, jak stejný plán vyzkoušet v prohlížeči a v příkazové řádce.
  Zkušební běh ukázal změnu 60 ze 78 stránek: 14 nových, 1 odstraněná (docs-adr, už nemá zdroj),
  ostatní upravené. Žádnou z nich nikdo neupravoval ručně."
- Answer: "Ano, po sloučení řady (Recommended)"
- What the option said: "Zveřejním ji jednou, až budou v main PR #122, #117, #118 a #119, které jsi
  už schválil. Wiki pak bude odpovídat webu. Cena: návod tam bude až po nich, podle fronty CI
  nejspíš za několik hodin."
- Correction: the question miscounted. The dry run had 15 new pages, 44 updated and 1 removed.
- Consequence: `scripts/wiki-sync.sh --apply` runs once, from main, after those four are merged, with
  the digest of a new dry run. A page that someone edited by hand by then stops it and is asked
  about again.

## Build output of an ended session is deleted

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18
at about 16:07Z, in Czech; quoted as asked.

- Question: "Na Macu je volných 39,7 GiB, ale buildy smějí začít až od 40 GiB, takže teď stojí moje
  kontrola příběhu motorkáře (#112) a jízdy po minutách (#120) a za ní další dvě relace. Místo drží
  výstupy buildů po relaci, která už skončila, ve složkách grand-finale-wt/feature/shorter-pages
  (asi 4,0 GiB), feature/whole-plan-player (0,4 GiB) a feature/navigation-redesign (0,6 GiB). Nic
  v nich neběží a git tyto výstupy ignoruje. Smím je smazat?"
- Answer: "Ano, ve všech třech (Recommended)"
- What the option said: "Smažu jen složky target, site/public, test-results a node_modules,
  dohromady asi 5 GiB. Zdrojové soubory, větve i 6 neuložených změn v shorter-pages zůstanou. Cena:
  kdo na těch větvích bude pokračovat, musí je znovu sestavit."
- Consequence: deleted at 16:08Z; `df` read 39.65 GiB free before and 43.57 GiB after. The branches and
  the six uncommitted changes in feature/shorter-pages are untouched. The answer covers these three
  worktrees only.

## The third train, the rule explorer, and the design of I0196

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18
between 17:35Z and 17:59Z, in Czech; quoted as asked.

- Question: "Smím sloučit PR #125 v Grand Finale do main a tím ho nasadit na veřejný web? Spojuje
  pět hotových větví: každé publikum se otevře ve svém pohledu, ovládací prvky na telefonu mají
  aspoň 44 px, stránky konektorů říkají, co konektor neumí, a odkazují na schéma svých dat. V enginu
  přibývá jen poznámka v záznamu, když odvolání přijde pro kolo, které neběží; rozhodnutí ani účinky
  se nemění. Zapisuje také 37 hotových úkolů. Druhá relace ho zkontrolovala bez námitek."
- Answer: "Sloučit (Recommended)"
- What the option said: "Až bude celé CI zelené a až web poslouží a ověří #119. Po nasazení
  zkontroluji produkci. Cena: změní se otisk jednoho uloženého scénáře (early-stand-down)."
- Question: "Smím po #125 sloučit a nasadit i PR #123? Stránka každého pravidla nově ukáže jeden
  případ, který pravidlo přijme, a jeden, který odmítne. Oba spočítá skutečné jádro, čtenář je může
  změnit a spustit znovu, a u pravidla je odkaz na funkci a test, které ho hlídají. Simulace ani
  rozhodování jádra se nemění. Připravila ho jiná relace a musí ho ještě spojit s #125."
- Answer: "Sloučit (Recommended)"
- What the option said: "Až bude spojený s #125, celé CI zelené a web poslouží a ověří #125. Cena:
  jedno další nasazení, zhruba hodina čekání na CI a kontrolu produkce."
- Question: "Schvaluješ dodatečně návrh opravy enginu I0196? Je na main už od rána, ale tvůj souhlas
  s návrhem, který úkol vyžaduje, jsem v záznamech nenašel. Dřív platilo: když odvolání přišlo před
  začátkem kola a pak znovu včas, engine to včasné zahodil jako kopii a simulované předání proběhlo.
  Teď včasné odvolání kolo zastaví. Kopie se dál nikdy nepočítá dvakrát do kvora."
- Answer: "Schvaluji (Recommended)"
- What the option said: "Zapíšu tvou odpověď do repozitáře a úkol uzavřu. Kód se nemění."
- Consequence: #125 and then #123 land, each with green CI and once production serves and has
  verified the one before it.
- Correction to the third question: it said that no approval of I0196 was on record. One was. The
  issue's own `why` quotes "Ano, opravit (Recommended)" and "Ano, opravit stejně (Recommended)" from
  session df513bc2, given before the repair landed. The question was not needed; the answer agrees.

## The fourth train, and the wiki once more

Asked through the question dialog in session 73aad0a5-ca32-479d-b84c-8ebd2180fb3e on 2026-12-18 at
19:01Z and answered at 19:35Z, in Czech; quoted as asked.

- Question: "Smím nechat sloučit PR #128 v Grand Finale do main a tím ho nasadit na veřejný web?
  Přináší celou cestu motorkáře Jonáše od příběhu až po příkazovou řádku a jeho jízdu minutu po
  minutě (odchod z trasy, ztracená poloha, zapomenuté ohlášení). K tomu tři opravy: uzavřený cyklus
  se konečně hlásí jako uzavřený, graf řekne, když se nepodařilo ho nakreslit, a engine už do
  záznamu nezapíše okamžik, který teprve přijde. Rozhodnutí ani účinky enginu se nemění. Všechno je
  simulace."
- Answer: "Sloučit (Recommended)"
- What the option said: "Až bude celé CI zelené a web poslouží a ověří #123. Místně prošlo všech
  1909 testů v prohlížeči. Cena: změní se otisk záznamu jednoho uloženého scénáře (no-agreement) a
  čeká nás jedno další nasazení."
- Question: "Smím po nasazení #128 jednou znovu zveřejnit wiki Grand Finale na GitHubu? Čtyři
  odkazy na stránce Derivation Map dnes otevírají syrový text místo stránky. Oprava je v #128, na
  veřejnou wiki se ale dostane až novým zveřejněním."
- Answer: "Ano, po #128 (Recommended)"
- What the option said: "Zveřejním ji jednou z hlavní větve, až bude #128 na produkci ověřený.
  Nejdřív zkontroluji, že nikdo wiki ručně neupravil a že v ní není nic soukromého. Cena: veřejná
  změna více stránek najednou."
- Consequence: #128 lands once its checks are green and production serves and has verified #123.
  The session that asked merges it. The wiki is then published once from main; the answer covers
  that one publication.

## The long texts: pull request #127 and the branch after it

Asked through the question dialog in session 7e027337-ddf9-4ee4-950f-b0d29373962b on 2026-12-18
at about 18:56Z, in Czech; quoted as asked.

- Question: "Souhlasíš se sloučením a nasazením dlouhých textů na web, jakmile projdou všechny
  testy? Jde o dvě části: #127 (15 stránek „Pro koho“ a fotka v náhledu při sdílení) a potom druhou
  větev (scénáře, 60 konektorů, glosář). Session, která slučuje, na to chce tvůj výslovný souhlas."
- Answer: "Obě části (Recommended)"
- What the option said: "Každá se sloučí a nasadí, jakmile jí projdou všechny testy v CI. Výsledek
  ti pak otevřu na živém webu. Cena: texty uvidíš až po nasazení, případné úpravy půjdou další
  změnou."
- Consequence: #127 (I0219) and then feature/page-family-articles (I0220) land, each with all its
  checks green. The owner reads the texts on the live site; changes they ask for are a new change.

## The small repairs: pull request #129

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18
between 20:35Z and 20:45Z, in Czech; quoted as asked.

- Question: "Smím sloučit PR #129 v Grand Finale do main a tím ho nasadit na veřejný web? Jsou v něm
  malé opravy: odkazy v odpovědích na stránce otázek byly v tmavém režimu skoro nečitelné, stahování
  nástrojů v CI teď přežije krátký výpadek sítě (kvůli němu dnes večer spadlo jedno nasazení) a
  grafické knihovny hlídá test velikosti. Dál zapisuje 14 hotových úkolů a tvoje dnešní odpovědi.
  Engine, plány ani scénáře nemění. Druhá relace opravu čitelnosti přečetla bez námitek."
- Answer: "Sloučit (Recommended)"
- What the option said: "Až bude na main #128, celé CI zelené a web poslouží a ověří #128. Po nasazení
  zkontroluji produkci a pustím audit celého webu. Cena: jedno další nasazení, zhruba hodina čekání."
- Consequence: #129 lands after #128, and after #127, whose checks were green first. The site audit
  then runs on production for I0027.

## The graph by keyboard and its look: pull request #131

Asked through the question dialog in session 7e68c684-e863-4068-a7fb-c1a3f632390c on 2026-12-18
between 21:31Z and 21:49Z, in Czech; quoted as asked.

- Question: "Smím sloučit PR #131 v Grand Finale do main a tím ho nasadit na veřejný web? Graf půjde
  ovládat jen z klávesnice: N a P vybírají kroky, Enter otevře popis. Lépe uvidíš tři slabá místa
  kresby: čárkovanou cestu k bezpečnému zastavení, popisky toho, co v simulaci nenastalo, a rámeček,
  který říká, že účinek je jen simulovaný. Přidává testy vzhledu grafu a toho, že kresba k plánu nic
  nepřidá, a zapisuje 8 hotových úkolů. Engine, plány ani scénáře nemění. Druhá relace ovládání
  z klávesnice prověřila ve dvou kolech a její nálezy jsou opravené. Vzhled kresby ještě nečetla a
  testy v Rustu zatím nikde neproběhly, rozhodne o nich CI."
- Answer: "Sloučit (Recommended)"
- What the option said: "Až bude celé CI zelené, druhá relace přečte i vzhled kresby bez otevřených
  námitek a web poslouží a ověří #129. Po nasazení zkontroluji produkci a ukážu ti ji živě. Cena:
  jedno další nasazení, zhruba hodina čekání."
- Consequence: #131 lands after #129 under those three conditions. After the answer the reviewer found
  two more weak spots of the same kind, repaired in #131, and three of the eight records were taken
  out, because a peer showed that their criteria do not hold yet. The repair of the import of an
  unreadable file (I0211) was not in the question, so it goes into a pull request of its own.

## The engine repair and the words of a plan's state: pull requests #133 and #135

Asked through the question dialog in session f88c6c5f-aeaa-4d03-8ed4-1bcee673c691 on 2026-12-18 at
about 23:17Z, in Czech; quoted as asked.

- Question: "Smím sloučit PR #133, opravu rozhodovacího jádra? Když výpadek všech kanálů přišel
  přesně v sekundu, kdy plán poslal výzvu, jádro už vydanou výzvu zpětně smazalo ze stopy. Nově
  vydaná výzva zůstává. Všechny kontroly jsou zelené (1976 testů webu, testy v Rustu, formální
  model) a otisky sdílených příkladů se nemění."
- Answer: "Sloučit (Recommended)"
- What the option said: "Sloučení hned nasadí veřejný web, pak změnu ověřím na produkci. Cena: PR
  #134 (podvržené odvolání) pak musí znovu vygenerovat 12 stránek pravidel a projít CI, asi 30 minut
  navíc."
- Question: "Smím sloučit i PR #135, jakmile jeho CI skončí zeleně? Editor po simulaci říká stav
  plánu česky místo anglické věty „awaiting next cycle 1 opens“, přidává tři chybějící testy a
  uzavírá záznamy čtyř hotových úkolů. Rozhodovací jádro ani otisky nemění. Předchozí verze prošla
  celá, teď běží CI po sloučení s novou hlavní větví."
- Answer: "Ano, až bude zelené (Recommended)"
- What the option said: "Sloučím ho sám bez dalšího dotazu, jen když projdou všechny kontroly, a
  ověřím ho na produkci. Cena: další nasazení veřejného webu, asi 40 minut i s kontrolou."
- Consequence: #133 (I0213) landed as ee0a62a2 at 23:18Z. #135 (I0226) lands when every check of its
  head is green. Neither answer covers #134, which the session that wrote it asks about itself.

## An unreadable plan, an early answer and another version: pull requests #138, #141 and #140

Asked through the question dialog in session f88c6c5f-aeaa-4d03-8ed4-1bcee673c691 on 2026-12-19 at
about 00:10Z, in Czech; quoted as asked.

- Question: "PR #138: když editor dostane soubor, který není platný plán, řekne přesně, která část je
  špatně (třeba krok 3 nebo kanály). Rozhodování jádra nemění. Všechny kontroly jsou zelené, 379 testů
  Rustu prošlo. Mám ho sloučit hned po #134, který jsi už schválil?"
- Answer: "Sloučit po #134 (Recommended)"
- What the option said: "Sloučím ho bez dalšího dotazu a ověřím na produkci. Cena: jedno další
  nasazení, asi 50 minut."
- Question: "PR #141 mění jádro: když odpověď dorazí dřív, než se její cyklus otevře, a pak znovu včas,
  dnes se ta včasná zahodí jako duplikát a člověk se počítá jako zticha. Je to vzácné (hostitel s
  opožděnými hodinami). 71 testů jádra prošlo a otisky všech 22 příkladů zůstaly stejné, celé CI
  teprve běží. Mám ho sloučit?"
- Answer: "Ano, po kontrole (Recommended)"
- What the option said: "Sloučím ho, až bude celé CI zelené a změnu jádra zkontroluje jiná relace bez
  otevřených námitek. Cena: o něco později."
- Question: "PR #140 dopisuje pravidlo, co se stane s plánem v jiné verzi formátu (chyba na něj dosud
  odkazovala, ale neexistovalo), a přidává test, že neplatný plán nic nenaplánuje ani při přímém
  volání jádra. Chování nemění, jen text jedné chyby. CI běží. Mám ho sloučit, až bude zelené?"
- Answer: "Ano, až bude zelené (Recommended)"
- What the option said: "Sloučím ho bez dalšího dotazu po #138, jen když projdou všechny kontroly, a
  ověřím ho na produkci."
- Consequence: #138 (I0229) lands right after #134, #140 (I0231) after it when its checks are green,
  #141 (I0221) when its checks are green and another session has reviewed eval.rs without an open
  objection. #134 was approved in the dialog of the session that wrote it.

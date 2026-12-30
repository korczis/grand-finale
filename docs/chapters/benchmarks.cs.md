# Měření výkonu: jak dlouho jádru co trvá

Editor se jádra ptá na verdikt při každé úpravě a formulář konektoru posuzuje každý stisk klávesy, takže pomalý kód by byl hned znát. Tady se dočteš, jak se čas měří, na čem, jaký má která část rozpočet a jak měření zopakovat. Čísla níže jsou diagnostika jednoho stroje v jeden den. Neříkají, že je jádro rychlé.

## Co tvrdíme {#what-is-claimed}

Tvrdíme jedinou věc: verze, jejíž medián překročí rozpočet, neprojde kontrolami. Hlídají to dvě měření a tabulka se čte z {{repo:crates/gf-bench/src/lib.rs|kódu, který měří}}.

{{table:benches}}

Rozpočty vycházejí z obrazovky. Při 60 snímcích za sekundu trvá snímek asi 16 ms a co běží při každé úpravě, se do něj musí s rezervou vejít. Měří se nativní kód, kdežto v prohlížeči běží pomalejší WebAssembly, a rozpočet proto nechává na ten rozdíl místo. Běh scénáře odpovídá na jedno kliknutí a smí trvat déle.

## Postup {#method}

Čas jednoho vstupu je medián mnoha vzorků a za měření mluví jeho nejpomalejší vstup.

1. Vstup se jednou spustí bez měření, aby se nepočítalo první volání.
2. Pak se tentýž vstup změří tolikrát, kolik říká tabulka, vzorek po vzorku v jednom procesu.
3. Vzorky se seřadí. Do zprávy jde nejrychlejší z nich, dolní kvartil, medián, horní kvartil a nejpomalejší.
4. Operaci zastupuje vstup s nejpomalejším mediánem a právě ten se porovná s rozpočtem.

Medián používáme proto, že sdílený stroj program občas z vlastních důvodů pozastaví a jedno takové zdržení nesmí rozhodnout. Kvartily a krajní hodnoty stojí vedle něj, protože samotný medián by zakryl, jak moc se vzorky liší.

## Co se měří {#what-is-measured}

Obě měření si berou vstupy z ukázkových dat v repozitáři a žádný z nich nejmenují.

- **Operace jádra.** Každá operace, kterou jádro nabízí prohlížeči, na všech datech, pro která má smysl: {{repo:fixtures/plans|plány}}, {{repo:fixtures/scenarios|scénáře}}, {{repo:fixtures/safety|bezpečnostní relace}} a {{repo:fixtures/bindings|nastavení konektorů}}. Operace, pro kterou nikdo nenapsal vstup, měření shodí ({{repo:crates/gf-wasm/benches/operations.rs|zdroj}}).
- **Pravidla konektorů.** Posouzení nastavení u každého hotového konektoru a každého případu, který uvádí jeho vlastní `config.toml` ({{repo:crates/gf-connect/benches/rules.rs|zdroj}}).

Operace `evaluate` je ta funkce, která rozhoduje cyklus; co dělá, popisuje {{chapter:cycle-evaluation|kapitola o vyhodnocení cyklu}}.

## Naměřené hodnoty {#figures}

Hodnoty pocházejí přesně z toho commitu, ze kterého je sestavený tento web. Zpráva z jiného commitu, ze změněných souborů nebo starší než {{n:bench_max_age_hours}} h se odmítne: její čísla tu nebudou a stránka napíše proč. Napíše i to, že zpráva chybí. Zbytek webu vyjde v obou případech.

<!-- results -->

## Jak měření zopakovat {#repeating-the-run}

Stačí repozitář a verze Rustu, kterou si sám určuje.

```sh
{{commands:benches}}
```

Pokud chceš i zprávu, dej před příkaz složku, kam se má zapsat: `GF_BENCH_REPORT=target/bench`. S `GF_BENCH_NO_TIME=1` nemá měření povolený žádný čas a musí selhat; kontroly tím dokazují, že rozpočet jde překročit.

## Meze {#limits}

Čísla říkají méně, než se zdá, a to z pěti důvodů.

- **Stroj je sdílený.** Web se sestavuje na stroji GitHubu, který zároveň slouží jiným, a příště může dostat jiný procesor. Dvě sestavení se podle těchto čísel porovnávat nedají.
- **Je to jeden běh.** Rozptyl popisuje vzorky v jednom procesu. Neříká, jak moc se liší celé běhy. Tvrzení o rychlosti by potřebovalo stroj pod kontrolou a opakované běhy a žádné takové měření neproběhlo.
- **Je to nativní Rust, ne prohlížeč.** Tentýž kód přeložený do WebAssembly je pomalejší a o kolik, záleží na prohlížeči a zařízení čtenáře. Tady to neměří nic.
- **Ukázková data jsou malá.** Jsou to plány a záznamy z repozitáře. Cena operace `evaluate` roste s délkou záznamu a žádný dlouhý záznam se neměří.
- **Rozpočet je strop, ne trend.** Operace může být několikrát pomalejší než dřív a pořád projde.

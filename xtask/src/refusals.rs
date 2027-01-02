//! Tests only: every check of the registry refuses the flaw it is there for. Each case puts one
//! flaw into the real registry and names what must be said about it; the sound registry says
//! nothing (`cargo xtask gen` would refuse it). Flaws of one group are put in together, because
//! the checks report every problem at once.

use super::*;

pub(super) type Flaw = (&'static str, fn(&mut Registry));

fn repository() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// Puts the flaws into the registry and looks for what each must be told.
pub(super) fn refused(flaws: &[Flaw]) {
    let mut reg = Registry::load(repository()).unwrap();
    for (_, put) in flaws {
        put(&mut reg);
    }
    let said = match assemble(repository(), &reg) {
        Ok((ctx, _)) => ctx.problems.join("\n"),
        Err(e) => e,
    };
    for (told, _) in flaws {
        assert!(said.contains(told), "'{told}' is not among:\n{said}");
    }
}

fn none() -> Vec<String> {
    vec!["nothing".into()]
}

#[test]
fn a_flaw_of_an_id_a_slug_or_a_lesson_is_refused() {
    refused(&[
        ("duplicate lesson id '", |r| {
            r.academy.lesson[1].id = r.academy.lesson[0].id.clone()
        }),
        ("duplicate feature slug '", |r| {
            r.features[1].slug_en = r.features[0].slug_en.clone()
        }),
        ("slug 'Not A Slug' is not lowercase ASCII", |r| {
            r.features[2].slug_cs = "Not A Slug".into()
        }),
        ("academy: unsupported schema 'v9'", |r| {
            r.academy.schema = "v9".into()
        }),
        ("positive duration and a practice scenario required", |r| {
            r.academy.lesson[2].minutes = 0
        }),
        ("unknown connector 'nothing'", |r| {
            r.academy.lesson[2].connectors = none()
        }),
        (": unknown use_case 'nothing' in proof", |r| {
            r.academy.lesson[3].proof.use_case = "nothing".into()
        }),
        ("(en): incomplete translation", |r| {
            r.academy.lesson[2].en.body = " ".into()
        }),
    ]);
    refused(&[("academy: at least one lesson is required", |r| {
        r.academy.lesson.clear()
    })]);
}

#[test]
fn a_flaw_of_a_question_an_audience_or_a_situation_is_refused() {
    refused(&[
        ("the rules index links the question 'operator'", |r| {
            let q = r.site.faq.iter_mut().find(|q| q.id == "operator");
            q.unwrap().id = "another".into()
        }),
        (
            "cites no rule or feature, so its answer leads nowhere",
            |r| {
                r.site.faq[0].rules.clear();
                r.site.faq[0].features.clear();
            },
        ),
        ("': unknown rule 'nothing'", |r| {
            r.site.faq[1].rules = none()
        }),
        ("': unknown feature 'nothing'", |r| {
            r.site.faq[1].features = none()
        }),
        ("' is used twice", |r| {
            r.site.faq[2].cs.q = r.site.faq[1].cs.q.clone()
        }),
        ("shares no use case, rule or feature with any other", |r| {
            let a = &mut r.audiences[0];
            a.use_case = "alone".into();
            a.also.clear();
            a.rules = vec!["alone".into()];
            a.features = vec!["alone".into()];
        }),
        ("wants at least 2 rules and 1 feature", |_| ()),
        ("': unknown use case 'alone'", |_| ()),
        ("': unknown rule 'alone'", |_| ()),
        ("': unknown feature 'alone'", |_| ()),
        ("(cs): 1 steps, want 3 to 4", |r| {
            r.audiences[1].cs.steps.truncate(1)
        }),
        ("stories, not one", |r| {
            r.stories[0].use_case = "untold".into()
        }),
        ("registry/stories.toml: no use case 'untold'", |_| ()),
        ("no fixture scenario 'unplayed'", |r| {
            r.use_cases[1].scenario = "unplayed".into()
        }),
        ("' is not one of [\"proposed\"", |r| {
            r.features[0].status = "finished".into()
        }),
        ("is not translated into both languages", |r| {
            r.site.ui.cs.insert("only_czech".into(), "x".into());
        }),
        ("use case '", |r| {
            r.use_cases[2].rules = none();
            r.use_cases[2].features = none();
        }),
        ("feature '", |r| r.features[3].rules = none()),
    ]);
}

#[test]
fn a_flaw_of_a_rule_or_an_architecture_page_is_refused() {
    refused(&[
        ("nowhere/source.rs does not exist", |r| {
            r.rules[0].source = "nowhere/source.rs".into()
        }),
        ("': no .ai/repo/adrs/9999-*.md", |r| {
            r.rules[1].adr = "9999".into()
        }),
        ("appears in no fixture trace and no engine source", |r| {
            r.rules[1].engine_rules = none()
        }),
    ]);
    refused(&[
        ("needs at least 3 nodes and 2 edges", |r| {
            r.arch[0].node.truncate(2);
            r.arch[0].edge.truncate(1);
        }),
        ("': duplicate node id", |r| {
            r.arch[1].node[1].id = r.arch[1].node[0].id.clone()
        }),
        ("registry/site.toml has no archkind_nothing", |r| {
            r.arch[1].node[2].kind = "nothing".into()
        }),
        ("status 'finished' is not one of", |r| {
            r.arch[1].node[2].status = "finished".into()
        }),
        ("but names no source", |r| {
            r.arch[1].node[2].source = String::new()
        }),
        (": nowhere.rs does not exist", |r| {
            r.arch[2].node[0].source = "nowhere.rs".into()
        }),
        ("names unknown node 'nothing'", |r| {
            r.arch[2].edge[0].to = "nothing".into()
        }),
        ("' has no edge", |r| r.arch[3].edge.truncate(2)),
        ("each page draws its own", |r| {
            r.arch[4].node = r.arch[5].node.clone()
        }),
        ("': gone.md does not exist", |r| {
            r.arch[4].sources = vec!["gone.md".into()]
        }),
        ("': no .ai/repo/adrs/9999-*.md", |r| {
            r.arch[4].adr = "9999".into()
        }),
    ]);
}

#[test]
fn a_product_decision_explains_no_rule_and_no_mechanism() {
    // ADR 0013 decides what the product is, not how its engine works.
    refused(&[
        ("rule '", |r| r.rules[0].adr = "0013".into()),
        ("': ADR 0013 is not an engine decision", |_| ()),
        ("architecture '", |r| r.arch[0].adr = "0013".into()),
    ]);
}

#[test]
fn a_flaw_of_what_a_page_shows_is_refused() {
    refused(&[
        ("no such exception in use_cases.toml", |r| {
            r.exceptions[0].row = "gone".into()
        }),
        ("no page uses the term", |r| {
            r.terms[0].en.forms = vec!["zyzzyva".into()]
        }),
        ("the languages list different exceptions", |r| {
            r.use_cases[0].cs.exceptions.swap(0, 1)
        }),
        ("Grand Finale is no will", |r| {
            r.features[0].en.body.push_str(" Grand Finale is a will.")
        }),
    ]);
}

#[test]
fn a_feature_no_run_shows_is_refused() {
    refused(&[("': no situation shows it", |r| r.features[6].rules.clear())]);
}

/// An engine rule nobody named yet: the page would show its code instead of words.
#[test]
fn a_recorded_rule_without_words_is_refused() {
    let mut reg = Registry::load(repository()).unwrap();
    let sim = simulate(repository(), "silent-release").unwrap();
    reg.labels.retain(|l| l.id != "schedule.due");
    let mut ctx = Ctx {
        reg: &reg,
        root: repository(),
        sims: BTreeMap::from([("silent-release".into(), sim)]),
        problems: vec![],
        paths: BTreeMap::new(),
    };
    let shown = steps(&mut ctx, "silent-release", "en");
    assert_eq!(shown[0]["label"], "schedule.due");
    let said = ctx.problems.join("\n");
    assert!(
        said.contains("no label for rule 'schedule.due' (silent-release)"),
        "{said}"
    );
}

/// A page is judged beside the others: its route, its counterpart, its words and its links.
#[test]
fn a_flaw_of_a_generated_page_is_refused() {
    let reg = Registry::load(repository()).unwrap();
    let (mut ctx, mut pages) = assemble(repository(), &reg).unwrap();
    let before = ctx.problems.len();
    pages.truncate(12);
    pages[1].path = pages[0].path.clone();
    pages[2].alt = "nowhere/".into();
    pages[3].description = "short".into();
    pages[4].title = "x".repeat(TITLE_MAX + 1);
    pages[5].title = pages[6].title.clone();
    pages[5].description = pages[6].description.clone();
    let text = "path = \"gone/\"\ntitle = \"[[missing ui.word]]\"".to_string();
    check_pages(&mut ctx, &pages, &BTreeMap::from([("x.md".into(), text)]));
    let said = ctx.problems[before..].join("\n");
    for told in [
        "two pages share a route",
        "language counterpart nowhere/ is not generated",
        "description is 5 characters",
        "title is 66 characters",
        ": the same title '",
        ": the same description",
        "x.md: link to 'gone/' resolves to no generated page",
        "x.md: missing translation keys [\"ui.word\"]",
    ] {
        assert!(said.contains(told), "'{told}' is not among:\n{said}");
    }
}

/// An author's check names the texts asked for and keeps silent about the others.
#[test]
fn the_articles_named_are_judged_alone() {
    assert_eq!(articles(repository(), &[]), Ok(()));
    assert_eq!(articles(repository(), &["features".into()]), Ok(()));
}

/// The API is written for the address it will be served from.
#[test]
fn the_api_is_written_for_its_address() {
    fn names(dir: &Path, address: &str) -> bool {
        std::fs::read_dir(dir).unwrap().flatten().any(|e| {
            let p = e.path();
            let text = || std::fs::read_to_string(&p).unwrap();
            if p.is_dir() {
                names(&p, address)
            } else {
                text().contains(address)
            }
        })
    }
    let dir = std::env::temp_dir().join(format!("gf-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let address = "https://example.org/preview";
    // Written twice: the second run replaces what the first one left.
    let n = api_into(repository(), Some(address), &dir).unwrap();
    assert_eq!(api_into(repository(), Some(address), &dir), Ok(n));
    assert!(names(&dir, address));
    assert!(!names(&dir, "https://ifever.dev/"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A page that names no card of its own shows the home page's, and a page of neither a connector
/// nor a list is its own overview.
#[test]
fn a_page_without_its_own_card_shows_the_home_card() {
    let reg = Registry::load(repository()).unwrap();
    let (_, mut pages) = assemble(repository(), &reg).unwrap();
    let page = &mut pages[0];
    page.social = None;
    let text = page.front_matter(&reg).unwrap();
    assert!(text.contains(&format!("social/{}/page-home.png", page.lang)));
    assert_eq!(page.kind_overview(), page.kind);
}

/// Every check that speaks for a table of its own is heard by the generator.
#[test]
fn a_flaw_of_a_template_a_session_or_an_example_is_refused() {
    refused(&[
        ("': unknown audience 'nobody'", |r| {
            r.templates[0].audience = "nobody".into()
        }),
        ("' has two sessions", |r| {
            r.sessions.extend(sessions::load(repository()).unwrap())
        }),
        ("words.cs.only has no words.en.only", |r| {
            r.rule_words.cs.insert("only".into(), "x".into());
        }),
        ("registry/navigation.toml: ", |r| {
            r.features[0].id = "renamed".into()
        }),
        ("registry/rules.toml: rule '", |r| {
            r.rules[0].function = Some("no_such_function".into())
        }),
    ]);
}

#[test]
fn a_topic_no_run_shows_and_a_page_of_no_topic_are_refused() {
    let mut reg = Registry::load(repository()).unwrap();
    reg.topics[0].rules.clear();
    reg.topics[0].features.clear();
    let sound = Registry::load(repository()).unwrap();
    let (built, mut pages) = assemble(repository(), &sound).unwrap();
    let mut ctx = Ctx {
        reg: &reg,
        root: repository(),
        sims: built.sims,
        problems: vec![],
        paths: BTreeMap::new(),
    };
    pages.retain(|p| p.kind == Kind::Home);
    pages.iter_mut().for_each(|p| p.extra.clear());
    topics::pages(&mut ctx, &mut pages);
    let said = ctx.problems.join("\n");
    assert!(said.contains(": no topic; link the page"), "{said}");
    assert!(said.contains("': no situation shows it"), "{said}");
}

/// A word the interface lacks is named with the page that would have shown the gap.
#[test]
fn a_missing_word_is_refused_where_it_would_show() {
    refused(&[
        ("' (cs): a box", |r| {
            r.site.ui.cs.remove("detail_absent");
            r.site.ui.en.remove("detail_absent");
        }),
        (" card (cs): ", |r| {
            r.site.ui.cs.remove("detail_invariants");
            r.site.ui.en.remove("detail_invariants");
        }),
        ("a case string is missing", |r| {
            r.site.ui.cs.remove("gate_shut");
            r.site.ui.en.remove("gate_shut");
        }),
    ]);
}

/// A story that ends in no way the page knows would vanish from it, so it is named.
#[test]
fn a_run_that_ends_in_an_unknown_way_is_named() {
    let reg = Registry::load(repository()).unwrap();
    let mut sim = simulate(repository(), "silent-release").unwrap();
    let mut placeless = sim.trace.events[0].clone();
    for cycle in [None, Some(999)] {
        placeless.cycle = cycle;
        assert_eq!(cases::entered_by(&sim.trace, &placeless), "");
    }
    sim.trace.cycles.clear();
    let mut ctx = Ctx {
        reg: &reg,
        root: repository(),
        sims: BTreeMap::from([("silent-release".into(), sim)]),
        problems: vec![],
        paths: BTreeMap::new(),
    };
    assert!(cases::on_plan_of(&mut ctx, "silent-release").is_empty());
    assert_eq!(
        ctx.problems,
        ["silent-release: no group for a cycle that ends ''"]
    );
}

/// A page that is not there gets no link back.
#[test]
fn a_cited_page_that_is_gone_is_passed_over() {
    let reg = Registry::load(repository()).unwrap();
    let (_, mut pages) = assemble(repository(), &reg).unwrap();
    pages.retain(|p| p.kind == Kind::Audience);
    let n = pages.len();
    articles::backlinks(&mut pages);
    assert_eq!(pages.len(), n);
}

/// The texts of a defensive use case without the block they belong to are refused.
#[test]
fn defense_texts_without_their_block_are_refused() {
    refused(&[("defense text without a defense block", |r| {
        let mut family = r.use_cases.iter_mut().filter(|u| u.defense.is_some());
        family.next().unwrap().defense = None
    })]);
}

/// A promise in a connector's own words is refused there, as it is anywhere else.
#[test]
fn a_connector_that_promises_is_refused() {
    refused(&[("(en): ", |r| {
        r.connectors[0]
            .en
            .what
            .push_str(" A lost message is retried.")
    })]);
}

/// The generator over a root whose files are flawed: it names what is wrong and writes nothing.
#[test]
fn a_flawed_file_stops_the_generator_by_name() {
    let root = crate::util::broken("registry", "registry");
    let flawed = |rel: &str, change: &dyn Fn(&str) -> String| {
        let file = root.join("registry").join(rel);
        let text = std::fs::read_to_string(&file).unwrap();
        let new = change(&text);
        assert_ne!(new, text, "{rel}");
        std::fs::write(&file, new).unwrap();
        text
    };
    let restore = |rel: &str, text: String| std::fs::write(root.join("registry").join(rel), text);
    let article = "articles/audience/journalists.toml";
    let was = flawed(article, &|t| {
        t.replacen("body = \"\"\"\n", "body = \"\"\"\n[gone](nowhere:x) ", 1)
    });
    let e = articles(&root, &["audience/journalists".into()]).unwrap_err();
    assert!(
        e.starts_with("articles:\n  ") && e.contains("journalists"),
        "{e}"
    );
    let e = run(&root, &mut Out::new(true)).unwrap_err();
    assert!(e.starts_with("site pages:\n  "), "{e}");
    restore(article, was).unwrap();
    let was = flawed("academy.toml", &|t| {
        t.replacen("audiences = [\"", "audiences = [\"nobody-", 1)
    });
    let cards = root.join("cards");
    let e = cards_into(&root, &cards).unwrap_err();
    assert!(e.contains(": unknown person 'nobody-"), "{e}");
    restore("academy.toml", was).unwrap();
    flawed("audiences.toml", &|_| "audience = []\n".into());
    assert!(cards_into(&root, &cards)
        .unwrap_err()
        .contains("no audience"));
    std::fs::remove_dir_all(&root).unwrap();
}

/// A generated page whose entry is gone is found, and an audience without a photograph is drawn.
#[test]
fn a_leftover_page_and_a_missing_portrait_are_stale() {
    let root = crate::util::broken("leftover", "site");
    let reg = Registry::load(&root).unwrap();
    std::fs::write(root.join("site/content/leftover.md"), "").unwrap();
    std::fs::create_dir_all(root.join("site/content/docs")).unwrap();
    let mut out = Out::new(true);
    run(&root, &mut out).unwrap();
    assert_eq!(
        out.stale,
        ["site/content/leftover.md (no longer generated)"]
    );
    let a = &reg.audiences[0];
    std::fs::remove_file(root.join("site/static").join(photograph(&a.id))).unwrap();
    let e = run(&root, &mut Out::new(true)).unwrap_err();
    assert!(e.contains("is not under site/static"), "{e}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_scenario_that_misses_its_expectation_is_refused() {
    let root = crate::util::broken("expectation", "fixtures");
    let file = root.join("fixtures/scenarios/silent-release.scenario.json");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replace("\"state\": \"effected\"", "\"state\": \"idle\""),
    )
    .unwrap();
    let e = simulate(&root, "silent-release").map(|_| ()).unwrap_err();
    assert!(e.contains("expectation failed"), "{e}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// A rule of the catalogue that no run records leaves its entry without a situation.
#[test]
fn a_place_without_a_script_and_a_name_twice_are_told() {
    assert_eq!(section_path(Kind::Catalog, "cs"), "");
    let mut paths = BTreeMap::new();
    assert_eq!(written_twice(&mut paths, "a.md", "a/"), None);
    let e = written_twice(&mut paths, "a.md", "b/").unwrap();
    assert_eq!(e, "a.md: written by a/ and b/");
    let reg = Registry::load(repository()).unwrap();
    let (mut ctx, mut pages) = assemble(repository(), &reg).unwrap();
    pages.iter_mut().for_each(|p| p.title.clear());
    let e = nav::write(&mut ctx, repository(), &pages, &mut Out::new(true)).unwrap_err();
    assert!(e.contains("has no name"), "{e}");
}

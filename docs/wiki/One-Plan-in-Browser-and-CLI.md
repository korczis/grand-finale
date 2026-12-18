# One Plan in the Browser and on the Command Line: change it, simulate it, export it, replay it

One plan, followed from a story on the site to the same decision on your own machine. It takes the
first person of the site: Klára, a made-up character, will be out of contact for a month and wants
someone she trusts to get in touch if she misses a check-in. Everything is a simulation with
synthetic data; nothing is sent.

## In the browser

1. Open [her story](https://korczis.github.io/grand-finale/en/for/away-for-a-while/)
   ([Czech](https://korczis.github.io/grand-finale/pro-koho/na-cas-mimo-kontakt/)) and choose the
   button that opens her plan in the editor.
2. Find the step *friends* and change the time they have from `3d` to `5d`.
3. Read **What your plan will do**. The sentence about her people now says they have 5 days, and
   the plan is no longer validly signed.
4. Choose **Sign with the test key**, then **Run in the browser**. The editor says **Closed**: Lenka
   reached her and the first cycle closed. The state of the plan is `awaiting`, because the next
   cycle opens on 2027-06-21.
5. Choose **Export JSON**. The file is `away-for-a-while.plan.json`. **Import JSON** reads it back, also in
   another browser.

## On the command line

You need Git and Rust; `rustup` reads the version from `rust-toolchain.toml`.

```sh
git clone https://github.com/korczis/grand-finale.git
cd grand-finale
cargo build --locked -p gf-cli
PLAN=~/Downloads/away-for-a-while.plan.json
target/debug/grand-finale validate "$PLAN"
target/debug/grand-finale describe "$PLAN" --lang en
target/debug/grand-finale simulate fixtures/scenarios/trusted-person-reaches.scenario.json --plan "$PLAN"
```

`validate` ends with exit code 0, `describe` prints the sentences you read in the editor, and
`simulate` prints the decisions one by one.

## What must be equal

| | With 5 days for her people |
|---|---|
| Plan digest | `sha256:b9368f3148e6518cc754a630af5e5a9c5a693b80cfe5e06c26f4cfa4e311dd5a` |
| Trace digest | `sha256:e221959239041d03e6f72f74e9bc2d56e41da7e208f591bf9b50d416352084c9` |
| State | `awaiting`, the next cycle opens |
| First cycle | `confirmed`, by `friend.lenka` |
| Planned effects | none; the plan only issues the challenge and asks her three people |

The editor shows the trace digest under the simulation and `simulate` prints it on its last line.
Equal trace digests mean the same decisions, state, planned effects and evidence. If you change
something else than the 5 days, both digests differ from this table and still equal each other.

## The second person: a motorcycle ride

[Jonas](https://korczis.github.io/grand-finale/en/for/motorcycle-riders/)
([Czech](https://korczis.github.io/grand-finale/pro-koho/motorkari/)), also a made-up character,
rides alone on Saturdays. The steps are the same; in step 2 find *window* and change the time he has
to answer from `3h` to `2h`. The sentence about the answer follows, and the file is
`motorcycle-ride.plan.json`.

```sh
PLAN=~/Downloads/motorcycle-ride.plan.json
target/debug/grand-finale simulate fixtures/scenarios/ride-without-a-return.scenario.json --plan "$PLAN"
```

| | With 2 hours to answer |
|---|---|
| Plan digest | `sha256:fd251b608d37e1baf7652e46fbc96d4bbb21587c39339b3e8cf5f4fea985443e` |
| Trace digest | `sha256:c47335f313b8a35574fd12167111a539491fd5681accf1c6741621b3b2c79b30` |
| State | `effected` |
| First cycle | `effected`: the window ended at 12:00 UTC and two of three nodes agreed by 12:12 |
| Planned effects | one simulated safety notice for his partner and a friend; it names no cause and is not sent |

## Make it fail

- Type `P8D` as a time. The editor names the step and the field, and **Run in the browser** stays off.
  `validate` on such a file ends with exit code 1.
- Change the plan and do not sign it. It is valid, and the simulation only pauses:
  the runtime runs nothing under a revision the principal did not sign.

`tests/e2e/first-person.spec.mjs` walks both plans in both languages and compares their digests with
the tables, so a change that would make the page wrong fails.

## Related

- [[WASM and Browser Editor]]: how the browser calls the engine
- [[Build and Verify]]: every command of `grand-finale`
- [[Testing and Reproduction]]: the fixture scenarios and the gates

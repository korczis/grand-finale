---
title: "Security policy"
description: "What a security report about Grand Finale covers while every effect is simulated, what counts as a vulnerability, how to report one privately and which versions are supported."
---

# Security policy

Grand Finale is designed to act for a person who can no longer act. A flaw in it can expose a
source, release a document too early or stop a plan from protecting the person who wrote it.
We take reports seriously even though no real effect is possible today.

## Scope: simulated only

This is a pre-release. Everything Grand Finale does is **simulated**:

- Every channel (e-mail, SMS, Git, social, chain, the plan's own page) is a simulated carrier fed by synthetic data.
- The only action sink writes simulated effects (a release, a notification, a publication or a safety
  notice) to a local outbox; nothing leaves the process.
- Every real adapter is registered as **inert**: it declares what it would need and refuses to
  be constructed.
- Fixtures and the simulator sign with **public test keys**, derived from a published seed on
  purpose. They are valid against no service; finding them is not a vulnerability.

The engine, the simulator, the command line, the WASM build and the site are all on `main`. Reports
against any of them are welcome.

Do not use Grand Finale to protect a real person, real evidence or real credentials. No
security audit has been carried out, and nothing here claims that the system cannot be bypassed,
compromised or coerced.

## What counts as a vulnerability

Examples of what we want to hear about:

- **A path to a real effect.** Anything that lets the engine, the CLI, the WASM build or an
  adapter send, publish, transfer or delete something outside the process, or construct an
  adapter registered as inert.
- **A bypass of the decision semantics.** A release, a notification or a publication reached
  without a `window` that ended `elapsed` and a `quorum` that was `met`, or through an `unknown` or
  `sos` outcome (invariants S1 and R1). A safety notice needs no quorum by design; one reached
  through `unknown`, or without the window outcome its reason names, is a bypass (S1a and R1a); a quorum met by fewer distinct friends or keys than the plan requires; coordinator
  acknowledgments that do not match the plan digest, cycle, action, round, evidence position
  and deadline; an effect that survives a signed stand-down received before its hold ends.
- **A bypass of authorization.** A plan revision that runs without a valid signature of the
  principal over its digest, or a change to a plan that leaves the signed digest unchanged.
- **Forged or replayed evidence that is accepted.** A statement accepted for another plan,
  cycle, purpose or challenge, a sender's claimed timestamp that places evidence in a window,
  or activity, a link fetch or malformed input counted as a confirmation.
- **Silence treated as proof.** Any path that turns a missed check-in, or silence on a channel
  whose health was not verified for the whole window, into anything but escalation or a pause.
- **An escape from the policy sandbox.** A Rhai policy that reaches a file system, network,
  shell, clock, randomness or host state, or exceeds its operation and size limits without the
  outcome becoming `unknown`.
- **A loss of determinism** that lets the same plan, log and instant give two different traces.
- **A privacy leak in a published surface.** A page of the site, the wiki, a README or a
  generated file that publishes a private name, address, host, key or any other data that should
  not be public, or a site script that sends a visitor's data to a third party.
  Every page carries a Content-Security-Policy that names no origin but the site's own
  (`scripts/csp.mjs`, rule `project.pages-refuse-injected-scripts`), so a page that runs a
  script or sends a request it did not ship, even one a proxy added, is in scope.
- **A supply-chain risk.** A dependency resolved from outside the public registries, or a
  workflow that could publish something other than what was built and tested.

Not in scope: the public test keys; denial of service against your own local build; findings
that need a modified engine; reports produced by automated scanners without a demonstrated
impact.

## How to report

Report privately through GitHub's private vulnerability reporting:
<https://github.com/korczis/grand-finale/security/advisories/new>.

If that form is not available to you, open a public
[issue](https://github.com/korczis/grand-finale/issues) that asks for a private channel and
contains **no detail** of the problem, so that a private way to continue can be arranged.

Please include what you found, the commit or branch you tested, the steps or scenario that
reproduce it, and what effect it would have if the adapters were real. If a scenario file
(`grand-finale.scenario/v1`) reproduces it, attach it.

There is no bug bounty and no committed response time. A report is acknowledged as soon as the
maintainer can, and the reporter is credited in the advisory unless they ask not to be named.

## Supported versions

| Version | Supported |
|---|---|
| `main` | yes, pre-release |
| any tag or release | none exists yet |

There are no releases. Fixes land on `main` only.

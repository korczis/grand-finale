---
id: project.pages-refuse-injected-scripts
version: 1
kind: rule
title: Every page refuses a script or a request it did not ship
description: Every built page carries a Content-Security-Policy, written by scripts/csp.mjs from the page's own inline scripts, that allows scripts, connections, images, fonts and workers from the site alone; a proxy, CDN or host that adds a script to the HTML cannot make a reader's browser run it or send anything to another origin.
statement: A page of the site ships a Content-Security-Policy as its first element after <meta charset> that names no origin other than the site's own ('self', data: and blob: only); its inline scripts are allowed by the sha256 of their exact text, derived from the built page and never typed; a change that adds an inline script, an external origin or an inline event handler is refused by the build until the policy holds again, and an external origin is added only by a recorded owner decision.
status: active
class: blocking
depends_on: [project.publication-safety@1]
tags: [privacy, site, security, doctrine]

x-majordomus:
  reviewed_because: scripts/csp.mjs --check refuses a built page whose policy is missing, late or stale in node scripts/site-build.mjs, before deploy; tests/e2e/csp.spec.mjs plants Cloudflare's beacon and an inline request in a page and refuses any request that leaves the site; the full end-to-end suite fails on any console error, so a policy that breaks a page is refused too; a reviewer judges whether a newly allowed source keeps the promise
---

# Rationale

The site promises that what a reader does in it stays in the browser: the simulation, the editor
and the keys all run locally. On 2026-12-19 the proxy in front of ifever.dev (Cloudflare, Web
Analytics with automatic setup) added its beacon to the pages it passed on, and the production
check of the trunk saw requests to static.cloudflareinsights.com in the golden path and the
own-keys run (pages run 50504318065). Nothing in the repository had changed; the host had.

GitHub Pages sets no response header for the site, so the policy travels inside each page as a
`<meta http-equiv="Content-Security-Policy">`. A meta policy governs only what comes after it,
so it stands right after `<meta charset>`, before every script.

# What it requires

- `default-src`, `script-src`, `connect-src`, `img-src`, `font-src` and `worker-src` name the
  site itself and nothing else (`data:` and `blob:` where a page draws or downloads locally).
- `script-src` adds `'unsafe-eval'` (Alpine's standard build evaluates its expressions) and
  `'wasm-unsafe-eval'` (the engine is WebAssembly); neither lets a script or a request reach
  another origin.
- Inline scripts are allowed one by one, by the sha256 of their exact text, computed from the
  built page. A hash is never typed into a template.
- The production check still fails when a proxy adds a script: the browser reports the refusal
  as a console error, and that is the signal that the host has changed what it serves.

- The production check opens three served pages in a browser before the suite and names a script
  from another origin at once (`scripts/served-scripts.mjs`). It runs where the hosted runners are,
  because a proxy may add the script for some countries only: from 2026-12-19 to at least
  2026-12-23 Cloudflare added its beacon for the runners and never for a reader in Czechia.

# The law, checked

`node scripts/csp.mjs site/public` writes the policy into every page, and
`node scripts/csp.mjs site/public --check` refuses a page without one, a script before it, or
hashes that no longer match the page; both run in `node scripts/site-build.mjs`, and
`scripts/csp.test.mjs` runs every line of the script. `tests/e2e/csp.spec.mjs` serves the landing,
the simulation editor and the English landing with Cloudflare's beacon and an inline `fetch` added,
from the build and, in the production check, from production, and refuses any request that leaves
the site; it also checks the policy of every page in the sitemap.

# Source

Owner answer of 2026-12-19, recorded in `.ai/repo/project/issues/I0495.yaml`: "Turn off + CSP
(Recommended)".

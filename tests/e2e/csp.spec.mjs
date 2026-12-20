// Every page carries its own Content-Security-Policy (I0495). On 2026-12-19 the proxy in front of
// ifever.dev added Cloudflare's Web Analytics beacon to the pages, and the production check saw
// requests to static.cloudflareinsights.com. Here each page is served with that beacon and an
// inline request added on the way, as a proxy would, from the build or (GF_LIVE=1) from
// production: the browser must send nothing to another origin, and the page must still work.
// The policy itself is derived and checked by scripts/csp.mjs; every served page must pass it.
import { problem } from '../../scripts/csp.mjs';
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const BEACON = 'https://static.cloudflareinsights.com/beacon.min.js/vcd15cbe7772f49c399c6a5babf22c1241717689176015';
const PLANTED = `<script defer src="${BEACON}" data-cf-beacon='{"token":"planted"}'></script>`
  + '<script>fetch("https://example.org/planted", { mode: "no-cors" });</script>';
const PAGES = [['the landing', ''], ['the simulation editor', 'simulace/#editor'], ['the English landing', 'en/']];

for (const [name, rel] of PAGES) {
  test(`${name}: a script a proxy adds is refused, and nothing leaves the site`, async ({ page }) => {
    const origin = new URL(BASE).origin;
    const foreign = [];
    page.on('request', (r) => { if (!/^(data|blob):/.test(r.url()) && new URL(r.url()).origin !== origin) foreign.push(r); });
    // Chrome reports a script the policy refused as a request that failed with 'csp': it never
    // left the browser. Any other foreign request did.
    const blocked = () => foreign.filter((r) => r.failure()?.errorText === 'csp').map((r) => r.url());
    const sent = () => foreign.filter((r) => r.failure()?.errorText !== 'csp').map((r) => r.url());
    let planted = false;
    const doc = rel.split('#')[0];
    // the page as the build (or, live, production) serves it, with the proxy's additions
    await page.route((u) => u.href.split('#')[0] === BASE + doc, async (route) => {
      const body = siteText(`${doc}index.html`).replace('</body>', `${PLANTED}</body>`);
      planted = body.includes(BEACON);
      await route.fulfill({ status: 200, contentType: 'text/html; charset=utf-8', body });
    });
    await page.goto(BASE + rel);
    await expect(page.locator('main h1').first()).toBeVisible();
    await page.waitForLoadState('networkidle');
    expect(planted, 'the beacon was added to the page').toBe(true);
    expect(sent(), 'nothing is sent to another origin').toEqual([]);
    expect(blocked(), 'the beacon is refused before it is fetched').toEqual([BEACON]);
    // The browser names what it refused; nothing else may fail on the page.
    const refused = page.consoleErrors.filter((e) => /Content Security Policy/.test(e));
    expect(refused.length, 'the browser reports the refusal').toBeGreaterThan(0);
    expect(page.consoleErrors.filter((e) => !refused.includes(e))).toEqual([]);
    page.consoleErrors.length = 0;
  });
}

test('every page of the sitemap holds a policy that matches its own inline scripts', async () => {
  const pages = sitemapUrls();
  expect(pages.length).toBeGreaterThan(10);
  const wrong = pages.map((u) => [u, problem(siteText(u.slice(BASE.length) + (u.endsWith('/') ? 'index.html' : '')))]).filter(([, why]) => why);
  expect(wrong).toEqual([]);
});

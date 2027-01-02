// The defensive family D01-D20 (ADR 0019, xtask/src/defense.rs, gf/parts/defense.html): every use
// case page that carries a defense block shows it at a phone, a tablet and two desktop widths, in
// light and dark: its code, its honest status (simulated, derived from the engine and the adapter
// registry), its editorial photograph loaded in the manifest's crop, a duress reply's sealed track
// with what the person's device shows beside where the track ends and the limit that the reply is
// not undetectable, the pinned runs, and no sideways scroll. The refused run's link opens that run
// in the plan editor, which replays it with the same engine. The pages are read from the build, so
// a new defensive use case is walked without a change here.
// @covers use_case
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const htmlOf = (url) => siteText(`${url.slice(BASE.length)}index.html`);
const pages = sitemapUrls().filter((url) => htmlOf(url).includes('data-defense-code'));
const WIDTHS = [320, 390, 768, 1440];
const SCHEMES = ['light', 'dark'];

test('the build has every defensive use case in each language but D18, which is not built (I0542)', () => {
  const codes = (lang) => pages
    .filter((u) => (lang === 'en') === u.startsWith(`${BASE}en/`))
    .map((u) => /data-defense="(D\d\d)"/.exec(htmlOf(u))[1])
    .sort();
  const want = Array.from({ length: 20 }, (_, i) => `D${String(i + 1).padStart(2, '0')}`).filter((c) => c !== 'D18');
  expect(codes('cs')).toEqual(want);
  expect(codes('en')).toEqual(want);
});

for (const url of pages) {
  const en = url.startsWith(`${BASE}en/`);
  const duress = htmlOf(url).includes('data-defense-track=');

  // One test a width, so that none comes near its time limit on a slow runner.
  for (const width of WIDTHS) {
    test(`defense ${url.slice(BASE.length)} at ${width} px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(url);
      const panel = page.locator('[data-defense]');
      for (const colorScheme of SCHEMES) {
        await page.emulateMedia({ colorScheme });
        const at = `${width}px ${colorScheme}`;
        await expect(panel, at).toBeVisible();
        const photo = page.locator('[data-defense-photo] img');
        await photo.scrollIntoViewIfNeeded();
        await expect.poll(() => photo.evaluate((i) => i.complete && i.naturalWidth > 0), { message: at }).toBe(true);
        expect(await photo.getAttribute('alt'), at).toBeTruthy();
        // The manifest's focal point, never the browser's default centre.
        expect(await photo.evaluate((i) => i.style.objectPosition), at).toMatch(/%/);
        if (duress) {
          const track = panel.locator('[data-defense-track]');
          await expect(track.locator('[data-defense-track-principal]'), at).toBeVisible();
          await expect(track.locator('[data-defense-track-end]'), at).toBeVisible();
          await expect(track.locator('[data-defense-track-limit]'), at).toContainText(en ? 'not undetectable' : 'není nezjistitelná');
        }
        // A run's name reads as a line of words, never a column of one word each.
        const narrow = await panel.locator('[data-defense-run-label]').evaluateAll((ls) => ls.map((l) => l.getBoundingClientRect().width).filter((w) => w < 150));
        expect(narrow, `${at}: a run's name is squeezed`).toEqual([]);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        expect(overflow, `${at}: the page scrolls sideways`).toBeLessThanOrEqual(0);
        const wide = await panel.evaluate((p) => [...p.querySelectorAll('*')].filter((e) => e.getBoundingClientRect().right > p.getBoundingClientRect().right + 1).map((e) => e.outerHTML.slice(0, 80)));
        expect(wide, `${at}: something runs past the defense panel`).toEqual([]);
      }
    });
  }

  test(`what ${url.slice(BASE.length)} states, and its refused run in the editor`, async ({ page }) => {
    await page.goto(url);
    const panel = page.locator('[data-defense]');
    await expect(panel).toHaveAttribute('data-defense-status', 'simulated');
    await expect(panel.locator('[data-defense-status-label]')).toContainText(en ? 'simulated' : 'simul');
    // No two blocks read alike: what two ways give alike is one block, and each block names the ways
    // that lead to it when the plan has more than one.
    const effects = await panel.locator('[data-defense-effect]').evaluateAll((all) => all.map((e) => ({ head: e.querySelector('dt').textContent, says: e.querySelector('dd').textContent, ways: e.dataset.defenseWays.split(' ') })));
    expect(effects.length).toBeGreaterThan(0);
    for (const part of ['head', 'says']) expect(new Set(effects.map((e) => e[part])).size, `${part}: ${JSON.stringify(effects)}`).toBe(effects.length);
    const named = en ? { elapsed: 'after verified silence', duress: 'after a reply under duress', sos: 'after a call for help' }
      : { elapsed: 'po ověřeném tichu', duress: 'po odpovědi pod nátlakem', sos: 'po žádosti o pomoc' };
    const many = effects.flatMap((e) => e.ways).length > 1;
    for (const e of effects) for (const [way, words] of Object.entries(named)) expect(e.head.includes(words), `${way}: ${e.head}`).toBe(many && e.ways.includes(way));
    const sim = JSON.parse(siteText(`sim/${await panel.locator('[data-defense-run]').first().getAttribute('data-defense-run')}.json`));
    // The page tells the cost of a plan that holds an effect back and can be stopped on one channel
    // alone (I0546), and no other plan's page does.
    const { nodes, edges, channels } = sim.plan;
    const signed = channels.filter((c) => c.proof === 'signature').length;
    const silence = new Set(edges.filter((e) => e.on === 'elapsed').map((e) => e.to));
    for (const id of silence) edges.filter((e) => e.from === id).forEach((e) => silence.add(e.to));
    const held = nodes.some((n) => silence.has(n.id) && n.spec.type === 'action' && n.spec.effect.type !== 'safety_notice');
    await expect(panel.locator('[data-defense-single-stop]')).toHaveCount(signed === 1 && held ? 1 : 0);
    // So it does with what a call for help and the friends asked after a duress reply cannot do.
    await expect(panel.locator('[data-defense-sos]')).toHaveCount(edges.some((e) => e.on === 'sos') ? 1 : 0);
    const asked = nodes.find((n) => n.spec.type === 'attestation' && edges.some((e) => e.on === 'duress' && e.to === n.id));
    const reach = panel.locator('[data-defense-reach]');
    await expect(reach).toHaveCount(asked ? 1 : 0);
    if (asked) await expect(reach).toHaveAttribute('data-defense-reach', `${asked.spec.contact_threshold}`);
    // A duress run's sealed track: the device shows what a confirmation shows, and the track ends
    // where the engine ended it.
    if (duress) {
      const track = panel.locator('[data-defense-track]');
      expect(await track.locator('[data-defense-track-principal]').getAttribute('data-defense-track-principal')).toBe('confirmed');
      expect(await track.getAttribute('data-defense-track')).toBe(await track.locator('[data-defense-track-end]').getAttribute('data-defense-track-end'));
    }
    // The refused run never ends in an effect, and its link opens it in the editor.
    const refused = panel.locator('[data-defense-refused-run]');
    await expect(refused).toHaveCount(1);
    expect(await refused.getAttribute('data-ended')).not.toBe('effected');
    const scenario = await refused.getAttribute('data-defense-run');
    const href = await refused.locator('[data-defense-run-open]').getAttribute('href');
    expect(href).toContain(`?template=${scenario}#editor`);
    await page.goto(new URL(href, url).href);
    const editor = page.locator('#editor');
    await editor.scrollIntoViewIfNeeded();
    await expect(editor.locator('[data-editor="template"]')).toBeVisible();
    await expect(editor.locator('select[data-editor="scenario"]')).toHaveValue(scenario, { timeout: 15000 });
  });
}

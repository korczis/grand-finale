// Every link, button and field that a page shows on a phone, when it opens and with its details
// unfolded, is at least 44 by 44 px (I0027). A link inside a sentence is exempt, as in WCAG 2.5.5,
// and a tick box counts with its label. What opens by a press (the editor, a drawer) is measured
// by the tests of those parts.
import { BASE, LIVE, expect, sitemapUrls, test } from './fixtures.mjs';

const LANES = 12;
// The build is walked whole; production, which serves the same build, by one page of each folder.
const folder = (url) => url.replace(BASE, '').replace(/[^/]+\/$/, '');
const all = sitemapUrls();
const urls = LIVE ? all.filter((u, i) => all.findIndex((v) => folder(v) === folder(u)) === i) : all;

/** The controls of the open page that are too small for a finger. */
const small = () => [...document.querySelectorAll('a[href], button, input, select, textarea, summary')]
  .filter((e) => e.checkVisibility({ visibilityProperty: true, opacityProperty: true }))
  .map((e) => [e, (e.matches('input[type=checkbox], input[type=radio]') && e.closest('label') || e).getBoundingClientRect()])
  .filter(([e, r]) => r.width > 1 && r.right > 0 && (r.width < 44 || r.height < 44)
    && !(getComputedStyle(e).display === 'inline' && [...e.parentElement.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())))
  .map(([e, r]) => `${location.pathname} ${e.tagName} "${(e.textContent.trim() || e.name || '').slice(0, 40)}" ${Math.round(r.width)}x${Math.round(r.height)}`);

/** Headings and items that the stylesheet takes for one link, though they say more than the link:
 * the link would become a box in the middle of a sentence. */
const boxed = () => [...document.querySelectorAll('main :is(h2, h3, dt, legend, .gf-link-item) > a:only-child')]
  .filter((a) => [...a.parentElement.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()))
  .map((a) => `${location.pathname} a link in a sentence: "${a.parentElement.textContent.trim().slice(0, 60)}"`);

for (let lane = 0; lane < LANES; lane += 1) {
  test(`every control fits a finger on a phone (${lane + 1} of ${LANES})`, async ({ page }) => {
    test.setTimeout(120000);
    await page.setViewportSize({ width: 390, height: 844 });
    const found = [];
    for (const url of urls.filter((_, i) => i % LANES === lane)) {
      await page.goto(url);
      await page.evaluate(() => document.querySelectorAll('main details').forEach((d) => { d.open = true; }));
      found.push(...await page.evaluate(small), ...await page.evaluate(boxed));
    }
    expect(found).toEqual([]);
  });
}

// Every link, button and field of every page is at least 44 by 44 px on a phone (I0027). A link
// inside a sentence is exempt, as in WCAG 2.5.5, and a tick box counts with its label.
import { BASE, LIVE, expect, sitemapUrls, test } from './fixtures.mjs';

const LANES = 12;
// The build is walked whole; production, which serves the same build, by one page of each folder.
const folder = (url) => url.replace(BASE, '').replace(/[^/]+\/$/, '');
const all = sitemapUrls();
const urls = LIVE ? all.filter((u, i) => all.findIndex((v) => folder(v) === folder(u)) === i) : all;

/** The controls of the open page that are too small for a finger. */
const small = () => [...document.querySelectorAll('a[href], button, input, select, summary')]
  .filter((e) => e.checkVisibility({ visibilityProperty: true, opacityProperty: true }))
  .map((e) => [e, (e.matches('input[type=checkbox], input[type=radio]') && e.closest('label') || e).getBoundingClientRect()])
  .filter(([e, r]) => r.width > 1 && r.right > 0 && (r.width < 44 || r.height < 44)
    && !(getComputedStyle(e).display === 'inline' && [...e.parentElement.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())))
  .map(([e, r]) => `${location.pathname} ${e.tagName} "${(e.textContent.trim() || e.name || '').slice(0, 40)}" ${Math.round(r.width)}x${Math.round(r.height)}`);

for (let lane = 0; lane < LANES; lane += 1) {
  test(`every control fits a finger on a phone (${lane + 1} of ${LANES})`, async ({ page }) => {
    test.setTimeout(120000);
    await page.setViewportSize({ width: 390, height: 844 });
    const found = [];
    for (const url of urls.filter((_, i) => i % LANES === lane)) {
      await page.goto(url);
      found.push(...await page.evaluate(small));
    }
    expect(found).toEqual([]);
  });
}

// Every page whose head carries a picture shows it through gf/parts/masthead.html (rule
// project.masthead-picture-fills-its-edge). From lg up the picture is flush with the panel's right
// edge, exactly as tall as the panel, never stretched, and fades out to the left under the text,
// which lies above it at full opacity; below lg it is a band across the top of the panel that fades
// into the text. The pages are read from the build, so a new page with a picture is measured.
import { BASE, expect, siteText, sitemapUrls, test } from './fixtures.mjs';

const pages = sitemapUrls().filter((url) => siteText(`${url.slice(BASE.length)}index.html`).includes('data-hero-picture'));

/** The head, its picture, the image the reader sees and the text, as the browser lays them out. */
function measure() {
  const box = document.querySelector('[data-hero-picture]');
  const head = box.closest('[data-hero]');
  const text = head.querySelector(':scope > .gf-masthead-text');
  const img = [...box.querySelectorAll('img')].find((i) => getComputedStyle(i).display !== 'none');
  const rect = (e) => {
    const r = e.getBoundingClientRect();
    return { top: r.top, right: r.right, bottom: r.bottom, left: r.left, width: r.width, height: r.height };
  };
  const hs = getComputedStyle(head);
  const h = rect(head);
  const inner = {
    top: h.top + parseFloat(hs.borderTopWidth), right: h.right - parseFloat(hs.borderRightWidth),
    bottom: h.bottom - parseFloat(hs.borderBottomWidth), left: h.left + parseFloat(hs.borderLeftWidth),
  };
  const b = rect(box);
  const style = getComputedStyle(box);
  // What a pointer meets inside the picture where the text may run belongs to the text: the text
  // lies above the picture, not under it.
  const probe = document.elementFromPoint(b.left + b.width / 4, Math.min(b.bottom, rect(text).bottom) - 4);
  let opacity = 1;
  for (let e = head.querySelector('h1'); e; e = e.parentElement) opacity *= Number(getComputedStyle(e).opacity);
  return {
    inner, box: b, img: rect(img), h1: rect(head.querySelector('h1')),
    fit: getComputedStyle(img).objectFit, src: img.currentSrc, twins: box.querySelectorAll('img').length,
    ratio: img.naturalWidth / img.naturalHeight,
    mask: style.maskImage && style.maskImage !== 'none' ? style.maskImage : style.webkitMaskImage,
    textAbove: !!text && text.contains(probe), opacity,
    overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
  };
}

async function open(page, url, width, colorScheme) {
  await page.setViewportSize({ width, height: 900 });
  await page.emulateMedia({ colorScheme });
  expect((await page.goto(url)).status()).toBe(200);
  await expect.poll(() => page.evaluate(() => [...document.querySelectorAll('[data-hero-picture] img')]
    .some((i) => getComputedStyle(i).display !== 'none' && i.complete && i.naturalWidth > 0))).toBe(true);
  return page.evaluate(measure);
}

const near = (a, b, what) => expect(Math.abs(a - b), what).toBeLessThanOrEqual(1);
// Transparent where it begins, opaque where it ends: towards the right from lg up, downwards below.
const FADES_RIGHT = /^linear-gradient\((to right|90deg), (transparent|rgba\(0, 0, 0, 0\))/;
const FADES_DOWN = /^linear-gradient\((to bottom, )?rgb\(0, 0, 0\)[^,]*, (transparent|rgba\(0, 0, 0, 0\))\)$/;

function besideTheText(m, url) {
  const width = m.inner.right - m.inner.left;
  near(m.box.right, m.inner.right, `${url}: flush with the panel's right edge`);
  near(m.box.top, m.inner.top, `${url}: from the panel's top edge`);
  near(m.box.bottom, m.inner.bottom, `${url}: to the panel's bottom edge`);
  near(m.img.width, m.box.width, `${url}: the image fills its box`);
  near(m.img.height, m.box.height, `${url}: the image is as tall as the panel`);
  expect(m.fit, `${url}: cropped when it must be, never stretched`).toBe('cover');
  expect(m.box.width, `${url}: at most about half of the panel`).toBeLessThanOrEqual(width * 0.47);
  if (m.box.width < width * 0.45) {
    expect(Math.abs(m.box.width / m.box.height - m.ratio), `${url}: in its own proportions`).toBeLessThanOrEqual(0.02);
  }
  expect(m.mask, `${url}: fades out to the left`).toMatch(FADES_RIGHT);
  expect(m.textAbove, `${url}: the text lies above the picture`).toBe(true);
  expect(m.opacity, `${url}: the text is solid`).toBe(1);
  expect(m.overflow, `${url}: no sideways scroll`).toBeLessThanOrEqual(0);
}

test('the pictures of the three kinds of head are found in the build', () => {
  for (const kind of [/\/(simulace|en\/simulate)\/[^/]+\/$/, /\/(pro-koho|en\/for)\/[^/]+\/$/, /\/(lide|en\/people)\/[^/]+\/$/]) {
    expect(pages.some((u) => kind.test(u)), String(kind)).toBe(true);
  }
});

for (const url of pages) {
  const name = url.slice(BASE.length);
  test(`masthead ${name} at 1280 px in the light scheme`, async ({ page }) => {
    const m = await open(page, url, 1280, 'light');
    besideTheText(m, url);
    expect(m.src, url).not.toMatch(/-dark\.svg$/);
  });

  test(`masthead ${name} at 1024 px in the dark scheme`, async ({ page }) => {
    const m = await open(page, url, 1024, 'dark');
    besideTheText(m, url);
    if (m.twins === 2) expect(m.src, `${url}: the dark twin`).toMatch(/-dark\.svg$/);
  });

  for (const [width, colorScheme] of [[768, 'dark'], [390, 'light']]) {
    test(`masthead ${name} at ${width} px in the ${colorScheme} scheme`, async ({ page }) => {
      const m = await open(page, url, width, colorScheme);
      near(m.box.top, m.inner.top, `${url}: a band from the panel's top edge`);
      near(m.box.left, m.inner.left, `${url}: from the panel's left edge`);
      near(m.box.right, m.inner.right, `${url}: to the panel's right edge`);
      expect(m.box.height, `${url}: a band, not a strip`).toBeGreaterThan(100);
      expect(m.fit, url).toBe('cover');
      expect(m.mask, `${url}: fades into the text`).toMatch(FADES_DOWN);
      expect(m.h1.top, `${url}: the heading below the picture`).toBeGreaterThan(m.box.top + m.box.height / 2);
      expect(m.textAbove, `${url}: the text lies above the picture`).toBe(true);
      expect(m.opacity, url).toBe(1);
      expect(m.overflow, `${url}: no sideways scroll`).toBeLessThanOrEqual(0);
      if (colorScheme === 'dark' && m.twins === 2) expect(m.src, `${url}: the dark twin`).toMatch(/-dark\.svg$/);
    });
  }
}

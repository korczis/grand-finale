// What every reader gets: a phone (390 px: no sideways scroll, 16 px text, 44 px targets, a
// collapsed menu), a keyboard (skip link, simulation controls), no JavaScript (the static
// timeline and every fact), and the screenshots the report carries.
import { BASE, expect, test } from './fixtures.mjs';

const PAGES = ['', 'en/', 'pro-koho/novinari/', 'en/use-cases/friend-confirmation/', 'pravidla/vedome-potvrzeni/',
  'en/simulate/digital-archive-handover/', 'en/features/', 'otazky/', 'en/architecture/plan-model/'];

test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  for (const p of PAGES) {
    test(`phone ${p || '/'}`, async ({ page }) => {
      expect((await page.goto(BASE + p)).status()).toBe(200);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
      expect(await page.evaluate(() => parseFloat(getComputedStyle(document.body).fontSize))).toBeGreaterThanOrEqual(16);
      await expect(page.locator('nav[aria-label=Main] [data-drawer-toggle=sidebar]')).toBeVisible();
      const small = await page.evaluate(() => [...document.querySelectorAll('nav[aria-label=Main] a, nav[aria-label=Main] button')]
        .filter((e) => e.offsetParent !== null)
        .map((e) => [e.textContent.trim() || e.getAttribute('aria-label'), e.getBoundingClientRect()])
        .filter(([, r]) => r.height < 44 || r.width < 44).map(([t]) => t));
      expect(small).toEqual([]);
    });
  }
  test('narrowing the window moves the focus out of the sidebar that becomes a drawer', async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(BASE);
    await page.locator('#sidebar [data-sidebar-section] a').first().focus();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator('[data-drawer-toggle=sidebar]')).toBeFocused();
    await expect(page.locator('#sidebar')).toHaveJSProperty('inert', true);
  });

  test('a page chosen in the phone drawer closes it, a new tab does not', async ({ page }) => {
    await page.goto(BASE);
    const drawer = page.locator('#sidebar');
    await page.locator('[data-drawer-toggle=sidebar]').click();
    await expect(drawer).toHaveAttribute('aria-modal', 'true');
    // The click is seen by the drawer without leaving the page, which would drop its coverage.
    await page.evaluate(() => window.addEventListener('click', (e) => e.preventDefault(), { capture: true }));
    const link = drawer.locator('li a').first();
    await link.click({ modifiers: ['Shift'] });
    await expect(drawer).toHaveAttribute('aria-modal', 'true');
    await link.click();
    await expect(drawer).not.toHaveAttribute('aria-modal', 'true');
    await expect(page.locator('[drawer-backdrop]')).toHaveCount(0);
  });

  test('phone drawer keeps focus inside and closes with Escape, close, backdrop and resize', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto(`${BASE}en/`);
    const drawer = page.locator('#sidebar');
    const toggle = page.locator('[data-drawer-toggle=sidebar]');
    const close = drawer.getByRole('button', { name: 'Close navigation' });
    await expect(drawer).toHaveJSProperty('inert', true);
    await toggle.focus();
    await page.keyboard.press('Enter');
    await expect(close).toBeFocused();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await expect(drawer).toHaveAttribute('aria-modal', 'true');
    await expect(page.locator('#main-content')).toHaveJSProperty('inert', true);
    await page.keyboard.press('/');
    await expect(page.locator('#site-search')).toBeHidden();
    await page.keyboard.press('Shift+Tab');
    await expect(drawer.locator('a').last()).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(close).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(toggle).toBeFocused();
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(page.locator('#main-content')).toHaveJSProperty('inert', false);

    await toggle.click();
    await close.click();
    await expect(toggle).toBeFocused();
    await toggle.click();
    await page.locator('[drawer-backdrop]').click({ position: { x: 312, y: 120 } });
    await expect(toggle).toBeFocused();
    await toggle.click();
    await page.setViewportSize({ width: 1280, height: 800 });
    await expect(drawer).not.toHaveAttribute('aria-modal', 'true');
    await expect(drawer).toHaveJSProperty('inert', false);
    await expect(page.locator('[drawer-backdrop]')).toHaveCount(0);
    await expect(page.locator('body')).not.toHaveClass(/overflow-hidden/);
    await page.setViewportSize({ width: 390, height: 700 });
    await expect(drawer).toHaveJSProperty('inert', true);
  });

  test('phone sidebar opens and leads on', async ({ page }) => {
    await page.goto(`${BASE}en/`);
    await expect(page.locator('#sidebar')).toHaveJSProperty('inert', true);
    await page.locator('[data-drawer-toggle=sidebar]').click();
    await expect(page.locator('#sidebar')).toHaveJSProperty('inert', false);
    await page.locator('#sidebar').getByRole('link', { name: 'Rules', exact: true }).click();
    await expect(page).toHaveURL(`${BASE}en/rules/`);
  });
});

test('desktop: the sidebar is persistent, visible to assistive technology and in the tab order', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/features/`);
  const sidebar = page.locator('#sidebar');
  await expect(sidebar).toBeVisible();
  await expect(sidebar).not.toHaveAttribute('aria-hidden', 'true');
  await expect(sidebar).toHaveJSProperty('inert', false);
  await expect(page.locator('[data-drawer-toggle=sidebar]')).toBeHidden();
  await sidebar.getByRole('link', { name: 'Rules', exact: true }).click();
  await expect(page).toHaveURL(`${BASE}en/rules/`);
});

test('keyboard: skip link first, simulation steps by Enter', async ({ page }) => {
  await page.goto(`${BASE}en/simulate/digital-archive-handover/`);
  await page.keyboard.press('Tab');
  await expect(page.locator(':focus')).toHaveText('Skip to content');
  await page.keyboard.press('Enter');
  await expect(page.locator('#main')).toBeFocused();
  await page.getByRole('button', { name: 'Next step' }).focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/step=2#s2$/);
});

test.describe('no JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the static timeline carries every step', async ({ page }) => {
    await page.goto(`${BASE}simulace/predani-digitalniho-archivu/`);
    const steps = page.locator('li[id^=s]');
    expect(await steps.count()).toBeGreaterThan(5);
    await expect(steps.last()).toBeVisible();
    await expect(page.locator('#result [data-expected-digest]')).toContainText('sha256:');
    // The story and its simulation name the same recipient, in plain words.
    await expect(page.locator('#result [data-received]')).toContainText('bratr');
    await expect(page.locator('[data-follow]')).toBeVisible();
    await page.goto(BASE);
    await expect(page.locator('h1')).toHaveText('Když se neozveš, co se má stát?');
    await page.goto(`${BASE}en/`);
    await expect(page.locator('h1')).toHaveText('If you stop checking in, what should happen?');
  });
});

for (const [name, size] of [['phone', { width: 390, height: 844 }], ['desktop', { width: 1440, height: 900 }]]) {
  test(`screenshots ${name}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    for (const p of ['', 'en/', 'pro-koho/novinari/', 'en/use-cases/friend-confirmation/', 'pravidla/vedome-potvrzeni/', 'en/simulate/digital-archive-handover/?step=6']) {
      expect((await page.goto(BASE + p)).status()).toBe(200);
      await page.screenshot({ path: info.outputPath(`${name}-${p.replace(/[^a-z0-9]+/gi, '-') || 'home'}.png`), fullPage: false });
    }
  });
}

for (const [home, word, label] of [['', 'přítel', 'Najít stránku nebo konektor'], ['en/', 'quorum', 'Find a page or connector']]) {
  test(`search finds pages in its own language: ${home || 'cs'}`, async ({ page }) => {
    await page.goto(BASE + home);
    await page.getByRole('button', { name: label, exact: true }).click();
    await page.locator('#site-search').fill(word);
    const hit = page.locator('[data-finder] [data-hit]').first();
    await expect(hit).toBeVisible();
    const href = await hit.getAttribute('href');
    expect(href.startsWith(`${BASE}en/`)).toBe(home === 'en/');
  });
}

test('how it works names each step in plain words; node ids wait behind the engineers door', async ({ page }) => {
  for (const [url, first] of [['jak-to-funguje/', 'Plán kontrol'], ['en/how-it-works/', 'The schedule']]) {
    await page.goto(`${BASE}${url}`);
    const steps = page.locator('[data-steps] > li');
    await expect(steps).toHaveCount(9);
    await expect(steps.first()).toContainText(first);
    await expect(steps.locator('code, .font-mono')).toHaveCount(0);
    const door = page.locator('#kinds ~ details[data-engineers], section[aria-labelledby=kinds] details[data-engineers]').first();
    await expect(door.locator('th[scope=row]').first()).toBeHidden();
    await door.locator('summary').click();
    await expect(door.locator('th[scope=row]').first()).toHaveText('schedule');
  }
  expect(page.consoleErrors).toEqual([]);
});

// The owner's verdict on /jak-to-funguje/ (2026-12-18): a light box on the dark theme with tiny
// labels, timeline markers printed over each other, step cards and headings nobody can link to.
test('how it works: pictures follow the theme at real size, markers never overlap, everything links', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const url of ['jak-to-funguje/', 'en/how-it-works/']) {
    await page.goto(`${BASE}${url}`);
    await page.evaluate(() => { document.documentElement.classList.add('dark'); });
    // The plan graph is the graph component (graph.spec.mjs); the timeline is the timeline chart
    // (timeline-chart.spec.mjs), painted from the theme's tokens.
    const fig = page.locator('[data-how-timeline] [data-timeline-chart]');
    await fig.scrollIntoViewIfNeeded();
    await expect(fig).toHaveAttribute('data-ready', '');
    await expect.poll(() => fig.evaluate((f) => f.__gfTimeline.chart.getOption().yAxis[0].axisLabel.color)).toBe(
      await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--color-heading').trim()));
    const look = await fig.evaluate((f) => ({
      bg: getComputedStyle(f.querySelector('[data-tl-canvas]')).backgroundColor,
      sizes: [...f.querySelectorAll('svg text')].filter((t) => t.getBoundingClientRect().height > 0).map((t) => parseFloat(getComputedStyle(t).fontSize) || Number(t.getAttribute('font-size')) || 12),
    }));
    // In dark the backdrop is a dark token, not the light paper; labels render at >= 12 px.
    const lum = (c) => c.match(/[\d.]+/g).slice(0, 3).reduce((a, v) => a + Number(v), 0) / 3;
    expect(lum(look.bg), `${url} timeline backdrop`).toBeLessThan(90);
    expect(Math.min(...look.sizes), `${url} smallest label`).toBeGreaterThanOrEqual(12);
    // No two marks are drawn over each other: the steps of one lane at one instant are one mark.
    const marks = await fig.evaluate((f) => {
      const c = f.__gfTimeline.chart;
      return c.getOption().series.flatMap((x, i) => x.data.map((d) => c.convertToPixel({ seriesIndex: i }, d.value)));
    });
    expect(marks.length).toBeGreaterThan(0);
    for (let i = 0; i < marks.length; i++) {
      for (let j = i + 1; j < marks.length; j++) {
        const apart = Math.hypot(marks[i][0] - marks[j][0], marks[i][1] - marks[j][1]);
        expect(apart, `markers ${i + 1} and ${j + 1}`).toBeGreaterThanOrEqual(20);
      }
    }
    const cards = page.locator('[data-steps] > li');
    const n = await cards.count();
    for (let i = 0; i < n; i++) {
      const id = await cards.nth(i).getAttribute('id');
      expect(id).toMatch(/^kind-/);
      await expect(cards.nth(i).locator(`h3 a[href="#${id}"]`)).toHaveCount(1);
    }
    for (const h of await page.locator('main h2[id]').all()) {
      const id = await h.getAttribute('id');
      await expect(h.locator(`a[href="#${id}"]`)).toHaveCount(1);
    }
    const chip = page.locator('[data-kind-steps] a').first();
    const target = await chip.getAttribute('href');
    await chip.click();
    await expect(page).toHaveURL(new RegExp(`${target}$`));
    await expect(page.locator(target)).toBeInViewport();
    const door = page.locator('section[aria-labelledby=kinds] details[data-engineers]');
    await door.locator('summary').click();
    await door.locator('th[scope=row] a').first().click();
    await expect(page).toHaveURL(/#kind-schedule$/);
  }
  expect(page.consoleErrors).toEqual([]);
});

test('an audience at risk is told plainly that this version protects no one yet', async ({ page }) => {
  await page.goto(`${BASE}pro-koho/rodina-a-pratele/`);
  await expect(page.locator('[data-at-risk]')).toHaveCount(0);
  for (const [url, says] of [['pro-koho/novinari/', 'Zatím nikoho nechrání.'], ['en/for/journalists/', 'protects no one yet'],
    ['en/for/whistleblowers/', 'protects no one yet'], ['en/for/conflict-zones/', 'protects no one yet']]) {
    const r = await page.goto(`${BASE}${url}`);
    expect(r.status()).toBe(200);
    const note = page.locator('[data-at-risk]');
    await expect(note).toContainText(says);
    // Generic and honest: it sends nobody to an organisation it does not name.
    await expect(note).not.toContainText(/organi[sz]ac/i);
  }
  await expect(page.locator('#story ~ p').first()).toContainText('Amira');
});

test('the stories end honestly: what happens to late messages, the letter, and what it is not', async ({ page }) => {
  // Conflict zones: no message arrives in the scenario; one after the effect is only recorded late.
  await page.goto(`${BASE}en/for/conflict-zones/`);
  await expect(page.locator('[data-consequence=effect]')).toContainText('recorded as late');
  await expect(page.locator('[data-consequence=confirm]')).toContainText('until the hold ends');
  // Digital legacy: the letter is resolved from the plan, and the page says it is not a will.
  await page.goto(`${BASE}pro-koho/digitalni-pozustalost/`);
  await expect(page.locator('[data-consequence=effect]')).toContainText('Dopis tento plán nepředá nikomu');
  await expect(page.locator('[data-own-limit]')).toContainText('není závěť');
  // Journalists: the stakes of a false alarm are stated.
  await page.goto(`${BASE}en/for/journalists/`);
  await expect(page.locator('#story ~ p').first()).toContainText('A false alarm would mean');
  // Whistleblowers: Petra's stand-down has its motive, and the story never calls the handover a release.
  await page.goto(`${BASE}en/for/whistleblowers/`);
  await expect(page.locator('#story ~ p').first()).toContainText('wants to decide about the handover herself');
  for (const part of ['header h1', 'header p', '#helps ~ p', '#story ~ p', '#story ~ ol', '#decision-h ~ p', '#cons ~ div', '#not-yet ~ p']) {
    for (const text of await page.locator(part).allInnerTexts()) expect(text, part).not.toMatch(/\breleas/i);
  }
});

test('theme toggle switches html.dark and keeps it across a reload', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  const html = page.locator('html');
  const dark = await html.evaluate((e) => e.classList.contains('dark'));
  await page.locator('nav[aria-label=Main] button[x-data="theme"]').click();
  await expect(html).toHaveClass(dark ? /^(?![\s\S]*\bdark\b)/ : /\bdark\b/);
  expect(await page.evaluate(() => localStorage.getItem('color-theme'))).toBe(dark ? 'light' : 'dark');
  await page.reload();
  await expect(html).toHaveClass(dark ? /^(?![\s\S]*\bdark\b)/ : /\bdark\b/);
});

// The browser's clipboard needs a permitted, focused document; each test decides what it does.
const clipboard = (page, ok) =>
  page.addInitScript((ok) => {
    Object.defineProperty(Clipboard.prototype, 'writeText', {
      configurable: true,
      value: async (t) => {
        if (!ok) throw new DOMException('Write permission denied.', 'NotAllowedError');
        window.__copied = t;
      },
    });
  }, ok);

test('a code window copies its code and says so', async ({ page }) => {
  await clipboard(page, true);
  await page.goto(`${BASE}funkce/pravidelne-vyzvy/`);
  // The configuration sits behind the engineers' door; open it first.
  await page.locator('main details[data-engineers]').evaluateAll((ds) => ds.forEach((d) => { d.open = true; }));
  const copy = page.locator('main figure:not([data-graph]) button').first();
  await copy.click();
  await expect(copy).toHaveText('Zkopírováno');
  const code = await page.locator('main figure pre').first().innerText();
  expect(await page.evaluate(() => window.__copied)).toBe(code);
  await expect(copy).toHaveText('Kopírovat', { timeout: 4000 });
});

test('a refused clipboard says so and selects the code', async ({ page }) => {
  await clipboard(page, false);
  await page.goto(`${BASE}funkce/pravidelne-vyzvy/`);
  // The configuration sits behind the engineers' door; open it first.
  await page.locator('main details[data-engineers]').evaluateAll((ds) => ds.forEach((d) => { d.open = true; }));
  const copy = page.locator('main figure:not([data-graph]) button').first();
  await copy.click();
  await expect(copy).toHaveText('Nešlo zkopírovat: označeno');
  const code = await page.locator('main figure pre').first().innerText();
  expect((await page.evaluate(() => String(getSelection()))).trim()).toBe(code.trim());
});

test('search opens on its button and closes on Escape', async ({ page }) => {
  await page.goto(`${BASE}en/`);
  await page.locator('nav[aria-label=Main] button', { hasText: 'Find a page' }).click();
  await expect(page.locator('#site-search')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#site-search')).toBeHidden();
});

// One shell on every page (owner decision 2026-12-18): the landing had a top menu, a menu button
// and a narrow search while inner pages had a sidebar, so the logo, menu and search jumped.
const SHELL_PAGES = ['', 'jak-to-funguje/', 'pro-koho/', 'konektory/', 'en/', 'en/how-it-works/', 'en/simulate/'];
const shellOf = (page) => page.evaluate(() => {
  const box = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round).join(' '); };
  const nav = document.querySelector('nav[aria-label=Main]');
  const shown = (e) => e && getComputedStyle(e).display !== 'none' && e.getBoundingClientRect().width > 0;
  return {
    nav: box(nav), logo: box(nav.querySelector('a[href]')),
    search: box(nav.querySelector('[x-data=search] > button')),
    toggle: shown(nav.querySelector('[data-drawer-toggle=sidebar]')),
    navLinks: [...nav.querySelectorAll('a')].filter(shown).length,
    sidebar: box(document.getElementById('sidebar')), content: Math.round(document.getElementById('main-content').getBoundingClientRect().x),
  };
});

for (const width of [1024, 1440]) {
  test(`one shell at ${width}px: every page has the same navbar, sidebar and content edge`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    let first;
    for (const p of SHELL_PAGES) {
      await page.goto(`${BASE}${p}`);
      const s = await shellOf(page);
      expect(s.toggle, `${p} menu button`).toBe(false);
      expect(s.content, `${p} content edge`).toBe(256);
      await expect(page.locator('#sidebar')).toHaveJSProperty('inert', false);
      first ??= s;
      expect(s, `${p} against ${SHELL_PAGES[0] || '/'}`).toEqual(first);
    }
  });
}

test('one shell on a phone: every page opens the same drawer from the same button', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  let first;
  for (const p of SHELL_PAGES) {
    await page.goto(`${BASE}${p}`);
    const s = await shellOf(page);
    expect(s.toggle, `${p} menu button`).toBe(true);
    expect(s.content).toBe(0);
    first ??= s;
    expect({ ...s, sidebar: null }, p).toEqual({ ...first, sidebar: null });
  }
  const sidebar = page.locator('#sidebar');
  await expect(sidebar).toHaveJSProperty('inert', true);
  await page.locator('nav[aria-label=Main] [data-drawer-toggle=sidebar]').click();
  await expect(sidebar).toHaveJSProperty('inert', false);
  await expect(sidebar.locator('a').first()).toBeInViewport();
});

test('the plan editor is described as the form it is, never as a diagram builder (I0051)', async ({ page }) => {
  for (const [url, title, form] of [['funkce/vizualni-editor/', 'Editor plánu', 'formulář'], ['en/features/visual-editor/', 'Plan editor', 'form']]) {
    const r = await page.goto(`${BASE}${url}`);
    expect(r.status()).toBe(200);
    await expect(page.locator('h1')).toHaveText(title);
    const text = await page.locator('main').innerText();
    expect(text).toContain(form);
    expect(text).not.toMatch(/Build your plan as a diagram|Sestav si plán jako schéma|Visual plan editor|Vizuální editor/);
  }
});

test.describe('phone crumbs', () => {
  test.use({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  test('the page title is not repeated above its h1 on a phone, and stays for screen readers', async ({ page }) => {
    await page.goto(`${BASE}en/use-cases/friend-confirmation/`);
    const current = page.locator('[data-crumb-current]');
    await expect(current).toHaveText(await page.locator('h1').innerText());
    await expect(current).toHaveCSS('position', 'absolute');
    await expect(current).toHaveAttribute('aria-current', 'page');
    const chevrons = page.locator('nav[aria-label=Breadcrumb] svg');
    await expect(chevrons.last()).toBeHidden();
    if (await chevrons.count() > 1) await expect(chevrons.first()).toBeVisible();
  });
});

test('the current crumb is shown from sm up', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 800 });
  await page.goto(`${BASE}en/use-cases/friend-confirmation/`);
  await expect(page.locator('[data-crumb-current]')).toBeVisible();
  await expect(page.locator('nav[aria-label=Breadcrumb] svg').last()).toBeVisible();
});

test('persona illustrations have a dark twin that the dark theme shows', async ({ page }) => {
  await page.goto(`${BASE}en/for/`);
  const twin = page.locator('img[data-dark-twin]').first();
  await expect(twin).toBeHidden();
  await page.evaluate(() => { document.documentElement.classList.add('dark'); });
  await expect(twin).toBeVisible();
  await expect(twin).toHaveAttribute('src', /gen\/audience-[a-z]+-dark\.svg$/);
  // Fetched by the page, so the test server answers for the production address in the markup.
  const svg = await twin.evaluate(async (img) => { const r = await fetch(img.src); return { status: r.status, text: await r.text() }; });
  expect(svg.status).toBe(200);
  expect(svg.text).not.toContain('"#fff"');
  await expect.poll(() => twin.evaluate((img) => img.naturalWidth)).toBeGreaterThan(0);
  await page.goto(`${BASE}pro-koho/novinari/`);
  await page.evaluate(() => { document.documentElement.classList.add('dark'); });
  await expect(page.locator('main img[data-dark-twin]')).toBeVisible();
});

// Every code window keeps its own dark surface whatever classes its template gave it: the text is
// measured as painted, in both themes, and its copy button speaks the page's language.
for (const [lang, url, copy] of [
  ['cs', 'simulace/predani-digitalniho-archivu/', 'Kopírovat'],
  ['en', 'en/simulate/digital-archive-handover/', 'Copy'],
  ['cs', 'funkce/simulator/', 'Kopírovat'],
  ['cs', 'simulace/', 'Kopírovat'],
]) {
  test(`code windows are readable in both themes (${url})`, async ({ page }) => {
    await page.goto(BASE + url);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    await expect(page.locator('main pre').first()).toBeAttached();
    await expect(page.locator('main figure figcaption button').first()).toHaveText(copy);
    for (const dark of [false, true]) {
      const ratios = await page.evaluate((on) => {
        document.documentElement.classList.toggle('dark', on);
        const cv = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
        const rgba = (css) => { cv.clearRect(0, 0, 1, 1); cv.fillStyle = css; cv.fillRect(0, 0, 1, 1); return [...cv.getImageData(0, 0, 1, 1).data]; };
        const part = (x) => (x / 255 <= 0.03928 ? x / 255 / 12.92 : ((x / 255 + 0.055) / 1.055) ** 2.4);
        const lum = ([r, g, b]) => 0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b);
        return [...document.querySelectorAll('main pre')].map((pre) => {
          const code = pre.querySelector('code') || pre;
          let el = code;
          while (rgba(getComputedStyle(el).backgroundColor)[3] < 255) el = el.parentElement;
          const [hi, lo] = [lum(rgba(getComputedStyle(code).color)), lum(rgba(getComputedStyle(el).backgroundColor))].sort((a, b) => b - a);
          return (hi + 0.05) / (lo + 0.05);
        });
      }, dark);
      for (const ratio of ratios) expect(ratio, dark ? 'dark' : 'light').toBeGreaterThanOrEqual(4.5);
    }
  });
}

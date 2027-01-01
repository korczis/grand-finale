// The timeline chart (rule project.timelines-are-one-component, js/gf-timeline.js): one generic
// component draws every run's steps on a time axis. The owner, 2026-12-19, verbatim: "je hnusna
// komponenta, neumime neco lepsiho pomoci knihoven ... ale at je to komponenta, obecna,
// parametrizoana, respektuje light/dark, dase chainovat / ovladat ... vse pokryj 100 % test
// coverage + benchmark + enforce for future". Each part of that order is a test here; the budgets
// of the benchmark at the end are measured, and the coverage gate keeps every line run.
import { BASE, expect, isPage, test } from './fixtures.mjs';

const ARCHIVE = { cs: 'scenare/predani-digitalniho-archivu/', en: 'en/use-cases/digital-archive-handover/' };
const HOW = ['jak-to-funguje/', 'en/how-it-works/'];
const chart = '[data-timeline-chart]';
const tl = (page, fn, arg) => page.locator(chart).first().evaluate(fn, arg);
const ready = (page) => expect(page.locator(chart).first()).toHaveAttribute('data-ready', '');
const step = (page) => page.evaluate(() => document.querySelector('[data-scenario-views]').parentElement._x_dataStack[0].step);
// Every step is on the chart: a mark holds one step, or the steps of one lane at one instant.
const marks = (page) => tl(page, (el) => el.__gfTimeline.chart.getOption().series.reduce((n, x) => n + x.data.reduce((k, d) => k + d.ids.length, 0), 0));
// Where the mark of step n is: its series (one per kind) and its place in it.
const where = (page, n) => tl(page, (el, id) => {
  const all = el.__gfTimeline.chart.getOption().series;
  const seriesIndex = all.findIndex((x) => x.data.some((d) => d.id === id));
  return { seriesIndex, dataIndex: all[seriesIndex].data.findIndex((d) => d.id === id) };
}, n);

async function timeline(page, url, query = '') {
  await page.goto(`${BASE}${url}?view=timeline${query}`);
  await ready(page);
}

for (const [lang, url] of Object.entries(ARCHIVE)) {
  test(`a scenario's timeline is the chart, one mark per step, lanes named in its language: ${lang}`, async ({ page }) => {
    await timeline(page, url);
    // The run's steps, as the text timeline of the same page lists them.
    const steps = await page.locator('#view-flow [data-timeline] [data-step]').count();
    expect(steps).toBeGreaterThan(5);
    expect(await marks(page)).toBe(steps);
    const lanes = await tl(page, (el) => el.__gfTimeline.chart.getOption().yAxis[0].data);
    const kinds = await tl(page, (el) => [...new Set(el.__gfTimeline.events.map((e) => e.node_kind))]);
    expect(lanes).toHaveLength(kinds.length);
    // Every lane has a word from the words file, never the engine's kind.
    for (const [i, k] of kinds.entries()) expect(lanes[i], k).not.toBe(k);
    await expect(page.locator(`${chart} svg`).first()).toBeVisible();
    await expect(page.locator(`${chart} [data-tl-canvas]`)).toHaveAttribute('aria-label', /.+/);
  });
}

test('the chart follows the theme, light and dark, without a reload', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const look = () => tl(page, (el) => ({
    label: el.__gfTimeline.chart.getOption().yAxis[0].axisLabel.color,
    heading: getComputedStyle(document.documentElement).getPropertyValue('--color-heading').trim(),
  }));
  await page.evaluate(() => document.documentElement.classList.remove('dark'));
  const light = await look();
  await page.evaluate(() => document.documentElement.classList.add('dark'));
  await expect.poll(async () => (await look()).label).not.toBe(light.label);
  const dark = await look();
  expect(dark.label).toBe(dark.heading);
  expect(light.label).toBe(light.heading);
});

test('chained with the player both ways: a step marks the chart, a mark moves the player', async ({ page }) => {
  await timeline(page, ARCHIVE.en, '&step=3');
  await expect.poll(() => tl(page, (el) => el.__gfTimeline.now)).toBe(3);
  // A reader chooses step 7 on the chart: the player goes there, and anyone else is told.
  const told = page.evaluate(() => new Promise((ok) => window.addEventListener('gf:timeline', (e) => ok(e.detail.n), { once: true })));
  await page.locator('[data-tl-canvas]').scrollIntoViewIfNeeded();
  // A step whose mark no other mark covers, so the click lands on it.
  const free = await tl(page, (el) => {
    const c = el.__gfTimeline.chart;
    const pts = c.getOption().series.flatMap((x, i) => x.data.map((d) => ({ id: d.id, p: c.convertToPixel({ seriesIndex: i }, d.value) })));
    return pts.find((a) => a.id > 3 && pts.every((b) => b === a || Math.hypot(a.p[0] - b.p[0], a.p[1] - b.p[1]) > 26)).id;
  });
  const seven = await where(page, free);
  const at = await tl(page, (el, w) => {
    const c = el.__gfTimeline.chart;
    const [x, y] = c.convertToPixel({ seriesIndex: w.seriesIndex }, c.getOption().series[w.seriesIndex].data[w.dataIndex].value);
    const r = el.querySelector('[data-tl-canvas]').getBoundingClientRect();
    return { x: r.left + x, y: r.top + y };
  }, seven);
  await page.mouse.click(at.x, at.y);
  expect(await told).toBe(free);
  await expect.poll(() => step(page)).toBe(free);
  await expect.poll(() => tl(page, (el) => el.__gfTimeline.now)).toBe(free);
  // The marked step stands out: a bigger mark with a thicker border.
  const sizes = await tl(page, (el) => Object.fromEntries(el.__gfTimeline.chart.getOption().series.flatMap((x) => x.data).map((d) => [d.id, d.symbolSize])));
  expect(sizes[free][1]).toBeGreaterThan(sizes[1][1]);
});

test('zoomed by its buttons, the window kept in the address and opened from it', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  await page.locator('[data-tl-in]').click();
  await expect.poll(() => new URL(page.url()).searchParams.get('tl')).toMatch(/^\d+-\d+$/);
  const narrowed = new URL(page.url()).searchParams.get('tl').split('-').map(Number);
  expect(narrowed[1] - narrowed[0]).toBeLessThan(100);
  await page.locator('[data-tl-out]').click();
  await page.locator('[data-tl-out]').click();
  await expect.poll(() => new URL(page.url()).searchParams.get('tl')).toBeNull();
  await page.goto(`${BASE}${ARCHIVE.en}?view=timeline&tl=20-60`);
  await ready(page);
  expect(await tl(page, (el) => el.__gfTimeline.current())).toEqual([20, 60]);
  // A step outside the window brings the window to it, and the address says the window shown.
  await tl(page, (el) => el.__gfTimeline.mark(1));
  expect(await tl(page, (el) => el.__gfTimeline.current())).toEqual([0, 40]);
  expect(new URL(page.url()).searchParams.get('tl')).toBe('0-40');
  await page.locator('[data-tl-reset]').click();
  expect(await tl(page, (el) => el.__gfTimeline.current())).toEqual([0, 100]);
  expect(new URL(page.url()).searchParams.get('tl')).toBeNull();
  // A window that is no window is the whole run.
  await page.goto(`${BASE}${ARCHIVE.en}?view=timeline&tl=70-10`);
  await ready(page);
  expect(await tl(page, (el) => el.__gfTimeline.current())).toEqual([0, 100]);
});

test('back brings the window and the hidden kinds of that address', async ({ page }) => {
  await timeline(page, ARCHIVE.en, '&tl=0-60');
  const kind = await tl(page, (el) => el.__gfTimeline.events[0].kind);
  const shown = () => tl(page, (el) => ({ window: el.__gfTimeline.current(), hidden: Object.keys(el.__gfTimeline.chart.getOption().legend[0].selected) }));
  // A new entry of the history, in which the reader zooms and hides a kind by hand.
  await page.evaluate(() => history.pushState(null, '', location.href));
  await tl(page, (el) => el.__gfTimeline.zoom(0.5) && undefined);
  await tl(page, (el, name) => el.__gfTimeline.chart.dispatchAction({ type: 'legendToggleSelect', name }), kind);
  await expect.poll(async () => (await shown()).hidden).toEqual([kind]);
  expect((await shown()).window).not.toEqual([0, 60]);
  expect(new URL(page.url()).searchParams.get('tlhide')).toBe(kind);
  await page.goBack();
  await expect.poll(shown).toEqual({ window: [0, 60], hidden: [] });
  expect(new URL(page.url()).searchParams.get('tl')).toBe('0-60');
});

test('steps of several kinds at one place are one mark that keeps each kind and time, and a hidden kind hides only its own', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const at = '2027-01-01T00:00:00Z';
  const e = (n, kind, when = at) => ({ n, at: when, node_kind: 'lane', kind, kind_label: kind.toUpperCase(), label: `step ${n}`, offset: `+${n}s` });
  const drawn = (page) => tl(page, (el) => el.__gfTimeline.chart.getOption().series
    .flatMap((s) => s.data.map((d) => ({ kind: s.name, ids: d.ids, said: d.steps.map((x) => `${x.id} ${x.kindLabel} ${x.offset}`), label: el.__gfTimeline.numbers(d.ids) }))));
  await tl(page, (el, list) => el.__gfTimeline.show(list) && undefined, [e(1, 'request'), e(2, 'rejected'), e(3, 'accepted'), e(4, 'accepted', '2027-01-09T00:00:00Z')]);
  expect(await drawn(page)).toEqual([
    { kind: 'accepted', ids: [4], said: ['4 ACCEPTED +4s'], label: '4' },
    { kind: '', ids: [1, 2, 3], said: ['1 REQUEST +1s', '2 REJECTED +2s', '3 ACCEPTED +3s'], label: '1–3' },
  ]);
  const tip = await tl(page, (el) => {
    const o = el.__gfTimeline.chart.getOption();
    return o.tooltip[0].formatter({ data: o.series.find((s) => s.name === '').data[0] });
  });
  for (const said of ['REQUEST · +1s', 'REJECTED · +2s', 'ACCEPTED · +3s']) expect(tip).toContain(said);
  // The legend hides the middle one: its neighbours stay, and the mark no longer counts it.
  await tl(page, (el) => el.__gfTimeline.chart.dispatchAction({ type: 'legendToggleSelect', name: 'rejected' }));
  await expect.poll(() => drawn(page)).toEqual([
    { kind: 'accepted', ids: [4], said: ['4 ACCEPTED +4s'], label: '4' },
    { kind: '', ids: [1, 3], said: ['1 REQUEST +1s', '3 ACCEPTED +3s'], label: '1 +1' },
  ]);
  // With the request hidden too, what stays is of one kind and takes its colour and shape.
  await tl(page, (el) => el.__gfTimeline.chart.dispatchAction({ type: 'legendToggleSelect', name: 'request' }));
  await expect.poll(async () => (await drawn(page)).map((d) => [d.kind, d.ids])).toEqual([['accepted', [3]], ['accepted', [4]]]);
});

test('a drag on the slider moves the window, and the address follows', async ({ page }) => {
  await timeline(page, ARCHIVE.en, '&tl=0-40');
  await tl(page, (el) => el.__gfTimeline.chart.dispatchAction({ type: 'dataZoom', start: 30, end: 70 }));
  await expect.poll(() => new URL(page.url()).searchParams.get('tl')).toBe('30-70');
  // Once the reader stops, the marks are grouped again for the new window.
  await expect.poll(() => tl(page, (el) => el.__gfTimeline.window)).toEqual([30, 70]);
});

test('full screen fills the window and Escape leaves it', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await timeline(page, ARCHIVE.en);
  await page.locator('[data-tl-full]').click();
  await expect(page.locator(chart)).toHaveAttribute('role', 'dialog');
  await expect.poll(() => page.locator('[data-tl-canvas]').evaluate((c) => c.getBoundingClientRect().height)).toBeGreaterThan(600);
  await page.keyboard.press('Escape');
  await expect(page.locator(chart)).not.toHaveAttribute('role', 'dialog');
  await expect.poll(() => page.locator('[data-tl-canvas]').evaluate((c) => c.getBoundingClientRect().height)).toBeLessThan(400);
});

test('generic: any events with the same fields, drawn by a script, calls chained', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const events = [
    { n: 1, at: '2027-01-01T00:00:00Z', node_kind: 'lane-a', kind: 'accepted', kind_label: 'A', label: 'first <b>', offset: '+0' },
    { n: 2, at: '2027-01-03T00:00:00Z', node_kind: 'lane-b', kind: 'unknown-kind', kind_label: 'B', label: 'second', offset: '+2d' },
  ];
  const drawn = await tl(page, (el, list) => {
    const t = el.__gfTimeline;
    const same = t.show(list).mark(2).zoom(0.5).reset().toggleFull().toggleFull().remember();
    const o = t.chart.getOption();
    return { same: same === t, n: o.series.reduce((k, x) => k + x.data.length, 0), lanes: o.yAxis[0].data };
  }, events);
  expect(drawn).toEqual({ same: true, n: 2, lanes: ['lane-a', 'lane-b'] });
  // One event alone sits in the middle of its window.
  expect(await tl(page, (el, one) => el.__gfTimeline.show(one).mark(1).current(), [events[0]])).toEqual([0, 100]);
  // The tooltip says the label as text, never as markup.
  const tip = await tl(page, (el) => el.__gfTimeline.chart.getOption().tooltip[0].formatter({ data: { id: 1, steps: [{ id: 1, label: 'x <b>', kindLabel: 'k', offset: '+1' }] } }));
  expect(tip).toContain('x &lt;b&gt;');
  expect(tip).not.toContain('<a');
  // A kind's legend shows its label.
  expect(await tl(page, (el) => el.__gfTimeline.chart.getOption().legend[0].formatter('accepted'))).toBe('A');
  expect(await tl(page, (el) => el.__gfTimeline.chart.getOption().legend[0].formatter('none'))).toBe('none');
  expect(await tl(page, (el) => el.__gfTimeline.choose(1) === el.__gfTimeline)).toBe(true);
});

test('the library loads on use: not before the view opens, a failure says so and retries', async ({ page }) => {
  const asked = [];
  page.on('request', (r) => { if (r.url().includes('vendor/echarts')) asked.push(r.url()); });
  let fail = true;
  await page.route('**/vendor/echarts.min.js', (route) => (fail ? route.abort() : route.fallback()));
  await page.route('**/gen/words.en.json', (route) => route.fulfill({ status: 404, body: '' }));
  await page.goto(`${BASE}${ARCHIVE.en}`);
  await page.waitForLoadState('networkidle');
  expect(asked, 'no chart library for a hidden timeline').toEqual([]);
  await page.locator('[data-tab="timeline"]').click();
  await expect(page.locator('[data-tl-error]')).toBeVisible();
  await expect(page.locator('[data-tl-error]')).toContainText('echarts');
  fail = false;
  await page.locator('[data-tl-retry]').click();
  await ready(page);
  // Without its words a lane keeps the engine's name, and the chart still draws.
  const lanes = await tl(page, (el) => el.__gfTimeline.chart.getOption().yAxis[0].data);
  expect(lanes.length).toBeGreaterThan(0);
});

test('every mark leads on: its tooltip links the rule that decided the step, and the page exists', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const ruled = await tl(page, (el) => el.__gfTimeline.events.filter((e) => e.rule).map((e) => e.n));
  expect(ruled.length, 'steps with a rule').toBeGreaterThan(0);
  const w = await where(page, ruled[0]);
  await tl(page, (el, x) => el.__gfTimeline.chart.dispatchAction({ type: 'showTip', ...x }), w);
  const link = page.locator(`${chart} a.gf-tl-link`);
  await expect(link).toBeVisible();
  const href = await link.getAttribute('href');
  const from = page.url();
  expect(isPage(new URL(href, from).href), href).toBe(true);
  // Every step's rule, not only the first, is a page of the site.
  const all = await tl(page, (el) => el.__gfTimeline.events.filter((e) => e.rule).map((e) => e.rule.path));
  for (const p of all) expect(isPage(BASE + p), p).toBe(true);
});

test('the legend filters kinds, and the filter is kept in the address', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const kinds = await tl(page, (el) => el.__gfTimeline.chart.getOption().legend[0].data.map((d) => d.name));
  expect(kinds.length).toBeGreaterThan(1);
  await tl(page, (el, k) => el.__gfTimeline.chart.dispatchAction({ type: 'legendToggleSelect', name: k }), kinds[0]);
  await expect.poll(() => new URL(page.url()).searchParams.get('tlhide')).toBe(kinds[0]);
  await page.reload();
  await ready(page);
  expect(await tl(page, (el) => el.__gfTimeline.chart.getOption().legend[0].selected)).toEqual({ [kinds[0]]: false });
  await tl(page, (el, k) => el.__gfTimeline.chart.dispatchAction({ type: 'legendToggleSelect', name: k }), kinds[0]);
  await expect.poll(() => new URL(page.url()).searchParams.get('tlhide')).toBeNull();
});

test('the keyboard drives it: arrows, Home and End choose a step; a key with Ctrl stays the browser\'s', async ({ page }) => {
  await timeline(page, ARCHIVE.en, '&step=4');
  await expect.poll(() => tl(page, (el) => el.__gfTimeline.now)).toBe(4);
  await page.locator('[data-tl-canvas]').focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(() => step(page)).toBe(5);
  await page.keyboard.press('ArrowLeft');
  await expect.poll(() => step(page)).toBe(4);
  await page.keyboard.press('End');
  const last = await tl(page, (el) => el.__gfTimeline.events.at(-1).n);
  await expect.poll(() => step(page)).toBe(last);
  await page.keyboard.press('ArrowRight');
  await expect.poll(() => step(page)).toBe(last);
  await page.keyboard.press('Home');
  await expect.poll(() => step(page)).toBe(1);
  await page.keyboard.press('Control+End');
  await page.keyboard.press('x');
  expect(await step(page)).toBe(1);
  await expect(page.locator('[data-tl-canvas]')).toHaveAttribute('aria-describedby', /-keys$/);
});

test('an arrow on the timeline moves one step even while the player beside it is in sight', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 4000 });
  await timeline(page, ARCHIVE.en, '&step=4');
  await expect.poll(() => step(page)).toBe(4);
  const canvas = page.locator('[data-tl-canvas]');
  await canvas.focus();
  const sight = await page.evaluate(() => {
    const box = document.querySelector('[data-scenario-views]').getBoundingClientRect();
    return box.bottom > 0 && box.top < innerHeight;
  });
  expect(sight, 'the player is in sight, so its own arrows listen').toBe(true);
  await page.keyboard.press('ArrowRight');
  await expect.poll(() => step(page)).toBe(5);
  await page.keyboard.press('ArrowLeft');
  await expect.poll(() => step(page)).toBe(4);
});

test('reduced motion draws without animation', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await timeline(page, ARCHIVE.en);
  expect(await tl(page, (el) => el.__gfTimeline.chart.getOption().animation)).toBe(false);
});

for (const url of HOW) {
  test(`how it works: the reference run is the chart, beside its list: ${url}`, async ({ page }) => {
    await page.goto(BASE + url);
    await page.locator('[data-how-timeline]').scrollIntoViewIfNeeded();
    await ready(page);
    expect(await marks(page)).toBe(await page.locator('[data-reference] [data-step]').count());
  });
}

for (const [font, url] of [['own', HOW[0]], ['own', HOW[1]], ['wide', HOW[0]], ['wide', HOW[1]]]) {
  for (const width of [390, 1280]) {
    test(`every lane's name is whole and stands clear of the marks at ${width} px, ${font} font: ${url}`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + url);
      // A reader without the site's font gets a wider one, as the hosted runner does.
      if (font === 'wide') await page.evaluate(() => document.documentElement.style.setProperty('--font-sans', "Verdana, 'DejaVu Sans', sans-serif"));
      await page.locator('[data-how-timeline]').scrollIntoViewIfNeeded();
      await ready(page);
      const { names, seen, cut, under } = await tl(page, (el) => {
        const { chart: c } = el.__gfTimeline;
        const o = c.getOption();
        const box = el.querySelector('[data-tl-canvas]').getBoundingClientRect();
        // The edge of the leftmost mark: its centre less half its size.
        const edge = box.left + Math.min(...o.series.flatMap((x, seriesIndex) => x.data
          .map((d) => c.convertToPixel({ seriesIndex }, d.value)[0] - d.symbolSize[0] / 2)));
        const at = [...el.querySelectorAll('[data-tl-canvas] svg text')].filter((x) => o.yAxis[0].data.includes(x.textContent))
          .map((x) => [x.textContent, x.getBoundingClientRect()]);
        return {
          names: o.yAxis[0].data, seen: at.map(([n]) => n),
          cut: at.filter(([, r]) => r.left < box.left).map(([n]) => n),
          under: at.filter(([, r]) => r.right > edge).map(([n]) => n),
        };
      });
      expect([...seen].sort(), 'no name is shortened').toEqual([...names].sort());
      expect(cut, 'names cut at the edge').toEqual([]);
      expect(under, 'names under a mark').toEqual([]);
    });
  }
}

/** What the chart draws, read from its SVG: each mark with its label, and the labels of the axis. */
const drawing = (page) => tl(page, (el) => {
  const c = el.__gfTimeline.chart;
  c.getZr().flush(); // what was just painted, not the frame before
  const canvas = el.querySelector('[data-tl-canvas]');
  const box = (x) => { const r = x.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }; };
  const texts = [...canvas.querySelectorAll('svg text')].map((t) => ({ said: t.textContent, ...box(t) }));
  const paths = [...canvas.querySelectorAll('svg path')].map((p) => ({ p, ...box(p) })).filter((p) => p.right - p.left >= 20 && p.bottom - p.top >= 20 && p.bottom - p.top < 40);
  const marks = c.getOption().series.flatMap((s) => s.data).map((d) => {
    const label = el.__gfTimeline.numbers(d.ids);
    const at = texts.filter((t) => t.said === label);
    // The mark is the shape whose middle is the label's.
    const found = at.flatMap((t) => paths.filter((p) => Math.abs(p.x - t.x) < 2 && Math.abs(p.y - t.y) < 3).map((m) => ({ t, m })))[0];
    if (!found) return { label };
    const { t, m } = found;
    // The label's middle line from end to end, inside the shape as it is drawn.
    const into = m.p.getScreenCTM().inverse();
    const inside = [t.left, t.right].every((x) => m.p.isPointInFill(new DOMPoint(x, t.y).matrixTransform(into)));
    return { label, text: t, solid: Number(getComputedStyle(m.p).fillOpacity) === 1 && Number(getComputedStyle(m.p).opacity) === 1, mark: { left: m.left, right: m.right, top: m.top, bottom: m.bottom }, inside };
  });
  const DAY = 864e5;
  const ms = (s) => [['d', DAY], ['h', DAY / 24], ['m', DAY / 1440]].reduce((n, [u, k]) => n + Number(s.match(new RegExp(`(\\d+)${u}`))?.[1] ?? 0) * k, 0);
  // The labels of the axis stand in the strip under the last lane and above the slider.
  const r = canvas.getBoundingClientRect();
  const axis = texts.filter((t) => t.said && t.y > r.bottom - 84 && t.y < r.bottom - 40)
    .map((t) => ({ ...t, off: Math.abs(t.x - r.left - c.convertToPixel({ xAxisIndex: 0 }, ms(t.said))) }));
  return { canvas: box(canvas), marks, axis };
});
const SINCE = /^\+(\d+d)?(\d+h)?(\d+m)?$/;
const readable = (axis) => {
  expect(axis.length, 'labels of the axis').toBeGreaterThanOrEqual(3);
  expect(axis.filter((t) => !SINCE.test(t.said)).map((t) => t.said), 'labels that are not a time since the start').toEqual([]);
  expect(axis.filter((t) => t.off > 2).map((t) => t.said), 'labels away from their time').toEqual([]);
  const sorted = axis.toSorted((a, b) => a.left - b.left);
  expect(sorted.slice(1).filter((t, i) => t.left < sorted[i].right + 4).map((t) => t.said), 'labels that touch').toEqual([]);
};

for (const [font, url] of [['own', HOW[0]], ['own', HOW[1]], ['wide', HOW[0]], ['wide', HOW[1]]]) {
  for (const width of [390, 1280]) {
    test(`a mark holds its whole label and touches no other, and the axis says the time since the start at ${width} px, ${font} font: ${url}`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + url);
      if (font === 'wide') await page.evaluate(() => document.documentElement.style.setProperty('--font-sans', "Verdana, 'DejaVu Sans', sans-serif"));
      await page.locator('[data-how-timeline]').scrollIntoViewIfNeeded();
      await ready(page);
      const look = async () => {
        const { canvas, marks, axis } = await drawing(page);
        expect(marks.some((m) => m.label.length > 2), 'a mark of several steps').toBe(true);
        expect(marks.filter((m) => !m.mark).map((m) => m.label), 'labels without a mark').toEqual([]);
        expect(marks.filter((m) => m.text.left < m.mark.left + 2 || m.text.right > m.mark.right - 2 || !m.inside).map((m) => m.label), 'labels over the border of their mark').toEqual([]);
        expect(marks.filter((m) => !m.solid).map((m) => m.label), 'marks one sees through').toEqual([]);
        expect(marks.filter((m) => m.mark.left < canvas.left || m.mark.right > canvas.right).map((m) => m.label), 'marks cut at the edge').toEqual([]);
        const touch = marks.flatMap((a, i) => marks.slice(i + 1).filter((b) => a.mark.left < b.mark.right && b.mark.left < a.mark.right
          && a.mark.top < b.mark.bottom && b.mark.top < a.mark.bottom).map((b) => `${a.label} and ${b.label}`));
        expect(touch, 'marks over each other').toEqual([]);
        readable(axis);
      };
      await look();
      // The marked step has a bigger mark; the last one stands at the edge.
      await tl(page, (el) => void el.__gfTimeline.mark(el.__gfTimeline.events.at(-1).n));
      await look();
    });
  }
}

test('the axis says hours and minutes of a short run, days of a long one, and the time in a zoomed window', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const e = (n, hours) => ({ n, at: new Date(Date.UTC(2027, 0, 1) + hours * 3600e3).toISOString(), node_kind: 'lane', kind: 'accepted', kind_label: 'A', label: `step ${n}`, offset: '' });
  const said = async (hours) => {
    await tl(page, (el, list) => void el.__gfTimeline.show(list), [e(1, 0), e(2, hours)]);
    const { axis } = await drawing(page);
    readable(axis);
    return axis.map((t) => t.said);
  };
  expect((await said(1)).some((t) => /^\+\d+m$/.test(t))).toBe(true);
  expect((await said(30)).some((t) => /h/.test(t))).toBe(true);
  expect((await said(24 * 2000)).every((t) => /^\+(0m|\d+d)$/.test(t))).toBe(true);
  await said(24 * 11);
  await tl(page, (el) => void el.__gfTimeline.zoom(0.3));
  const { axis } = await drawing(page);
  readable(axis);
  expect(axis.map((t) => t.said)).not.toContain('+0m');
  // The slider says the same while it is dragged.
  expect(await tl(page, (el) => el.__gfTimeline.chart.getOption().dataZoom[1].labelFormatter(90 * 60e3))).toBe('+1h30m');
});

test('the chart follows and moves only the player of its own run', async ({ page }) => {
  const other = 'channel-outage';
  await page.goto(`${BASE}en/how-it-works/?step=3`);
  await page.locator('[data-how-timeline]').scrollIntoViewIfNeeded();
  await ready(page);
  const player = (fn) => page.locator('[data-cases]').evaluate(fn);
  const at = () => player((el) => { const p = window.Alpine.$data(el); return [p.id, p.step]; });
  const now = () => tl(page, (el) => el.__gfTimeline.now);
  // The page opens on the reference run, the run of the chart: the two go together both ways.
  await expect.poll(now).toBe(3);
  const [reference] = await at();
  expect(reference).not.toBe(other);
  await tl(page, (el) => el.__gfTimeline.choose(5) && undefined);
  await expect.poll(at).toEqual([reference, 5]);
  // Another situation: its step 3 is another moment, so the chart marks nothing of it.
  await page.locator('[data-cases]').evaluate((el, id) => window.Alpine.$data(el).choose(id, 3), other);
  await expect.poll(at).toEqual([other, 3]);
  await expect.poll(now).toBe(0);
  await expect(page.locator('[data-tl-chosen] p')).toBeHidden();
  // And a step chosen on the chart is said there, and leaves that situation where it is.
  await tl(page, (el) => el.__gfTimeline.choose(4) && undefined);
  expect(await now()).toBe(4);
  const said = await tl(page, (el) => el.__gfTimeline.events[3].label);
  await expect(page.locator('[data-tl-chosen] p')).toContainText(said);
  expect(await at()).toEqual([other, 3]);
});

test('the marked step is said in words, with a link to the rule that decided it', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const events = await tl(page, (el) => el.__gfTimeline.events.map((e) => ({ n: e.n, label: e.label, rule: e.rule?.path })));
  const ruled = events.find((e) => e.rule);
  await tl(page, (el, n) => el.__gfTimeline.choose(n) && undefined, ruled.n);
  await expect(page.locator('[data-tl-chosen] p')).toContainText(`${ruled.n}. ${ruled.label}`);
  expect(isPage(new URL(await page.locator('[data-tl-reason]').getAttribute('href'), page.url()).href)).toBe(true);
  await tl(page, (el) => el.__gfTimeline.show([{ n: 1, at: '2027-01-01T00:00:00Z', node_kind: 'a', kind: 'b', kind_label: 'B', label: 'no rule', offset: '+0' }]).mark(1) && undefined);
  await expect(page.locator('[data-tl-chosen] p')).toContainText('1. no rule');
  await expect(page.locator('[data-tl-reason]')).toBeHidden();
});

test('every colour the chart draws is one the browser knows', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const fills = await tl(page, (el) => [...new Set([...el.querySelectorAll('svg [fill]')].map((x) => x.getAttribute('fill')))]);
  expect(fills.length).toBeGreaterThan(2);
  expect(await page.evaluate((l) => l.filter((c) => c !== 'none' && !c.startsWith('url(') && !CSS.supports('color', c)), fills)).toEqual([]);
});

test('the chart keeps its state to itself: the player around it still runs the engine', async ({ page }) => {
  await timeline(page, ARCHIVE.en);
  const own = await tl(page, (el) => {
    const outer = window.Alpine.$data(el.parentElement.closest('[x-data]'));
    return { run: typeof outer.run, leaked: ['f', 'kinds', 'param', 'names', 'chart', 'window', 'hidden', 'regroup'].filter((k) => k in outer) };
  });
  expect(own).toEqual({ run: 'function', leaked: [] });
});

test('a lesson of the academy proves its point on the chart of its run', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(`${BASE}en/academy/plan-ahead/`);
  // The proof stands in the right answer: it is drawn when the reader opens it, not before.
  await page.locator('[data-academy-choice=right] summary').click();
  const fig = page.locator(chart).first();
  await fig.scrollIntoViewIfNeeded();
  await ready(page);
  expect(await marks(page)).toBeGreaterThan(3);
});

// The benchmark. Budgets measured on 2026-12-19 on an M-series Mac (ready 120-250 ms, 2,000
// events painted in 60-110 ms) with room for a loaded CI runner; the numbers go to the report.
const READY_MS = 3000;
const PAINT_2000_MS = 1500;
test('benchmark: ready soon after it is opened, and 2,000 events paint within budget', async ({ page }, info) => {
  await page.goto(`${BASE}${ARCHIVE.en}`);
  await page.waitForLoadState('networkidle');
  const t0 = Date.now();
  await page.locator('[data-tab="timeline"]').click();
  await ready(page);
  const readyMs = Date.now() - t0;
  const paintMs = await tl(page, (el) => {
    const t = el.__gfTimeline;
    const kinds = ['accepted', 'rejected', 'intent', 'request', 'policy'];
    const list = Array.from({ length: 2000 }, (_, i) => ({
      n: i + 1, at: new Date(Date.UTC(2027, 0, 1) + i * 3600e3).toISOString(), node_kind: `lane-${i % 8}`,
      kind: kinds[i % kinds.length], kind_label: 'k', label: `event ${i + 1}`, offset: `+${i}h`,
    }));
    const s = performance.now();
    t.show(list).mark(1000);
    t.chart.getZr().refreshImmediately();
    return performance.now() - s;
  });
  info.annotations.push({ type: 'benchmark', description: JSON.stringify({ readyMs, paintMs: Math.round(paintMs) }) });
  console.log(`timeline benchmark: ready ${readyMs} ms, 2000 events ${Math.round(paintMs)} ms`);
  expect(readyMs).toBeLessThan(READY_MS);
  expect(paintMs).toBeLessThan(PAINT_2000_MS);
});

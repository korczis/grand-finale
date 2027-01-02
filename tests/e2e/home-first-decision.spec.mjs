// The home page is built around a visitor's first decision (I0432, an external review of
// 2026-12-19 and the owner's decision of the same day, ADR 0022): the hero plays one prepared run;
// the demonstration shows the same plan ending three ways; how it works comes before the catalogue
// of stories; three needs start a visitor and narrow the catalogue; the next step is a pilot asked
// for on GitHub, and the page collects nothing. Every count and target here is read from the
// registry or the built page, never typed.
// @covers home
import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';
import { BASE, ROOT, expect, test } from './fixtures.mjs';

const SITE = parse(fs.readFileSync(path.join(ROOT, 'registry/site.toml'), 'utf8'));
const CASES = parse(fs.readFileSync(path.join(ROOT, 'registry/use_cases.toml'), 'utf8')).use_case;
const AUDIENCES = parse(fs.readFileSync(path.join(ROOT, 'registry/audiences.toml'), 'utf8')).audience;
const SIM = { cs: 'simulace', en: 'en/simulate' };
const simOf = (id, lang) => {
  const u = CASES.find((c) => c.id === id);
  return `${SIM[lang]}/${lang === 'cs' ? u.slug_cs : u.slug_en}/`;
};
// The sections in the order of the first decision, the details last.
const ORDER = ['demo', 'how', 'needs', 'control', 'trust', 'pilot', 'stories'];

for (const [lang, home] of [['cs', ''], ['en', 'en/']]) {
  test(`the ${lang} home page leads from the demonstration to the details, in that order`, async ({ page }) => {
    await page.goto(BASE + home);
    const tops = await page.evaluate((ids) => ids.map((id) => {
      const el = document.getElementById(id);
      return el ? el.getBoundingClientRect().top + scrollY : null;
    }), ORDER);
    expect(tops.every((t) => t !== null), ORDER.join()).toBe(true);
    expect([...tops].sort((a, b) => a - b)).toEqual(tops);
    // The first story card comes after how it works, the needs and the next step.
    const persona = await page.locator('[data-persona]').first().evaluate((el) => el.getBoundingClientRect().top + scrollY);
    expect(persona).toBeGreaterThan(tops[ORDER.indexOf('pilot')]);
    // Every link of the page's own navigation has its section.
    const jumps = await page.locator('[data-home-jump] a').evaluateAll((as) => as.map((a) => a.getAttribute('href')));
    expect(jumps.length).toBeGreaterThanOrEqual(4);
    for (const j of jumps) await expect(page.locator(j)).toHaveCount(1);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the ${lang} hero plays the prepared run, and its second button leads to the needs`, async ({ page }) => {
    await page.goto(BASE + home);
    const play = page.locator('[data-hero-actions] [data-hero-play]');
    await expect(play).toLinkTo(`${BASE}${simOf(SITE.demo.play, lang)}?play=1`);
    const choose = page.locator('[data-hero-actions] [data-hero-choose]');
    await expect(choose).toLinkTo(`${BASE}${home}#needs`);
    await choose.click();
    await expect(page.locator('#needs')).toBeInViewport();
    await play.click();
    await expect(page).toHaveURL(new RegExp(simOf(SITE.demo.play, lang)));
    // The run plays: the step in the address moves on by itself. The request to play was taken once.
    const step = () => Number(new URL(page.url()).searchParams.get('step') || 1);
    await expect.poll(step, { timeout: 10000 }).toBeGreaterThan(1);
    expect(new URL(page.url()).searchParams.get('play')).toBeNull();
    // Reloaded, the run stands where it was left; asked not to play, it does not.
    const playing = () => page.locator('[data-story]').evaluate((el) => window.Alpine.$data(el).playing);
    await page.reload();
    await expect.poll(playing).toBe(false);
    await page.goto(`${BASE}${simOf(SITE.demo.play, lang)}?play=0`);
    await expect.poll(() => new URL(page.url()).searchParams.get('play')).toBeNull();
    expect(await playing()).toBe(false);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the ${lang} demonstration shows one plan ending three ways, the choice kept in the address`, async ({ page }) => {
    await page.goto(BASE + home);
    const demo = page.locator('[data-demo]');
    const ids = SITE.demo.variant.map((v) => v.use_case);
    await expect(demo.locator('[data-demo-choice]')).toHaveCount(ids.length);
    await expect(demo.locator('[data-demo-variant]:visible')).toHaveCount(1);
    await expect(demo.locator(`[data-demo-variant="${SITE.demo.play}"]`)).toBeVisible();
    await expect(demo.locator('[data-demo-note]')).toBeVisible();
    // The runs play one plan, the one the full simulation plays.
    const plans = new Set();
    for (const id of ids) {
      const u = CASES.find((c) => c.id === id);
      plans.add(JSON.parse(fs.readFileSync(path.join(ROOT, `site/static/sim/${u.scenario}.json`), 'utf8')).plan.id);
      const v = demo.locator(`[data-demo-variant="${id}"]`);
      await expect(v.locator('[data-demo-play]')).toLinkTo(`${BASE}${simOf(id, lang)}?play=1`);
      await expect(v).toContainText(u[lang].outcome);
    }
    expect(plans.size).toBe(1);
    // A choice shows its run and is kept in the address; the arrows move as in a tab list.
    const other = ids.find((id) => id !== SITE.demo.play);
    await demo.locator(`[data-demo-choice="${other}"]`).click();
    await expect(demo.locator(`[data-demo-variant="${other}"]`)).toBeVisible();
    await expect(demo.locator(`[data-demo-choice="${other}"]`)).toHaveAttribute('aria-selected', 'true');
    await expect(demo.locator('[data-demo-variant]:visible')).toHaveCount(1);
    expect(new URL(page.url()).searchParams.get('run')).toBe(other);
    await page.reload();
    await expect(demo.locator(`[data-demo-variant="${other}"]`)).toBeVisible();
    const at = ids.indexOf(other);
    await demo.locator(`[data-demo-choice="${other}"]`).focus();
    await page.keyboard.press('ArrowDown');
    const next = ids[(at + 1) % ids.length];
    await expect(demo.locator(`[data-demo-choice="${next}"]`)).toBeFocused();
    await expect(demo.locator(`[data-demo-variant="${next}"]`)).toBeVisible();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('Tab');
    await expect(demo.locator(`[data-demo-variant="${other}"]`)).toBeVisible();
    // Another key moves nothing; the prepared run leaves the address clean.
    await demo.locator(`[data-demo-choice="${other}"]`).focus();
    await page.keyboard.press('Home');
    await expect(demo.locator(`[data-demo-variant="${other}"]`)).toBeVisible();
    await demo.locator(`[data-demo-choice="${SITE.demo.play}"]`).click();
    expect(new URL(page.url()).searchParams.get('run')).toBeNull();
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the ${lang} control cards play their run, and the page counts its runs and needs itself`, async ({ page }) => {
    await page.goto(BASE + home);
    for (const id of SITE.control.use_cases) {
      await expect(page.locator(`[data-control-run="${id}"] [data-control-play]`)).toLinkTo(`${BASE}${simOf(id, lang)}?play=1`);
    }
    // The registry holds the noun in its forms, never the number; the page says the number there is.
    const words = { cs: ['jeden', 'dva', 'tři', 'čtyři', 'pět', 'šest'], en: ['one', 'two', 'three', 'four', 'five', 'six'] }[lang];
    expect(SITE.home[lang].demo_title).toMatch(/\{n:/);
    expect(SITE.home[lang].needs_lead).toMatch(/\{N:/);
    await expect(page.locator('#demo-h')).toContainText(`${words[SITE.demo.variant.length - 1]} `);
    const lead = await page.locator('#needs .gf-section-lead').innerText();
    expect(lead.toLowerCase().startsWith(`${words[SITE.need.length - 1]} `), lead).toBe(true);
    await expect(page.locator('main')).not.toContainText(/\{n:/i);
  });

  test(`the ${lang} home page starts from three needs that hold every story once`, async ({ page }) => {
    await page.goto(BASE + home);
    const needs = page.locator('[data-needs] > [data-need-entry]');
    await expect(needs).toHaveCount(SITE.need.length);
    const seen = [];
    for (const n of SITE.need) {
      const entry = page.locator(`[data-need-entry="${n.id}"]`);
      await expect(entry.locator('h3')).toHaveText(n[lang].title);
      const people = await entry.locator('[data-need-person]').evaluateAll((as) => as.map((a) => a.dataset.needPerson));
      expect(people).toEqual(n.audiences);
      seen.push(...people);
    }
    expect(seen.sort()).toEqual(AUDIENCES.map((a) => a.id).sort());
    // A need narrows the catalogue to its stories, brings it on the screen and keeps it in the address.
    const [first] = SITE.need;
    await page.locator(`[data-need-entry="${first.id}"] [data-need-show]`).click();
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(first.audiences.length);
    for (const a of first.audiences) await expect(page.locator(`#stories [data-persona="${a}"]`)).toBeVisible();
    expect(new URL(page.url()).searchParams.get('need')).toBe(first.id);
    await expect(page.locator(`[data-need-chip="${first.id}"]`)).toHaveAttribute('aria-pressed', 'true');
    await page.reload();
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(first.audiences.length);
    // The chip again, or "all", shows every story; the heading of a need narrows as its button does.
    await page.locator(`[data-need-chip="${first.id}"]`).click();
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(AUDIENCES.length);
    expect(new URL(page.url()).searchParams.get('need')).toBeNull();
    const last = SITE.need.at(-1);
    await page.locator(`[data-need-entry="${last.id}"] [data-need-link]`).click();
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(last.audiences.length);
    await page.locator('[data-need-chip=""]').click();
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(AUDIENCES.length);
    // A need and an outcome narrow together.
    await page.locator(`[data-need-chip="${first.id}"]`).click();
    const chip = page.locator('[data-outcome-filter] button[data-outcome]:not([data-outcome=""])').first();
    const state = await chip.getAttribute('data-outcome');
    await chip.click();
    const both = await page.locator('#stories [data-persona]').evaluateAll((all, [need, st]) => all
      .filter((p) => p.dataset.need === need && p.querySelector(`[data-run-state="${st}"]`)).length, [first.id, state]);
    await expect(page.locator('#stories [data-persona]:visible')).toHaveCount(both);
    expect(page.consoleErrors).toEqual([]);
  });

  test(`the ${lang} next step is a pilot asked for on GitHub, and the page collects nothing`, async ({ page }) => {
    await page.goto(BASE + home);
    const form = SITE.pilot[lang].form;
    const request = page.locator('[data-pilot] [data-pilot-request]');
    await expect(request).toHaveAttribute('href', `${SITE.repo}/issues/new?template=${form}`);
    await expect(page.locator('[data-pilot] h2 a')).toHaveAttribute('href', `${SITE.repo}/issues/new?template=${form}`);
    await expect(page.locator('[data-pilot]')).toContainText(SITE.home[lang].pilot_text);
    // The form exists and offers the needs the page starts from.
    const yml = fs.readFileSync(path.join(ROOT, '.github/ISSUE_TEMPLATE', form), 'utf8');
    for (const n of SITE.need) expect(yml).toContain(JSON.stringify(n[lang].title));
    expect(yml).not.toMatch(/e-?mail\s*address|type:\s*input/i);
    // No form, no field and no e-mail anywhere on the page.
    await expect(page.locator('form, input[type=email], textarea, main input, main select')).toHaveCount(0);
    await expect(page.locator('a[href^="mailto:"]')).toHaveCount(0);
    expect(await page.evaluate(() => document.cookie)).toBe('');
    expect(page.consoleErrors).toEqual([]);
  });

  for (const width of [320, 390, 768, 1440]) {
    test(`the ${lang} first decision fits ${width} px, light and dark, with controls a finger hits`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(BASE + home);
      for (const dark of [false, true]) {
        await page.evaluate((d) => document.documentElement.classList.toggle('dark', d), dark);
        expect(await page.evaluate(() => document.documentElement.scrollWidth), `${width} px dark=${dark}`).toBeLessThanOrEqual(width);
      }
      const small = await page.locator('[data-demo] button, [data-demo] a, [data-needs] a, [data-home-jump] a, [data-pilot] a, [data-need-filter] button')
        .evaluateAll((all) => all.filter((e) => e.offsetParent).map((e) => [e.textContent.trim().slice(0, 30), Math.round(e.getBoundingClientRect().height)])
          .filter(([, h]) => h < 44));
      expect(small).toEqual([]);
      expect(await page.evaluate(() => parseFloat(getComputedStyle(document.body).fontSize))).toBeGreaterThanOrEqual(16);
      expect(page.consoleErrors).toEqual([]);
    });
  }
}

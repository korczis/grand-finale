// One path with keys the browser makes (I0097): every signature is made by WebCrypto and verified
// by the Rust engine; a forged one is refused; the command line reaches the same trace from the
// downloaded files; and nothing leaves the page but the host's analytics, which carry none of it
// (I0495).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { BASE, ROOT, expect, hostAnalytics, reportsNaming, test } from './fixtures.mjs';

const own = (page, name) => page.locator(`[data-own="${name}"]`);
const stage = (page, s) => expect(page.locator('[data-own-keys]')).toHaveAttribute('data-stage', s);
const friend = (page, id) => page.locator(`[data-friend="${id}"]`);

async function begin(page, lang = 'en') {
  await page.goto(`${BASE}${lang === 'en' ? 'en/simulate/own-keys/' : 'simulace/vlastni-klice/'}`);
  await own(page, 'start').click();
  await stage(page, 'window');
}

async function silentFriends(page) {
  await own(page, 'silence').click();
  await stage(page, 'attestation');
  // The graph stands at the step the plan waits for, not at the one it has just finished.
  const graph = page.locator('[data-own-keys] [data-graph]');
  await graph.scrollIntoViewIfNeeded();
  await expect(graph).toHaveAttribute('data-traced', /\d+/);
  await expect.poll(() => graph.locator('[x-ref=canvas]').evaluate((el) => el.__gf.cy.nodes('.now').map((n) => n.id()))).toEqual(['friends']);
  for (const id of ['friend.eva', 'friend.filip']) {
    await friend(page, id).locator('[data-own="no-contact"]').click();
    await expect(friend(page, id).locator('[data-heard]')).toHaveAttribute('data-heard', 'accepted');
  }
  await own(page, 'collect').click();
}

async function download(page, name, file) {
  const [d] = await Promise.all([page.waitForEvent('download'), own(page, name).click()]);
  await d.saveAs(file(d.suggestedFilename()));
  return file(d.suggestedFilename());
}

for (const lang of ['cs', 'en']) {
  test(`a handover signed with the browser's own keys is the same on the command line (${lang})`, async ({ page }, info) => {
    const sent = [];
    const reports = [];
    page.on('request', (r) => {
      const host = hostAnalytics(r.method(), r.url(), new URL(BASE).origin);
      if (host === 'report') reports.push(r.postData() ?? '');
      else if (!host && (r.method() !== 'GET' || !r.url().startsWith(new URL(BASE).origin))) sent.push(`${r.method()} ${r.url()}`);
    });
    await begin(page, lang);
    await silentFriends(page);
    await stage(page, 'round');
    await own(page, 'agree').click();
    await stage(page, 'hold');
    await own(page, 'let-pass').click();
    await stage(page, 'effected');
    await expect(own(page, 'record')).toContainText('effect.simulated_release');
    // The graph shows the path the engine took.
    const figure = page.locator('[data-own-keys] [data-graph]');
    await figure.scrollIntoViewIfNeeded();
    await expect(figure).toHaveAttribute('data-traced', /\d+/);

    const plan = await download(page, 'save-plan', (n) => info.outputPath(n));
    const log = await download(page, 'save-log', (n) => info.outputPath(n));
    const entries = fs.readFileSync(log, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
    expect(entries.filter((e) => e.source === 'browser').map((e) => e.evidence.type)).toEqual(['attestation', 'attestation', 'ack', 'ack', 'ack']);
    // No key of the plan is a published test key, and no private key is in the files.
    const test = JSON.parse(fs.readFileSync(`${ROOT}/fixtures/plans/maintainer-founder.plan.json`, 'utf8'));
    const keys = JSON.parse(fs.readFileSync(plan, 'utf8')).verifiers.map((v) => v.public_key);
    expect(new Set(keys).size).toBe(test.verifiers.length);
    expect(keys.filter((k) => test.verifiers.some((v) => v.public_key === k))).toEqual([]);
    expect(await page.evaluate(() => Object.values(window.Alpine.$data(document.querySelector('[data-own-keys]')).keys).some((k) => k.privateKey?.extractable))).toBe(false);

    const [, command, planFile, logFile, now] = (await own(page, 'cli').textContent()).split(' ');
    expect([command, planFile, logFile]).toEqual(['evaluate', 'maintainer-founder.plan.json', 'evidence.jsonl']);
    const cli = JSON.parse(execFileSync(process.env.GF_CLI || 'target/debug/grand-finale', ['evaluate', plan, log, now], { cwd: ROOT, encoding: 'utf8' }));
    expect(cli.status.state).toBe('effected');
    await expect(own(page, 'digest')).toHaveText(cli.trace_digest);
    expect(sent, 'nothing is sent anywhere but the host\'s analytics').toEqual([]);
    expect(reportsNaming(reports, [cli.trace_digest, ...keys]), 'the analytics carry nothing the reader made').toEqual([]);
    expect(page.consoleErrors).toEqual([]);
  });
}

test('a signed confirmation, a friend in contact and a signed stand-down each stop the handover', async ({ page }) => {
  await begin(page);
  await own(page, 'confirm').click();
  await stage(page, 'confirmed');

  await own(page, 'start').click();
  await stage(page, 'window');
  await own(page, 'silence').click();
  await friend(page, 'friend.gita').locator('[data-own="contact"]').click();
  await stage(page, 'confirmed');

  await own(page, 'start').click();
  await stage(page, 'window');
  await silentFriends(page);
  await own(page, 'agree').click();
  await stage(page, 'hold');
  await own(page, 'stand-down').click();
  await stage(page, 'cancelled');
  await expect(own(page, 'record')).not.toContainText('effect.simulated_release');
  expect(page.consoleErrors).toEqual([]);
});

test('a forged signature is refused and does not count', async ({ page }) => {
  await begin(page);
  await own(page, 'silence').click();
  const eva = friend(page, 'friend.eva');
  await eva.locator('[data-own="forge"]').click();
  await expect(eva.locator('[data-heard]')).toHaveAttribute('data-heard', 'rejected');
  await expect(eva).toContainText('evidence.rejected.signature_mismatch');
  await friend(page, 'friend.filip').locator('[data-own="no-contact"]').click();
  await expect(friend(page, 'friend.filip').locator('[data-heard]')).toHaveAttribute('data-heard', 'accepted');
  // A forgery in the name of a friend who did sign takes nothing from that signature.
  const filip = friend(page, 'friend.filip');
  await filip.locator('[data-own="forge"]').click();
  await expect(filip.locator('[data-heard]')).toHaveAttribute('data-heard', 'kept');
  await expect(filip).toContainText('The earlier signature stands');
  await own(page, 'collect').click();
  await stage(page, 'paused');
  await expect(own(page, 'says')).toContainText('not enough evidence');
  await expect(own(page, 'record')).not.toContainText('effect.simulated_release');
});

test('a friend who answers twice counts once, and one who changes the answer does not count', async ({ page }) => {
  await begin(page);
  await own(page, 'silence').click();
  const heard = (id) => friend(page, id).locator('[data-heard]');
  await friend(page, 'friend.eva').locator('[data-own="no-contact"]').click();
  await expect(heard('friend.eva')).toHaveAttribute('data-heard', 'accepted');
  await friend(page, 'friend.eva').locator('[data-own="no-contact"]').click();
  await expect(heard('friend.eva')).toHaveAttribute('data-heard', 'ignored');
  await expect(heard('friend.eva')).toContainText('it counts once');
  // The signature is valid and the page does not say otherwise; repeating either answer repairs nothing.
  for (const answer of ['contact', 'no-contact']) {
    await friend(page, 'friend.eva').locator(`[data-own="${answer}"]`).click();
    await expect(heard('friend.eva')).toHaveAttribute('data-heard', 'conflicting');
  }
  await expect(heard('friend.eva').locator('span:visible')).toHaveText(['The answers contradict each other; none counts.']);
  // Enough of the others agree, so the reason said is the contradiction, not a lack of evidence.
  for (const id of ['friend.filip', 'friend.gita']) {
    await friend(page, id).locator('[data-own="no-contact"]').click();
    await expect(heard(id)).toHaveAttribute('data-heard', 'accepted');
  }
  await own(page, 'collect').click();
  await stage(page, 'conflict');
  await expect(own(page, 'says')).toContainText('signed two opposite answers');
  await expect(own(page, 'record')).toContainText('quorum.conflict');
});

test('a browser without Ed25519 and a failure are said, and the next try can succeed', async ({ page }) => {
  await page.addInitScript(() => {
    const make = SubtleCrypto.prototype.generateKey;
    window.refuse = true;
    SubtleCrypto.prototype.generateKey = function generateKey(...a) {
      return window.refuse ? Promise.reject(new DOMException('no', 'NotSupportedError')) : make.apply(this, a);
    };
  });
  await page.goto(`${BASE}en/simulate/own-keys/`);
  await own(page, 'start').click();
  await expect(own(page, 'unsupported')).toBeVisible();
  await page.evaluate(() => { window.refuse = false; });
  await page.route('**/sim/maintainer-handover.json', (r) => r.fulfill({ status: 503, body: '' }), { times: 1 });
  await own(page, 'start').click();
  await expect(own(page, 'error')).toContainText('HTTP 503');
  await own(page, 'start').click();
  await stage(page, 'window');
  // A key that fails while signing is said as well, and nothing is recorded.
  const now = await own(page, 'now').textContent();
  await page.evaluate(() => {
    const { sign } = SubtleCrypto.prototype;
    SubtleCrypto.prototype.sign = function once() {
      SubtleCrypto.prototype.sign = sign;
      return Promise.reject(new Error('the key is gone'));
    };
  });
  await own(page, 'confirm').click();
  await expect(own(page, 'error')).toContainText('the key is gone');
  await stage(page, 'window');
  await expect(own(page, 'now')).toHaveText(now);
  // The next signature works, and the failure is no longer claimed.
  await own(page, 'confirm').click();
  await stage(page, 'confirmed');
  await expect(own(page, 'error')).toHaveCount(0);
});

test('the simulations lead to it, and on a phone nothing reaches past the screen', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`${BASE}en/simulate/`);
  await page.locator('[data-own-link] a').click();
  await expect(page).toHaveURL(/\/en\/simulate\/own-keys\/$/);
  await own(page, 'start').click();
  await stage(page, 'window');
  await own(page, 'silence').click();
  await stage(page, 'attestation');
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBe(0);
});

// The host's analytics are recognised exactly (I0495): Cloudflare's beacon script and its report to
// the site's own /cdn-cgi/rum, on production only. Whatever only resembles them is still refused,
// and a report that names anything the reader made is caught.
import { expect, hostAnalytics, reportsNaming, test } from './fixtures.mjs';

const origin = 'https://ifever.dev';
const beacon = 'https://static.cloudflareinsights.com/beacon.min.js/vce701823e78c4301a35b7e07294d87301792088814092';

test('only Cloudflare\'s beacon and its report to the site are the host\'s analytics, and only on production', () => {
  const live = { live: true };
  expect(hostAnalytics('GET', beacon, origin, live)).toBe('script');
  expect(hostAnalytics('GET', 'https://static.cloudflareinsights.com/beacon.min.js', origin, live)).toBe('script');
  expect(hostAnalytics('POST', `${origin}/cdn-cgi/rum?`, origin, live)).toBe('report');
  for (const [method, url] of [
    ['GET', 'https://static.cloudflareinsights.com.example/beacon.min.js'],
    ['GET', 'http://static.cloudflareinsights.com/beacon.min.js'],
    ['GET', 'https://static.cloudflareinsights.com/beacon.min.js/../other.js'],
    ['GET', 'https://static.cloudflareinsights.com/other.js'],
    ['POST', beacon],
    ['GET', `${origin}/cdn-cgi/rum`],
    ['POST', `${origin}/cdn-cgi/rum/more`],
    ['POST', 'https://elsewhere.example/cdn-cgi/rum'],
  ]) expect(hostAnalytics(method, url, origin, live), `${method} ${url}`).toBeNull();
  expect(hostAnalytics('GET', beacon, origin, { live: false })).toBeNull();
  expect(hostAnalytics('POST', `${origin}/cdn-cgi/rum`, origin, { live: false })).toBeNull();
});

test('a report that names a digest or a key the reader made is caught, as it is or URL-encoded', () => {
  const made = ['sha256:5f2a', 'MCowBQYDK2VwAyEA+/k='];
  const clean = '{"pageloadId":"1","location":"https://ifever.dev/simulace/vlastni-klice/"}';
  expect(reportsNaming([clean], made)).toEqual([]);
  expect(reportsNaming(['{"x":"sha256:5f2a"}'], made)).toEqual(['{"x":"sha256:5f2a"}']);
  expect(reportsNaming([`k=${encodeURIComponent(made[1])}`], made)).toHaveLength(1);
  expect(reportsNaming([clean], ['', undefined])).toEqual([]);
});

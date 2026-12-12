const assert = require('node:assert/strict');
const path = require('node:path');
const { test } = require('node:test');
const { pathToFileURL } = require('node:url');
const { chromium } = require(process.env.SAPID_PLAYWRIGHT || 'playwright');

test('logo refresh is opt-in, visible-only and single-flight', async t => {
  const browser = await chromium.launch({ channel: process.env.SAPID_BROWSER_CHANNEL });
  t.after(() => browser.close());
  const page = await browser.newPage();
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 1000));
  const preview = pathToFileURL(path.resolve(__dirname, '../audit/logo/preview.html')).href;
  const reloads = [];
  page.on('request', request => {
    if (new URL(request.url()).searchParams.has('t')) reloads.push(request.url());
  });

  await page.goto(preview);
  await page.clock.runFor(60_000);
  assert.deepEqual(reloads, []);
  assert.deepEqual(await page.locator('.sizes img,.dark-row img').evaluateAll(images =>
    images.map(img => img.naturalWidth && img.width)), [16, 32, 64, 16, 32, 64]);

  await page.goto(preview + '?live=1');
  const setHidden = hidden => page.evaluate(value => {
    Object.defineProperty(document, 'hidden', { configurable: true, value });
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);
  await setHidden(true);
  await page.clock.runFor(12_000);
  assert.deepEqual(reloads, []);
  await setHidden(false);
  await setHidden(false);
  const svg = page.waitForRequest(/sapid-logo\.svg\?t=/);
  await page.clock.runFor(3000);
  await svg;
  assert.equal(reloads.filter(url => url.includes('variants.js')).length, 1);

  // Simulate a script still in flight while the tab is hidden and restored.
  await page.evaluate(() => {
    window.pending = 0;
    document.head.appendChild = () => { window.pending++; };
  });
  await page.clock.runFor(3000);
  await setHidden(true);
  await setHidden(false);
  await page.clock.runFor(9000);
  assert.equal(await page.evaluate(() => window.pending), 1);
});

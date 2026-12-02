const moduleName = process.env.PLAYWRIGHT_MODULE || 'playwright/test';
const playwright = require(moduleName);
const { chromium } = playwright;
const { expect } = playwright.expect ? playwright : require(`${moduleName}/test`);
const path = require('node:path');
const fs = require('node:fs/promises');

(async () => {
  const output = path.resolve(process.argv[3] || 'artifacts/markdown-editor/browser');
  await fs.mkdir(output, { recursive: true });
  const browser = await chromium.launch({ headless: true, ...(process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : {}) });
  const page = await browser.newPage({ viewport: { width: 1080, height: 900 } });
  const errors = [];
  page.on('pageerror', error => errors.push(String(error)));
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
  const checks = [];
  const check = async (name, run) => { await run(); checks.push(name); };
  try {
    await page.goto(process.argv[2] || 'http://127.0.0.1:8798');
    await page.waitForFunction(() => window.ready);
    await expect(page.getByRole('textbox', { name: 'Notes' })).toBeVisible();
    const input = page.locator('textarea.sapid-markdown-source');
    await check('CommonMark/GFM semantic preview', async () => {
      await expect(page.locator('.sapid-markdown-preview-pane table')).toHaveCount(1);
      await expect(page.locator('.sapid-markdown-preview-pane strong')).toHaveText('Markdown');
      await page.screenshot({ path: path.join(output, 'desktop.png'), fullPage: true });
    });
    await check('Mode changes preserve input identity and source', async () => {
      const source = await input.inputValue();
      await input.evaluate(element => { window.sourceNode = element; });
      for (const name of ['Preview', 'Source', 'Live preview']) {
        await page.getByRole('button', { name, exact: true }).click();
        await expect.poll(() => input.evaluate(element => element === window.sourceNode)).toBe(true);
        await expect(input).toHaveValue(source);
      }
    });
    await check('Source mode defers preview changes until the pane is visible', async () => {
      const pane = page.locator('.sapid-markdown-preview-pane');
      const original = await pane.textContent();
      await page.getByRole('button', { name: 'Source', exact: true }).click();
      await input.fill('# Intermediate');
      await input.fill('# Latest');
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      expect(await pane.textContent()).toBe(original);
      await page.getByRole('button', { name: 'Preview', exact: true }).click();
      await expect(pane.getByRole('heading', { name: 'Latest' })).toBeVisible();
      await page.getByRole('button', { name: 'Live preview', exact: true }).click();
      expect(await input.evaluate(element => element === window.sourceNode)).toBe(true);
    });
    await check('Real Unicode selection, toolbar and undo/redo', async () => {
      await input.fill('😀中文 and plain');
      await input.evaluate(element => { element.focus(); element.setSelectionRange(2, 4); });
      await page.getByRole('button', { name: 'Bold', exact: true }).click();
      await expect(input).toHaveValue('😀**中文** and plain');
      await expect.poll(() => input.evaluate(element => [element.selectionStart, element.selectionEnd])).toEqual([4, 6]);
      await page.getByRole('button', { name: 'Undo', exact: true }).click();
      await expect(input).toHaveValue('😀中文 and plain');
      await page.getByRole('button', { name: 'Redo', exact: true }).click();
      await expect(input).toHaveValue('😀**中文** and plain');
    });
    await check('Keyboard formatting and list continuation preserve fast input', async () => {
      await input.fill('word');
      await input.selectText();
      await input.press('Control+b');
      await expect(input).toHaveValue('**word**');
      await input.fill('- [x] 中文😀');
      await input.press('End');
      await input.press('Enter');
      await page.keyboard.type('next');
      await expect(input).toHaveValue('- [x] 中文😀\n- [ ] next');
      await input.press('Control+z');
      await expect.poll(() => input.inputValue()).not.toBe('- [x] 中文😀\n- [ ] next');
    });
    await check('Insertion menu edits current source selection', async () => {
      await input.fill('one\ntwo');
      await input.selectText();
      await page.getByRole('button', { name: 'Insert', exact: true }).click();
      await page.getByRole('menuitem', { name: 'Task list', exact: true }).click();
      await expect(input).toHaveValue('- [ ] one\n- [ ] two');
    });
    await check('Link dialog validates a URL and preserves the text selection', async () => {
      await input.fill('a link');
      await input.evaluate(element => { element.focus(); element.setSelectionRange(2, 6); });
      await page.getByRole('button', { name: 'Insert', exact: true }).click();
      await page.getByRole('menuitem', { name: 'Link', exact: true }).click();
      const dialog = page.getByRole('dialog', { name: 'Insert link' });
      await expect(dialog).toBeVisible();
      await dialog.getByRole('textbox', { name: 'URL' }).fill('javascript:bad');
      await expect(dialog.getByRole('button', { name: 'Insert', exact: true })).toBeDisabled();
      await dialog.getByRole('textbox', { name: 'URL' }).fill('https://example.com/path');
      await dialog.getByRole('button', { name: 'Insert', exact: true }).click();
      await expect(input).toHaveValue('a [link](<https://example.com/path>)');
    });
    await check('Composition protocol keeps preedit separate from accepted Markdown', async () => {
      await input.fill('seed');
      await input.evaluate(element => {
        element.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }));
        element.value = 'seed中';
        element.dispatchEvent(new InputEvent('input', { bubbles: true, data: '中', inputType: 'insertCompositionText', isComposing: true }));
      });
      await expect(page.locator('.accepted-source')).toHaveText('seed');
      await expect(page.getByRole('button', { name: 'Bold', exact: true })).toBeDisabled();
      await input.evaluate(element => {
        element.value = 'seed中文';
        element.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '中文' }));
        element.dispatchEvent(new InputEvent('input', { bubbles: true, data: '中文', inputType: 'insertText' }));
      });
      await expect(input).toHaveValue('seed中文');
      await expect(page.locator('.accepted-source')).toHaveText('seed中文');
    });
    await check('Browser clipboard paste edits Markdown as text', async () => {
      await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
      await page.evaluate(() => navigator.clipboard.writeText(' pasted😀'));
      await input.focus();
      await input.press('End');
      await input.press('Control+v');
      await expect(input).toHaveValue('seed中文 pasted😀');
    });
    await check('Unknown syntax survives views; HTML and remote images stay inert', async () => {
      let remote = 0;
      await page.route('https://tracker.invalid/**', route => { remote++; return route.abort(); });
      const value = ':::custom  \nraw\n:::\n\n<script>window.markdownXss=true</script>\n\n[x](javascript:alert(1))\n\n![tracking](https://tracker.invalid/image.png)';
      await input.fill(value);
      await page.getByRole('button', { name: 'Preview', exact: true }).click();
      await expect(page.locator('.sapid-markdown-preview-pane img')).toHaveCount(0);
      expect(await page.evaluate(() => window.markdownXss)).toBeUndefined();
      expect(remote).toBe(0);
      await page.getByRole('button', { name: 'Source', exact: true }).click();
      await expect(input).toHaveValue(value);
    });
    await check('Readonly, disabled and controlled external updates', async () => {
      await page.getByRole('button', { name: 'Toggle read only' }).click();
      await expect(input).not.toBeEditable();
      await expect(page.getByRole('button', { name: 'Bold', exact: true })).toBeDisabled();
      await page.getByRole('button', { name: 'Toggle read only' }).click();
      await page.getByRole('button', { name: 'Toggle enabled' }).click();
      await expect(input).toBeDisabled();
      await page.getByRole('button', { name: 'Toggle enabled' }).click();
      await page.getByRole('button', { name: 'External update' }).click();
      await expect(input).toHaveValue('# Updated externally\n\nContent from the application.');
      await expect(page.getByRole('button', { name: 'Undo', exact: true })).toBeDisabled();
    });
    await check('Narrow layout stays inside viewport', async () => {
      await page.getByRole('button', { name: 'Live preview', exact: true }).click();
      await page.setViewportSize({ width: 390, height: 844 });
      await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
      await page.screenshot({ path: path.join(output, 'mobile.png'), fullPage: true });
    });
    await check('Strict adoption preserves both editors and their menu associations', async () => {
      await page.goto(new URL('adoption.html', page.url()).href);
      await page.evaluate(async () => {
        const inputs = [...document.querySelectorAll('textarea')];
        if (inputs.length !== 2) throw Error('Expected two server-rendered editors');
        inputs[1].focus();
        inputs[1].setSelectionRange(2, 6);
        const menus = [...document.querySelectorAll('button[aria-haspopup="menu"]')];
        const panels = menus.map(button => document.getElementById(button.getAttribute('aria-controls')));
        if (panels.length !== 2 || panels.includes(null) || panels[0] === panels[1]) {
          throw Error('Server-rendered editor menus must control distinct panels');
        }
        const { default: init } = await import('./sapid_markdown_example.js');
        await init();
        if (!inputs.every((node, i) => node === document.querySelectorAll('textarea')[i]) ||
            document.activeElement !== inputs[1] || inputs[1].selectionStart !== 2 || inputs[1].selectionEnd !== 6 ||
            !menus.every((button, i) => button.isConnected && document.getElementById(button.getAttribute('aria-controls')) === panels[i])) {
          throw Error('Editor identity, selection, focus or menu association changed during hydration');
        }
      });
      const buttons = page.getByRole('button', { name: 'Insert', exact: true });
      await buttons.nth(1).click();
      await expect(buttons.nth(1)).toHaveAttribute('aria-expanded', 'true');
      await expect(buttons.nth(0)).toHaveAttribute('aria-expanded', 'false');
    });
    expect(errors).toEqual([]);
    await fs.writeFile(path.join(output, 'results.json'), JSON.stringify({ passed: checks, errors }, null, 2));
    console.log(JSON.stringify({ passed: checks.length, checks }));
  } catch (error) {
    await page.screenshot({ path: path.join(output, 'failure.png'), fullPage: true });
    await fs.writeFile(path.join(output, 'failure.json'), JSON.stringify({ checks, errors, error: String(error) }, null, 2));
    throw error;
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });

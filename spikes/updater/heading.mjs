// Starts the installed app, prints the first heading it shows, and ends it.
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

const { chromium } = createRequire(pathToFileURL(`${process.env.GITHUB_WORKSPACE}/app/package.json`))('playwright-core');
const POLICY = ['HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'harvest.exe'];
const port = await new Promise((resolve) => {
  const server = createServer();
  server.listen(0, '127.0.0.1', () => { const { port } = server.address(); server.close(() => resolve(port)); });
});
const flag = `--remote-debugging-port=${port}`;
execFileSync('reg', ['add', ...POLICY, '/d', flag, '/f']);
let child;
try {
  child = spawn(process.argv[2], [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: flag }, stdio: 'ignore' });
  child.on('error', () => {});
  let browser;
  for (let i = 0; i < 120 && !browser; i++) {
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null);
    if (!browser) await sleep(250);
  }
  if (!browser) throw new Error('the app opened no page');
  let page;
  for (let i = 0; i < 120 && !page; i++) {
    page = browser.contexts()[0].pages().find((p) => p.url().startsWith('http://tauri.localhost'));
    if (!page) await sleep(250);
  }
  console.log(await page.getByRole('heading', { level: 1 }).first().textContent({ timeout: 30_000 }));
} catch (error) {
  console.log(`no heading: ${error.message.split('\n')[0]}`);
} finally {
  child?.kill();
  spawnSync('reg', ['delete', ...POLICY, '/f']);
}
process.exit(0);

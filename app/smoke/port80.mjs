// Listens on 127.0.0.1:80 and [::1]:80, answers nothing, and notes every connection: when, and how many bytes came.
// Why: HARVEST's web view opens a connection to ::1:80 at each start, the address of its own page (http://tauri.localhost/).
// What he does in the page goes to http://ipc.localhost/, which the program answers itself. If a request ever got past that,
// a program listening on port 80 would receive it; this is that program, and ANY BYTE IT RECEIVES IS A FAULT.
// Of a request it keeps the method and the host only, never a path, a header or a body (docs/measurements/network.md).
//
// node port80.mjs <folder> [port]   writes <folder>/ready (or <folder>/failed) and, once <folder>/stop exists,
//                                    <folder>/port80-report.txt and <folder>/port80-result.json; exit 1 on a FAULT.
// node port80.mjs --self-test       tries all of it on this machine on a free port, no Windows call.
import net from 'node:net';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HOSTS = ['127.0.0.1', '::1'];
const time = (date) => date.toISOString().slice(11, 19);
const clean = (text) => String(text).replace(/[^\x21-\x7e]/g, '?').slice(0, 80);

// What a first chunk is, said without keeping any of it: "GET tauri.localhost", or "not HTTP" (a TLS hello, say).
export function describe(chunk) {
  const head = chunk.subarray(0, 4096).toString('latin1');
  const method = /^([A-Z]{3,10}) /.exec(head.split('\r\n')[0])?.[1];
  if (!method) return 'not HTTP';
  const host = /\r\nHost:[ \t]*([^\r\n]*)/i.exec(head)?.[1];
  return `${method} ${clean(host ?? '(no host)')}`;
}

// Who listens on the port, for the log of a failed start (Windows only; nothing is guessed elsewhere).
function owners(port) {
  if (process.platform !== 'win32') return 'unknown here';
  const script = `Get-NetTCPConnection -State Listen -LocalPort ${Number(port)} -ErrorAction SilentlyContinue | ForEach-Object { "$($_.LocalAddress) pid $($_.OwningProcess) $((Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName)" }`;
  const run = spawnSync('powershell.exe', ['-NoProfile', '-Command', script], { encoding: 'utf8' });
  return (run.stdout || '').trim().split(/\r?\n/).filter(Boolean).join('; ') || 'nobody found by Get-NetTCPConnection';
}

export async function startWatch(port) {
  const started = new Date();
  const connections = [];
  const sockets = new Set();
  const onConnection = (socket) => {
    const seen = { at: time(new Date()), to: `${socket.localAddress}:${socket.localPort}`, from: socket.remotePort, bytes: 0, what: '' };
    connections.push(seen);
    sockets.add(socket);
    socket.on('data', (chunk) => {
      seen.bytes += chunk.length;
      if (!seen.what) seen.what = describe(chunk);
    });
    socket.on('error', () => {});
    socket.on('close', () => sockets.delete(socket));
  };
  const listening = [];
  const failures = [];
  for (const host of HOSTS) {
    await new Promise((resolve) => {
      const server = net.createServer(onConnection);
      server.once('error', (error) => {
        failures.push(`${host}:${port} cannot be listened on (${error.code}); on the port: ${owners(port)}`);
        resolve();
      });
      server.listen({ host, port, exclusive: true }, () => {
        server.on('error', () => {});
        listening.push(server);
        resolve();
      });
    });
  }
  return {
    failures,
    async stop() {
      // The sockets first: a server closes only when they are gone.
      for (const socket of sockets) socket.destroy();
      await Promise.all(listening.map((server) => new Promise((resolve) => server.close(() => resolve()))));
      const withBytes = connections.filter((c) => c.bytes > 0);
      const lines = [
        `port80: listened on ${HOSTS.map((h) => (h.includes(':') ? `[${h}]` : h)).join(' and ')} port ${port} from ${time(started)} to ${time(new Date())} UTC and answered nothing.`,
        ...connections.map((c) => `  ${c.at} to ${c.to} from port ${c.from}: ${c.bytes} bytes${c.what ? ` (${c.what})` : ''}`),
        ...failures.map((f) => `FAULT: ${f}`),
        ...withBytes.map((c) => `FAULT: ${c.bytes} bytes came at ${c.at} to ${c.to}: ${c.what}`),
        `connections: ${connections.length}, without bytes: ${connections.length - withBytes.length}, with bytes: ${withBytes.length}`,
      ];
      if (failures.length === 0 && withBytes.length === 0) lines.push('RESULT: no byte came.');
      return {
        lines,
        result: { connections: connections.length, empty: connections.length - withBytes.length, withBytes: withBytes.length, failures: failures.length },
      };
    },
  };
}

async function selfTest() {
  const free = await new Promise((resolve) => {
    const probe = net.createServer().listen(0, '127.0.0.1', () => { const { port } = probe.address(); probe.close(() => resolve(port)); });
  });
  const send = (host, bytes) => new Promise((resolve, reject) => {
    const socket = net.connect({ host, port: free }, () => { if (bytes) socket.write(bytes); setTimeout(() => { socket.destroy(); resolve(); }, 150); });
    socket.on('error', reject);
  });
  const say = [];
  const check = (ok, what) => { if (!ok) say.push(what); };

  const watch = await startWatch(free);
  check(watch.failures.length === 0, `could not listen on a free port: ${watch.failures}`);
  await send('127.0.0.1', null);
  await send('::1', 'GET /secret/path?token=abc HTTP/1.1\r\nHost: tauri.localhost\r\nCookie: session=zzz\r\n\r\n');
  const done = await watch.stop();
  const text = done.lines.join('\n');
  check(done.result.connections === 2 && done.result.empty === 1 && done.result.withBytes === 1, `counts are ${JSON.stringify(done.result)}`);
  check(text.includes('GET tauri.localhost'), 'the method and host are not in the report');
  check(!/secret|token|abc|Cookie|session|zzz/.test(text), 'the report holds a path, a header or a body');
  check(/FAULT: \d+ bytes/.test(text), 'a connection with bytes is no FAULT');

  const quiet = await startWatch(free);
  await send('::1', null);
  const quietDone = await quiet.stop();
  check(quietDone.result.connections === 1 && quietDone.result.withBytes === 0 && quietDone.lines.some((l) => l.startsWith('RESULT: no byte came')), 'a connection without bytes is no clean pass');

  // Taken: a second watcher on the same port says so and fails.
  const first = await startWatch(free);
  const second = await startWatch(free);
  check(second.failures.length > 0, 'a port that is taken is not reported');
  const secondDone = await second.stop();
  check(secondDone.lines.some((l) => l.startsWith('FAULT:')) && secondDone.result.failures > 0, 'a taken port is no FAULT');
  await first.stop();

  check(describe(Buffer.from([0x16, 0x03, 0x01, 0x02])) === 'not HTTP', 'a TLS hello is not told');
  for (const line of say) console.error(`SELF-TEST FAILED: ${line}`);
  if (say.length === 0) console.log('ok  port80.mjs self-test');
  return say.length;
}

async function main() {
  if (process.argv[2] === '--self-test') process.exit((await selfTest()) === 0 ? 0 : 1);
  const folder = process.argv[2];
  const port = Number(process.argv[3] ?? 80);
  if (!folder || !Number.isInteger(port)) throw new Error('usage: node port80.mjs <folder> [port]');
  fs.mkdirSync(folder, { recursive: true });
  const watch = await startWatch(port);
  fs.writeFileSync(path.join(folder, watch.failures.length === 0 ? 'ready' : 'failed'), watch.failures.join('\n') || 'ready');
  while (!fs.existsSync(path.join(folder, 'stop'))) await new Promise((resolve) => setTimeout(resolve, 250));
  const done = await watch.stop();
  fs.writeFileSync(path.join(folder, 'port80-report.txt'), done.lines.join(os.EOL) + os.EOL);
  fs.writeFileSync(path.join(folder, 'port80-result.json'), JSON.stringify(done.result));
  process.exit(done.result.withBytes > 0 || done.result.failures > 0 ? 1 : 0);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();

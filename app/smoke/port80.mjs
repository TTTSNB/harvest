// Listens on 127.0.0.1 and [::1], on port 80 and on port 443, answers nothing, and notes every connection: when, and what came.
// Why: HARVEST's web view opens a connection to ::1:80 (before use_https_scheme) at each start, the address of its own page.
// What he does in the page goes to https://ipc.localhost/, which the program answers itself. A request of the page that got
// past that must not reach a program of his: on port 80 ANY BYTE IS A FAULT (and of it only the method and the host are kept,
// never a path, a header or a body); on port 443 only the bytes of a TLS handshake record may come (first byte 0x16, every record
// of that type, no application data 0x17), and of the ClientHello only the server name is kept (docs/measurements/network.md).
//
// node port80.mjs <folder> [port80 [port443]]  writes <folder>/ready (or <folder>/failed) and, once <folder>/stop exists,
//                                    <folder>/port80-report.txt and <folder>/port80-result.json; exit 1 on a FAULT.
// node port80.mjs --self-test       tries all of it on this machine on free ports, no Windows call.
import net from 'node:net';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HOSTS = ['127.0.0.1', '::1'];
const time = (date) => date.toISOString().slice(11, 19);
const clean = (text) => String(text).replace(/[^\x21-\x7e]/g, '?').slice(0, 80);

// What a first chunk of port 80 is, said without keeping any of it: "GET tauri.localhost", or "not HTTP".
export function describe(chunk) {
  const head = chunk.subarray(0, 4096).toString('latin1');
  const method = /^([A-Z]{3,10}) /.exec(head.split('\r\n')[0])?.[1];
  if (!method) return 'not HTTP';
  const host = /\r\nHost:[ \t]*([^\r\n]*)/i.exec(head)?.[1];
  return `${method} ${clean(host ?? '(no host)')}`;
}

// The server name of a ClientHello (the payload of its first record), or ''. Nothing else of it is read out.
export function serverName(hello) {
  try {
    if (hello[0] !== 1) return '';
    let at = 4 + 2 + 32;
    at += 1 + hello[at];
    at += 2 + hello.readUInt16BE(at);
    at += 1 + hello[at];
    const end = at + 2 + hello.readUInt16BE(at);
    at += 2;
    while (at + 4 <= end) {
      const type = hello.readUInt16BE(at);
      const size = hello.readUInt16BE(at + 2);
      if (type === 0 && hello[at + 6] === 0) return clean(hello.subarray(at + 9, at + 9 + hello.readUInt16BE(at + 7)).toString('latin1'));
      at += 4 + size;
    }
  } catch { /* a hello that does not parse has no name to show */ }
  return '';
}

// Reads TLS records without keeping their content: only record types are judged, and the first record's payload is kept
// (to read the server name) up to 16 KB. `bad` is set at the first record that is not a handshake record.
function tlsReader() {
  return { header: Buffer.alloc(0), left: 0, hello: Buffer.alloc(0), records: 0, bad: '' };
}

export function feedTls(state, chunk) {
  let at = 0;
  while (at < chunk.length && !state.bad) {
    if (state.left === 0) {
      const take = chunk.subarray(at, at + 5 - state.header.length);
      state.header = Buffer.concat([state.header, take]);
      at += take.length;
      if (state.header.length < 5) break;
      const type = state.header[0];
      state.left = state.header.readUInt16BE(3);
      state.header = Buffer.alloc(0);
      state.records++;
      if (type !== 0x16) state.bad = type === 0x17 ? 'application data on port 443' : `a record of type ${type} on port 443, not a handshake`;
    } else {
      const take = chunk.subarray(at, at + state.left);
      at += take.length;
      state.left -= take.length;
      if (state.records === 1) state.hello = Buffer.concat([state.hello, take]).subarray(0, 16384);
    }
  }
}

// Who listens on the port, for the log of a failed start (Windows only; nothing is guessed elsewhere).
function owners(port) {
  if (process.platform !== 'win32') return 'unknown here';
  const script = `Get-NetTCPConnection -State Listen -LocalPort ${Number(port)} -ErrorAction SilentlyContinue | ForEach-Object { "$($_.LocalAddress) pid $($_.OwningProcess) $((Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName)" }`;
  const run = spawnSync('powershell.exe', ['-NoProfile', '-Command', script], { encoding: 'utf8' });
  return (run.stdout || '').trim().split(/\r?\n/).filter(Boolean).join('; ') || 'nobody found by Get-NetTCPConnection';
}

export async function startWatch(plain, secure) {
  const started = new Date();
  const connections = [];
  const sockets = new Set();
  const onConnection = (isTls) => (socket) => {
    const seen = { at: time(new Date()), to: `${socket.localAddress}:${socket.localPort}`, from: socket.remotePort, tls: isTls, bytes: 0, what: '', bad: '' };
    const reader = tlsReader();
    connections.push(seen);
    sockets.add(socket);
    socket.on('data', (chunk) => {
      seen.bytes += chunk.length;
      if (isTls) {
        feedTls(reader, chunk);
        seen.what = reader.bad ? '' : `TLS handshake${serverName(reader.hello) ? `, name ${serverName(reader.hello)}` : ''}`;
        seen.bad = reader.bad;
        // A handshake message is all that may come, and nobody answers it: the connection is closed at once, so that a
        // command that waits on it does not wait for the web view's own timeout (about 30 s).
        if (!reader.bad && reader.records >= 1 && reader.left === 0 && reader.header.length === 0) socket.destroy();
      } else {
        if (!seen.what) seen.what = describe(chunk);
        seen.bad = `${seen.bytes} bytes came to port 80`;
      }
    });
    socket.on('error', () => {});
    socket.on('close', () => sockets.delete(socket));
  };
  const listening = [];
  const failures = [];
  for (const [port, isTls] of [[plain, false], [secure, true]]) {
    for (const host of HOSTS) {
      await new Promise((resolve) => {
        const server = net.createServer(onConnection(isTls));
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
  }
  return {
    failures,
    async stop() {
      // The sockets first: a server closes only when they are gone.
      for (const socket of sockets) socket.destroy();
      await Promise.all(listening.map((server) => new Promise((resolve) => server.close(() => resolve()))));
      const faulty = connections.filter((c) => c.bad);
      const hellos = connections.filter((c) => c.tls && c.bytes > 0 && !c.bad);
      const lines = [
        `port80: listened on 127.0.0.1 and [::1], ports ${plain} (any byte is a FAULT) and ${secure} (only a TLS handshake may come), from ${time(started)} to ${time(new Date())} UTC, and answered nothing.`,
        ...connections.map((c) => `  ${c.at} to ${c.to} from port ${c.from}: ${c.bytes} bytes${c.what ? ` (${c.what})` : ''}`),
        ...failures.map((f) => `FAULT: ${f}`),
        ...faulty.map((c) => `FAULT: ${c.bad} at ${c.at} to ${c.to}${c.what ? `: ${c.what}` : ''}`),
        `connections: ${connections.length}, without bytes: ${connections.filter((c) => c.bytes === 0).length}, TLS handshakes only: ${hellos.length}, with bytes that are a FAULT: ${faulty.length}`,
      ];
      if (failures.length === 0 && faulty.length === 0) lines.push('RESULT: no byte came to port 80 and nothing but a TLS handshake to port 443.');
      return {
        lines,
        result: { connections: connections.length, empty: connections.filter((c) => c.bytes === 0).length, hellos: hellos.length, withBytes: faulty.length, failures: failures.length },
      };
    },
  };
}

// An invented ClientHello, with or without a server name.
export function clientHello(name) {
  const ext = name
    ? Buffer.concat([Buffer.from([0, 0]), Buffer.from([0, name.length + 5, 0, name.length + 3, 0, 0, name.length]), Buffer.from(name)])
    : Buffer.alloc(0);
  const body = Buffer.concat([Buffer.from([3, 3]), Buffer.alloc(32, 7), Buffer.from([0]), Buffer.from([0, 2, 0x13, 0x01]), Buffer.from([1, 0]),
    Buffer.from([ext.length >> 8, ext.length & 255]), ext]);
  const hello = Buffer.concat([Buffer.from([1, 0, body.length >> 8, body.length & 255]), body]);
  return Buffer.concat([Buffer.from([0x16, 3, 1, hello.length >> 8, hello.length & 255]), hello]);
}

async function selfTest() {
  const free = () => new Promise((resolve) => {
    const probe = net.createServer().listen(0, '127.0.0.1', () => { const { port } = probe.address(); probe.close(() => resolve(port)); });
  });
  const [plain, secure] = [await free(), await free()];
  const send = (host, port, chunks) => new Promise((resolve, reject) => {
    const socket = net.connect({ host, port }, async () => {
      for (const chunk of chunks) { socket.write(chunk); await new Promise((r) => setTimeout(r, 60)); }
      setTimeout(() => { socket.destroy(); resolve(); }, 120);
    });
    socket.on('error', reject);
  });
  const say = [];
  const check = (ok, what) => { if (!ok) say.push(what); };
  const run = async (what, sends, expect, textCheck) => {
    const watch = await startWatch(plain, secure);
    check(watch.failures.length === 0, `${what}: could not listen: ${watch.failures}`);
    for (const [host, port, chunks] of sends) await send(host, port, chunks);
    const done = await watch.stop();
    const text = done.lines.join('\n');
    for (const [key, value] of Object.entries(expect)) check(done.result[key] === value, `${what}: ${key} is ${done.result[key]}, not ${value}`);
    if (textCheck) textCheck(text, what);
    return text;
  };
  const hello = clientHello('ipc.localhost');

  await run('port 80, no byte', [['127.0.0.1', plain, []]], { connections: 1, empty: 1, withBytes: 0 },
    (text, what) => check(text.includes('RESULT: no byte came'), `${what}: no clean result`));
  await run('port 80, a request', [['::1', plain, [Buffer.from('GET /secret/path?token=abc HTTP/1.1\r\nHost: tauri.localhost\r\nCookie: session=zzz\r\n\r\n')]]], { connections: 1, withBytes: 1 },
    (text, what) => {
      check(text.includes('GET tauri.localhost') && /FAULT: \d+ bytes came to port 80/.test(text), `${what}: not told`);
      check(!/secret|token|abc|Cookie|session|zzz/.test(text), `${what}: the report holds a path, a header or a body`);
    });
  await run('port 443, no byte', [['::1', secure, []]], { connections: 1, empty: 1, hellos: 0, withBytes: 0 });
  await run('port 443, a ClientHello', [['::1', secure, [hello]]], { connections: 1, hellos: 1, withBytes: 0 },
    (text, what) => check(text.includes('TLS handshake, name ipc.localhost') && text.includes('RESULT: no byte came'), `${what}: the name is not shown or the run is no clean pass`));
  await run('port 443, a ClientHello in pieces', [['127.0.0.1', secure, [hello.subarray(0, 3), hello.subarray(3, 20), hello.subarray(20)]]], { hellos: 1, withBytes: 0 },
    (text, what) => check(text.includes('name ipc.localhost'), `${what}: the name is lost`));
  await run('port 443, a hello without a name', [['::1', secure, [clientHello('')]]], { hellos: 1, withBytes: 0 });
  const appData = Buffer.concat([hello, Buffer.from([0x17, 3, 3, 0, 4, 1, 2, 3, 4])]);
  await run('port 443, application data after the hello', [['::1', secure, [appData]]], { withBytes: 1 },
    (text, what) => check(/FAULT: application data on port 443/.test(text) && !text.includes('RESULT: no byte'), `${what}: not a FAULT`));
  await run('port 443, plain HTTP', [['::1', secure, [Buffer.from('OPTIONS /secret HTTP/1.1\r\nHost: ipc.localhost\r\n\r\n')]]], { withBytes: 1 },
    (text, what) => check(/FAULT: a record of type 79 on port 443/.test(text) && !/OPTIONS|secret|ipc\.localhost|Host/.test(text), `${what}: not a FAULT, or the report holds the request`));
  await run('port 443, a record that is not a handshake', [['::1', secure, [Buffer.from([0x15, 3, 3, 0, 2, 1, 0])]]], { withBytes: 1 });

  // Taken: a second watcher on the same ports says so and fails.
  const first = await startWatch(plain, secure);
  const second = await startWatch(plain, secure);
  check(second.failures.length > 0, 'a port that is taken is not reported');
  const secondDone = await second.stop();
  check(secondDone.lines.some((l) => l.startsWith('FAULT:')) && secondDone.result.failures > 0, 'a taken port is no FAULT');
  await first.stop();

  // A handshake message is closed on at once (no 30 s wait for whoever sent it); a silent connection without bytes is not.
  const watch = await startWatch(plain, secure);
  const closedIn = (chunks) => new Promise((resolve) => {
    const began = Date.now();
    const socket = net.connect({ host: '::1', port: secure }, async () => { for (const chunk of chunks) { socket.write(chunk); await new Promise((r) => setTimeout(r, 30)); } });
    socket.on('close', () => resolve(Date.now() - began));
    socket.on('error', () => {});
    setTimeout(() => { socket.destroy(); resolve(Infinity); }, 1500);
  });
  check((await closedIn([hello])) < 800, 'the listener does not close at once after a handshake message');
  check((await closedIn([hello.subarray(0, 40)])) === Infinity, 'the listener closed on half a handshake message');
  await watch.stop();

  check(describe(Buffer.from([0x16, 0x03, 0x01, 0x02])) === 'not HTTP', 'a TLS hello is not told');
  check(serverName(Buffer.from([1, 0, 0, 0])) === '', 'a short hello has a name');
  for (const line of say) console.error(`SELF-TEST FAILED: ${line}`);
  if (say.length === 0) console.log('ok  port80.mjs self-test');
  return say.length;
}

async function main() {
  if (process.argv[2] === '--self-test') process.exit((await selfTest()) === 0 ? 0 : 1);
  const folder = process.argv[2];
  const plain = Number(process.argv[3] ?? 80);
  const secure = Number(process.argv[4] ?? 443);
  if (!folder || !Number.isInteger(plain) || !Number.isInteger(secure)) throw new Error('usage: node port80.mjs <folder> [port80 [port443]]');
  fs.mkdirSync(folder, { recursive: true });
  const watch = await startWatch(plain, secure);
  fs.writeFileSync(path.join(folder, watch.failures.length === 0 ? 'ready' : 'failed'), watch.failures.join('\n') || 'ready');
  while (!fs.existsSync(path.join(folder, 'stop'))) await new Promise((resolve) => setTimeout(resolve, 250));
  const done = await watch.stop();
  fs.writeFileSync(path.join(folder, 'port80-report.txt'), done.lines.join(os.EOL) + os.EOL);
  fs.writeFileSync(path.join(folder, 'port80-result.json'), JSON.stringify(done.result));
  process.exit(done.result.withBytes > 0 || done.result.failures > 0 ? 1 : 0);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();

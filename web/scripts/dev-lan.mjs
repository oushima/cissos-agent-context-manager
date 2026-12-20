#!/usr/bin/env node
// Dev-only LAN launcher for testing Cissos from a phone on the same Wi-Fi.
//
// `cissos ui` stays strictly locked to 127.0.0.1:0 with Host/Origin/CSRF/cookie
// guards intact. This script starts both `cissos ui --no-open` and Vite on
// loopback, exchanges a single-use LAN token for a phone session cookie, and
// proxies /api/* (and HMR/UI assets) over the LAN interface.
//
// WARNING: Dev-only. Do not run on untrusted or public networks.

import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const webDir = path.resolve(__dirname, '..');
const repoDir = path.resolve(webDir, '..');
const preferredPort = Number(process.env.PORT || 5173);
const preferredVitePort = Number(process.env.VITE_INTERNAL_PORT || 5174);
const listenHost = '0.0.0.0';
const LAN_COOKIE = 'cissos_dev_lan';

function findFreePort(preferred, host) {
  return new Promise((resolve, reject) => {
    const tester = net.createServer();
    tester.once('error', (err) => {
      if (err.code === 'EADDRINUSE' && preferred !== 0) {
        resolve(findFreePort(0, host));
      } else {
        reject(err);
      }
    });
    tester.listen(preferred, host, () => {
      const addr = tester.address();
      const port = typeof addr === 'object' && addr ? addr.port : preferred;
      tester.close(() => resolve(port));
    });
  });
}

function findLanIp() {
  const nets = os.networkInterfaces();
  const candidates = [];
  for (const [name, addrs] of Object.entries(nets)) {
    if (!addrs) continue;
    for (const addr of addrs) {
      if (addr.family === 'IPv4' && !addr.internal) {
        candidates.push({ name, address: addr.address });
      }
    }
  }
  const preferred = candidates.find((c) => /^(en|eth|wl)/i.test(c.name));
  return preferred?.address ?? candidates[0]?.address ?? '127.0.0.1';
}

function resolveCissosBin() {
  const ext = process.platform === 'win32' ? '.exe' : '';
  const release = path.join(repoDir, 'target', 'release', `cissos${ext}`);
  if (fs.existsSync(release)) return { cmd: release, args: [] };
  const debug = path.join(repoDir, 'target', 'debug', `cissos${ext}`);
  if (fs.existsSync(debug)) return { cmd: debug, args: [] };
  return { cmd: 'cargo', args: ['run', '-p', 'cissos-cli', '--'] };
}

function readCookie(header, name) {
  if (!header) return null;
  for (const part of header.split(';')) {
    const idx = part.indexOf('=');
    if (idx === -1) continue;
    const k = part.slice(0, idx).trim();
    if (k === name) return part.slice(idx + 1).trim();
  }
  return null;
}

function safeEqual(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  return crypto.timingSafeEqual(Buffer.from(a), Buffer.from(b));
}

function startBackend() {
  return new Promise((resolve, reject) => {
    const bin = resolveCissosBin();
    const child = spawn(
      bin.cmd,
      [...bin.args, 'ui', '--no-open', '--project', repoDir],
      { cwd: repoDir, stdio: ['ignore', 'pipe', 'inherit'] }
    );
    let buf = '';
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error('Timed out waiting for `cissos ui` to print its URL'));
    }, 30_000);
    child.stdout.on('data', (chunk) => {
      buf += chunk.toString('utf8');
      const line = buf.split(/\r?\n/).find((l) => l.startsWith('http://127.0.0.1:'));
      if (line) {
        clearTimeout(timer);
        resolve({ child, authUrl: line.trim() });
      }
    });
    child.on('error', (err) => {
      clearTimeout(timer);
      reject(err);
    });
    child.on('exit', (code) => {
      clearTimeout(timer);
      if (!buf.includes('http://127.0.0.1:')) {
        reject(new Error(`cissos ui exited early with code ${code}`));
      }
    });
  });
}

async function exchangeBackendCookie(authUrl) {
  const url = new URL(authUrl);
  const res = await fetch(authUrl, { redirect: 'manual' });
  const setCookie = res.headers.get('set-cookie');
  if (!setCookie) {
    throw new Error(`Expected Set-Cookie from backend /auth/callback (status ${res.status})`);
  }
  return {
    port: Number(url.port),
    cookie: setCookie.split(';')[0],
  };
}

function startVite(vitePort) {
  const viteBin = path.join(webDir, 'node_modules', '.bin', process.platform === 'win32' ? 'vite.cmd' : 'vite');
  const child = spawn(viteBin, ['--host', '127.0.0.1', '--port', String(vitePort), '--strictPort'], {
    cwd: webDir,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  child.stdout.on('data', (d) => process.stdout.write(d));
  child.stderr.on('data', (d) => process.stderr.write(d));
  return child;
}

function proxyRequest(req, res, targetPort, extraHeaders = {}) {
  const isSse = (req.url || '').startsWith('/api/events');
  if (isSse) {
    req.socket?.setTimeout(0);
    res.socket?.setTimeout(0);
  }
  const headers = { ...req.headers, ...extraHeaders, host: `127.0.0.1:${targetPort}` };
  const upstream = http.request(
    {
      hostname: '127.0.0.1',
      port: targetPort,
      path: req.url,
      method: req.method,
      headers,
    },
    (upRes) => {
      res.writeHead(upRes.statusCode || 502, upRes.headers);
      if (isSse) res.flushHeaders?.();
      upRes.pipe(res);
    }
  );
  if (isSse) {
    req.on('close', () => upstream.destroy());
  }
  upstream.on('error', (err) => {
    if (!res.headersSent) {
      res.writeHead(502, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: `Proxy error: ${err.message}` }));
    }
  });
  req.pipe(upstream);
}

function isLoopbackAddress(addr) {
  return addr === '127.0.0.1' || addr === '::1' || addr === '::ffff:127.0.0.1';
}

function isLoopbackHostHeader(host) {
  if (!host) return false;
  const hostname = host.replace(/:\d+$/, '').toLowerCase();
  return hostname === '127.0.0.1' || hostname === 'localhost' || hostname === '[::1]';
}

async function main() {
  const listenPort = await findFreePort(preferredPort, listenHost);
  const vitePort = await findFreePort(preferredVitePort, '127.0.0.1');
  const { child: backendProc, authUrl } = await startBackend();
  const { port: backendPort, cookie: backendCookie } = await exchangeBackendCookie(authUrl);
  const viteProc = startVite(vitePort);

  const lanToken = crypto.randomBytes(16).toString('hex');
  const lanSession = crypto.randomBytes(24).toString('hex');

  const server = http.createServer((req, res) => {
    const reqUrl = new URL(req.url || '/', `http://127.0.0.1:${listenPort}`);
    const isLocalClient =
      isLoopbackAddress(req.socket?.remoteAddress || '') &&
      isLoopbackHostHeader(req.headers.host || '');

    if (reqUrl.pathname === '/auth') {
      const provided = reqUrl.searchParams.get('token') || '';
      const existing = readCookie(req.headers.cookie, LAN_COOKIE);
      if (isLocalClient || safeEqual(provided, lanToken) || safeEqual(existing, lanSession)) {
        res.writeHead(302, {
          Location: '/',
          'Set-Cookie': `${LAN_COOKIE}=${lanSession}; HttpOnly; SameSite=Lax; Path=/`,
        });
        res.end();
        return;
      }
      res.writeHead(403, { 'Content-Type': 'text/plain' });
      res.end('Invalid dev LAN token. Check the terminal for the current link.');
      return;
    }

    if (reqUrl.pathname.startsWith('/api/')) {
      const originHeader = req.headers.origin || '';
      const host = req.headers.host || '';
      const fetchSite = req.headers['sec-fetch-site'] || '';
      if (fetchSite === 'cross-site') {
        res.writeHead(403, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({ error: 'Cross-site request blocked by dev:lan proxy.' }));
        return;
      }
      if (originHeader) {
        let originHost = '';
        try {
          originHost = new URL(originHeader).host;
        } catch {
          originHost = '';
        }
        if (originHost && originHost !== host) {
          res.writeHead(403, { 'Content-Type': 'application/json' });
          res.end(JSON.stringify({ error: 'Cross-origin request blocked by dev:lan proxy.' }));
          return;
        }
      }
      const cookie = readCookie(req.headers.cookie, LAN_COOKIE);
      if (!isLocalClient && !safeEqual(cookie, lanSession)) {
        res.writeHead(401, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({ error: 'Open the LAN /auth?token=... URL from your terminal first.' }));
        return;
      }
      proxyRequest(req, res, backendPort, {
        cookie: backendCookie,
        origin: `http://127.0.0.1:${backendPort}`,
        'sec-fetch-site': 'same-origin',
      });
      return;
    }

    // Serve Vite UI assets (on localhost, automatically mint the session cookie so no token is ever needed).
    if (isLocalClient && (reqUrl.pathname === '/' || reqUrl.pathname === '/index.html')) {
      const existing = readCookie(req.headers.cookie, LAN_COOKIE);
      if (!safeEqual(existing, lanSession)) {
        res.setHeader('Set-Cookie', `${LAN_COOKIE}=${lanSession}; HttpOnly; SameSite=Lax; Path=/`);
      }
    }
    proxyRequest(req, res, vitePort);
  });

  // Forward Vite HMR WebSocket upgrades.
  server.on('upgrade', (req, socket, head) => {
    const upstream = http.request({
      hostname: '127.0.0.1',
      port: vitePort,
      path: req.url,
      method: req.method,
      headers: { ...req.headers, host: `127.0.0.1:${vitePort}` },
    });
    upstream.on('upgrade', (upRes, upSocket, upHead) => {
      socket.write(
        `HTTP/1.1 101 Switching Protocols\r\n` +
          Object.entries(upRes.headers)
            .map(([k, v]) => `${k}: ${Array.isArray(v) ? v.join(', ') : v}`)
            .join('\r\n') +
          '\r\n\r\n'
      );
      if (upHead.length) socket.write(upHead);
      if (head && head.length) upSocket.write(head);
      upSocket.pipe(socket);
      socket.pipe(upSocket);
    });
    upstream.on('error', () => socket.destroy());
    upstream.end();
  });

  const cleanup = () => {
    server.close();
    backendProc.kill('SIGTERM');
    viteProc.kill('SIGTERM');
    process.exit(0);
  };
  server.on('error', (err) => {
    console.error(`dev:lan server error: ${err.message}`);
    backendProc.kill('SIGTERM');
    viteProc.kill('SIGTERM');
    process.exit(1);
  });
  process.on('SIGINT', cleanup);
  process.on('SIGTERM', cleanup);

  server.listen(listenPort, listenHost, () => {
    const ip = findLanIp();
    console.log('');
    console.log('  Cissos dev:lan (DEV ONLY — same Wi-Fi only, do not use on public networks)');
    console.log(`  Local:  http://127.0.0.1:${listenPort}/`);
    console.log(`  Phone:  http://${ip}:${listenPort}/auth?token=${lanToken}`);
    console.log('');
    console.log(`  (Backend stays locked to 127.0.0.1:${backendPort}. No token needed on localhost; LAN token is reusable across your devices.)`);
    console.log('');
  });
}

main().catch((err) => {
  console.error(`dev:lan failed: ${err.message}`);
  process.exit(1);
});

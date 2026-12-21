import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

/**
 * Stamps dist/sw.js and writes dist/version.json with a unique build hash so
 * installed iOS/desktop PWAs always detect and purge stale bundles cleanly.
 */
function cissosPwaPlugin(): Plugin {
  const buildHash = crypto
    .createHash('sha256')
    .update(`${Date.now()}-${Math.random()}`)
    .digest('hex')
    .slice(0, 12);

  return {
    name: 'cissos-pwa-build-hash',
    config() {
      return {
        define: {
          __CISSOS_BUILD_HASH__: JSON.stringify(buildHash),
        },
      };
    },
    closeBundle() {
      const distDir = path.resolve('dist');
      if (!fs.existsSync(distDir)) return;
      const swPath = path.join(distDir, 'sw.js');
      if (fs.existsSync(swPath)) {
        const sw = fs.readFileSync(swPath, 'utf8').replaceAll('__CISSOS_BUILD_HASH__', buildHash);
        fs.writeFileSync(swPath, sw, 'utf8');
      }
      fs.writeFileSync(
        path.join(distDir, 'version.json'),
        JSON.stringify({ build_hash: buildHash, built_at: new Date().toISOString() }) + '\n',
        'utf8'
      );
    },
  };
}

export default defineConfig({
  base: process.env.VITE_DEMO === 'true' ? './' : '/',
  plugins: [tailwindcss(), svelte(), cissosPwaPlugin()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
  },
  server: {
    port: 5173,
    proxy: {
      '/api': 'http://127.0.0.1:4173',
    },
  },
});

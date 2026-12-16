// The web build: the same app with a WebAssembly engine and browser files.
//
// The desktop build (vite.config.ts) is untouched. This one swaps the Tauri
// calls for the small stand-ins in src/web/, so one frontend serves both.

import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';

const local = (path: string) => fileURLToPath(new URL(path, import.meta.url));
const version = JSON.parse(readFileSync(local('./package.json'), 'utf8')).version as string;

// The service worker keeps the engine it fetched, keyed by its URL. Two builds of
// the same version would share that URL, so a rebuilt site could keep the old
// engine forever. A short hash of the engine file makes a new build a new URL.
let engineStamp = version;
const engineFile = local('./web-core/target/wasm32-unknown-unknown/release/ledger_web_core.wasm');
try {
  if (existsSync(engineFile)) {
    const hash = createHash('sha256').update(readFileSync(engineFile)).digest('hex').slice(0, 8);
    engineStamp = `${version}-${hash}`;
  }
} catch {
  // The version alone still works; the engine is then cached until the next release.
}

export default defineConfig({
  // The engine has a fixed name, so its URL carries the version and the engine
  // hash. A new build asks for a new file instead of a cached one.
  define: { __LEDGER_VERSION__: JSON.stringify(engineStamp) },
  // A relative base works at the site root and under a folder such as /ledger/.
  base: './',
  build: {
    outDir: 'dist-web',
    emptyOutDir: true,
    target: 'es2020',
    sourcemap: false,
    // Terser packs the screen code smaller than esbuild (60 KB gzip budget).
    minify: 'terser',
    terserOptions: {
      compress: { passes: 3, toplevel: true },
      mangle: { toplevel: true },
      format: { comments: false },
    },
  },
  resolve: {
    alias: [
      { find: '@tauri-apps/api/core', replacement: local('./src/web/tauri-core.ts') },
      { find: '@tauri-apps/api/window', replacement: local('./src/web/tauri-window.ts') },
      { find: '@tauri-apps/api/webview', replacement: local('./src/web/tauri-webview.ts') },
      { find: '@tauri-apps/api/dpi', replacement: local('./src/web/tauri-dpi.ts') },
    ],
  },
});

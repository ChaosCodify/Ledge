// Build the installable web version.
//
//   1. the engine, to WebAssembly
//   2. the page, with the browser stand-ins for Tauri
//   3. the engine file next to the page, where the page fetches it from
//
// Run with: npm run build:web

import { execSync } from 'node:child_process';
import { copyFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const wasmBuilt = `${root}web-core/target/wasm32-unknown-unknown/release/ledger_web_core.wasm`;
const wasmTarget = `${root}dist-web/core.wasm`;

function run(command, cwd) {
  console.log(`> ${command}`);
  execSync(command, { cwd, stdio: 'inherit' });
}

run('cargo build --release --target wasm32-unknown-unknown', `${root}web-core`);
run('npx vite build --config vite.config.web.ts', root);

if (!existsSync(wasmBuilt)) {
  console.error(`The engine was not built: ${wasmBuilt}`);
  process.exit(1);
}
copyFileSync(wasmBuilt, wasmTarget);

// A person who unzips the download needs one clear thing to double-click.
const launch = `${root}tools/web-launch`;
for (const file of readdirSync(launch)) {
  copyFileSync(`${launch}/${file}`, `${root}dist-web/${file}`);
}

const kb = (size) => `${(size / 1024).toFixed(0)} kB`;
console.log(`Engine: ${kb(statSync(wasmTarget).size)}  ->  ${wasmTarget}`);
console.log('Web build ready in dist-web. Double-click "Start Ledge" there, or serve the folder.');

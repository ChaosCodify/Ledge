// Make the one download for the web version: a zip of dist-web.
//
//   npm run pack:web
//
// The files sit at the top of the zip, because a web host looks for index.html
// in the first folder. The zip is named for people, so it is never mistaken for
// the Windows app.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const site = `${root}dist-web`;
const version = JSON.parse(readFileSync(`${root}package.json`, 'utf8')).version;
const name = `Ledge-Web-${version}.zip`;
const outDir = `${root}release`;
const zipPath = `${outDir}/${name}`;

if (!existsSync(`${site}/index.html`) || !existsSync(`${site}/core.wasm`)) {
  console.error('The web build is not there. Run `npm run build:web` first.');
  process.exit(1);
}

mkdirSync(outDir, { recursive: true });
rmSync(zipPath, { force: true });

if (process.platform === 'win32') {
  const quoted = (path) => `'${path.replace(/'/g, "''")}'`;
  execFileSync('powershell.exe', [
    '-NoProfile',
    '-ExecutionPolicy',
    'Bypass',
    '-Command',
    `Compress-Archive -Path ${quoted(`${site}\\*`)} -DestinationPath ${quoted(zipPath)} -Force`,
  ]);
} else {
  // zip keeps the contents at the top when it runs inside the folder.
  execFileSync('zip', ['-r', '-q', zipPath, '.'], { cwd: site });
}

const mb = (statSync(zipPath).size / (1024 * 1024)).toFixed(1);
console.log(`Web zip: ${zipPath}  (${mb} MB)`);

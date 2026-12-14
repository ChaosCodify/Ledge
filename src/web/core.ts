// The bridge to Ledge's engine, compiled to WebAssembly.
//
// One call in, one JSON answer out. The engine has no file system and no
// network, so a page cannot make it reach anything on its own.

interface CoreExports {
  memory: WebAssembly.Memory;
  ledger_alloc: (len: number) => number;
  ledger_free: (ptr: number, len: number) => void;
  ledger_call: (ptr: number, len: number) => number;
}

let core: CoreExports | null = null;
let starting: Promise<CoreExports> | null = null;

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** Set by the web build from package.json, so a new engine is not hidden by a cache. */
declare const __LEDGER_VERSION__: string;
const ENGINE_URL = `core.wasm?v=${typeof __LEDGER_VERSION__ === 'string' ? __LEDGER_VERSION__ : 'dev'}`;

function instantiate(): Promise<CoreExports> {
  return fetch(new URL(ENGINE_URL, document.baseURI))
    .then((response) => {
      if (!response.ok) throw new Error(`core.wasm: ${response.status}`);
      return response.arrayBuffer();
    })
    .then((bytes) => WebAssembly.compile(bytes))
    .then((module) => WebAssembly.instantiate(module, standInImports(module)))
    .then((instance) => instance.exports as unknown as CoreExports);
}

/**
 * A library inside the engine can import a few browser helpers it never uses on
 * our path (random numbers for a hash seed, a clock). They must exist for the
 * module to load, so each one gets a small, safe stand-in. The engine cannot
 * reach the page, and nothing here sends anything out.
 */
function standInImports(module: WebAssembly.Module): WebAssembly.Imports {
  const imports: WebAssembly.Imports = {};
  const standIn = (name: string) => (..._args: unknown[]) => {
    if (name.includes('getTime')) return Date.now();
    if (name.includes('getTimezoneOffset')) return new Date().getTimezoneOffset();
    return 0;
  };
  for (const item of WebAssembly.Module.imports(module)) {
    if (item.kind !== 'function') continue;
    const group = (imports[item.module] ??= {}) as Record<string, (...args: unknown[]) => unknown>;
    group[item.name] = standIn(item.name);
  }
  return imports;
}

/** Load the engine once. Safe to call many times at the same moment. */
export function startCore(): Promise<CoreExports> {
  if (core) return Promise.resolve(core);
  if (!starting) {
    starting = instantiate().then((exports) => {
      core = exports;
      return exports;
    });
  }
  return starting;
}

export async function coreReady(): Promise<boolean> {
  try {
    await startCore();
    return true;
  } catch {
    return false;
  }
}

/**
 * Run one command in the engine. The answer is a JSON value.
 * A failed command throws an Error with the engine's plain message.
 */
export async function callCore<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const exports = await startCore();
  const request = encoder.encode(JSON.stringify({ cmd, args }));

  const inPtr = exports.ledger_alloc(request.length);
  new Uint8Array(exports.memory.buffer, inPtr, request.length).set(request);
  const outPtr = exports.ledger_call(inPtr, request.length);
  exports.ledger_free(inPtr, request.length);
  if (!outPtr) throw new Error('The engine gave no answer');

  const view = new DataView(exports.memory.buffer);
  const length = view.getUint32(outPtr, true);
  const body = decoder.decode(new Uint8Array(exports.memory.buffer, outPtr + 4, length));
  exports.ledger_free(outPtr, length + 4);

  let answer: { ok: boolean; data?: unknown; error?: string };
  try {
    answer = JSON.parse(body);
  } catch {
    throw new Error('The engine sent an answer that could not be read');
  }
  if (!answer.ok) throw new Error(answer.error || 'The engine refused the command');
  return answer.data as T;
}

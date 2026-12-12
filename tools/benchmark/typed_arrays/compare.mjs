// node compare.mjs path/to/old-ky path/to/new-ky [old-checker new-checker]
import { execFileSync } from 'node:child_process';
import { strictEqual } from 'node:assert';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';

const [before, after, oldCheck, newCheck] = process.argv.slice(2).map((p) => resolve(p));
if (!after || Boolean(oldCheck) !== Boolean(newCheck))
  throw Error('Supply two CLI paths and optionally two checkers');
const dir = mkdtempSync(join(tmpdir(), 'kyna-arrays-'));
const result = { node: process.version, warmups: 3, pairs: 13, unit: 'ns', samples: {} };
function paired(name, measure) {
  const samples = [[], []];
  for (let run = -result.warmups; run < result.pairs; run++) {
    for (const i of run % 2 ? [1, 0] : [0, 1]) {
      const start = performance.now();
      const internal = measure(i);
      const ns = internal ?? Math.round((performance.now() - start) * 1e6);
      if (run >= 0) samples[i].push(ns);
    }
  }
  const medians = samples.map((a) => a.toSorted((a, b) => a - b)[Math.floor(result.pairs / 2)]);
  result.samples[name] = { medians, samples };
}
try {
  const cli = [before, after];
  const code = readFileSync(new URL('./updates.ky', import.meta.url), 'utf8');
  const library = join(dir, 'library.ky'),
    main = join(dir, 'main.ky');
  writeFileSync(library, code);
  // Print bounded exact sums without float display rounding.
  writeFileSync(main, code + '\nprint(compute(argInt(0)) == 2072320.0);\n');
  const native = [],
    wasm = [];
  for (const [i, ky] of cli.entries()) {
    const binary = join(dir, 'native' + i),
      module = join(dir, i + '.wasm');
    execFileSync(ky, ['build', main, '-o', binary]);
    execFileSync(ky, [
      'build',
      library,
      '--target',
      'wasm32-unknown-unknown',
      '--export',
      'compute',
      '-o',
      module,
    ]);
    native.push(binary);
    wasm.push(new WebAssembly.Instance(new WebAssembly.Module(readFileSync(module))).exports);
  }
  const rounds = 2000;
  const expected = (4096 * (4095 / 2 + rounds)) / 8;
  strictEqual(expected, 2072320);
  paired('native_process', (i) => {
    strictEqual(execFileSync(native[i], [String(rounds)], { encoding: 'utf8' }).trim(), 'true');
  });
  paired('wasm_call', (i) => {
    strictEqual(wasm[i].compute(BigInt(rounds)), expected);
  });
  for (const [name, size, generate] of [
    ['records', 2500, (i) => `const box${i} = {s${i}: ${i}};`],
    ['repeated', 2500, (i) => `const box${i} = {x: ${i}, y: ${i}};`],
    [
      'interfaces',
      2000,
      (i) => `intf Box${i} { s${i}: int; } const box${i}: Box${i} = {s${i}: ${i}};`,
    ],
    [
      'functions',
      1500,
      (i) => `intf Box${i} { s${i}: int; } fn run${i}(x:Box${i}):int {return x.s${i};}`,
    ],
  ]) {
    const path = join(dir, name + '.ky');
    writeFileSync(path, Array.from({ length: size }, (_, i) => generate(i)).join('\n'));
    if (oldCheck) {
      paired(name, (i) => Number(execFileSync([oldCheck, newCheck][i], [path, '3'])));
    } else {
      paired(name, (i) => {
        execFileSync(cli[i], ['check', path]);
      });
    }
  }
  console.log(JSON.stringify(result, null, 2));
} finally {
  rmSync(dir, { recursive: true, force: true });
}

// node compare.mjs before.wasm after.wasm
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {cpus} from 'node:os';
import {createHash} from 'node:crypto';

const ticks = 360;
const paths = process.argv.slice(2);
assert.equal(paths.length, 2, 'supply baseline and candidate Wasm files');
const modules = paths.map(path => {
    const bytes = readFileSync(path);
    const mod = new WebAssembly.Module(bytes);
    assert.deepEqual(WebAssembly.Module.imports(mod), []);
    return {sha256: createHash('sha256').update(bytes).digest('hex'),
            api: new WebAssembly.Instance(mod).exports, ns: []};
});

// Independent reference for the flattened 99 by 99 five-point stencil.
const h = new Float64Array(9801), v = new Float64Array(9801);
h[4900] = 1;
for (let t = 0; t < ticks; t++) {
    for (let i = 100; i <= 9700; i++) {
        const lap = h[i-1]+h[i+1]+h[i-99]+h[i+99]-4*h[i];
        v[i] = (v[i]+0.2*lap)*0.978;
    }
    for (let i = 100; i <= 9700; i++) h[i] += v[i];
}
for (let round = 0; round <= 10; round++) {
    for (const index of round % 2 ? [1,0] : [0,1]) {
        const {api, ns} = modules[index];
        api.reset();
        const start = process.hrtime.bigint();
        for (let t = 0; t < ticks; t++) api.step();
        const elapsed = Number(process.hrtime.bigint() - start);
        if (round) ns.push(elapsed / ticks);
        for (let i = 0; i < h.length; i++) {
            assert.equal(api.height(BigInt(i)), h[i]);
            assert.equal(api.velocity(BigInt(i)), v[i]);
        }
    }
}
const measurements = modules.map(({sha256, ns}) => {
    const sorted = [...ns].sort((a,b) => a-b);
    return {sha256, ns, median_ns: (sorted[4]+sorted[5])/2};
});
const [before, after] = measurements;
console.log(JSON.stringify({cpu:cpus()[0].model,node:process.version,ticks,before,after,
    speedup:before.median_ns/after.median_ns},null,2));

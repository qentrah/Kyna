import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {cpus} from 'node:os';
import {copyFloats} from './snapshot.mjs';

const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(mod), []);
const {memory, snapshot, height, reset, step} = new WebAssembly.Instance(mod).exports;
const n = 9801, iterations = 100;
const scalar = new Float64Array(n), bulk = new Float64Array(n);
const indices = Array.from(scalar.keys(), BigInt);
function single() {
    for (let i=0; i<n; i++) scalar[i] = height(indices[i]);
}
function copy() {
    return copyFloats(memory, snapshot, bulk);
}
assert.equal(copy(), 0);
reset();
assert.throws(() => copyFloats(memory, snapshot, bulk.subarray(1)), RangeError);
assert.equal(snapshot(-1n), -1n);
assert.equal(copy(), n);
assert.equal(bulk[4900], 1);
memory.grow(1);
const ns = {scalar: [], bulk: []};
for (let round=0; round<=10; round++) {
    reset();
    for (let i=0; i<=round; i++) step();
    const order = [['scalar',single],['bulk',copy]];
    if (round % 2) order.reverse();
    for (const [label, fn] of order) {
        const start = process.hrtime.bigint();
        for (let j=0; j<iterations; j++) fn();
        const elapsed = Number(process.hrtime.bigint()-start);
        if (round) ns[label].push(elapsed/iterations);
    }
    assert.deepEqual(bulk, scalar);
}
const median = values => {
    const sorted = [...values].sort((a,b) => a-b);
    return (sorted[4]+sorted[5])/2;
};
console.log(JSON.stringify({cpu:cpus()[0].model, node:process.version, n, iterations, ns,
    scalar_ns:median(ns.scalar), bulk_ns:median(ns.bulk)}, null, 2));

import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {cpus} from 'node:os';
import {copyFloats} from '../waves/snapshot.mjs';
import {measureGrid} from './grid.mjs';
import {render} from './render.mjs';

const mod = new WebAssembly.Module(readFileSync(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(mod), []);
const {memory, scene, grid} = new WebAssembly.Instance(mod).exports;
const frame = new Float64Array(18);
for (const width of [0, -1, NaN, Infinity, -Infinity]) {
    assert.equal(copyFloats(memory, scene, frame, 0, width), 0);
}
for (const angle of [NaN, Infinity, -Infinity]) {
    assert.equal(copyFloats(memory, scene, frame, angle, 2), 0);
}
function update(angle) {
    assert.equal(copyFloats(memory, scene, frame, angle, 2), frame.length);
}
const side = 65;
for (const [angle, color] of [[0, 0xff0000], [Math.PI, 255], [Math.PI/2, 0]]) {
    update(angle);
    const image = render(frame, side);
    assert.equal(image[2112], color);
    assert.equal(image[0], 0);
    assert.ok(image.some(Boolean));
    const reversed = Float64Array.of(...frame.slice(0, 4), ...frame.slice(11), ...frame.slice(4, 11));
    assert.deepEqual(render(reversed, side), image);
}
const samples = {wasmAndCopy: [], jsRender: []};
let checksum = 0;
for (let run = -2; run < 11; run++) {
    const frames = [];
    const start = process.hrtime.bigint();
    for (let i = 0; i < 120; i++) {
        update(i * Math.PI / 60);
        frames.push(frame.slice());
    }
    const split = process.hrtime.bigint();
    for (const data of frames) checksum += render(data, side)[2112];
    const end = process.hrtime.bigint();
    if (run >= 0) {
        samples.wasmAndCopy.push(Number(split - start) / 120);
        samples.jsRender.push(Number(end - split) / 120);
    }
}
assert.ok(checksum > 0);
console.log(JSON.stringify({node: process.version, cpu: cpus()[0].model, side, checksum, nsPerFrame: samples, grid: measureGrid(memory, grid)}, null, 2));

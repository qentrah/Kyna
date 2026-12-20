import assert from 'node:assert/strict';
import {copyFloats} from '../waves/snapshot.mjs';
import {render} from './render.mjs';

// Keep validation and software rendering outside the timed export loop.
export function measureGrid(memory, grid) {
    const rows = [];
    const frame = new Float64Array(4 + 7 * 512);
    for (const count of [-1n, 0n, 513n]) {
        assert.equal(copyFloats(memory, grid, frame, 0, count, false), 0);
    }
    for (const count of [16, 128, 512]) {
        const destination = frame.subarray(0, 4 + 7 * count);
        const n = BigInt(count);
        const samples = {part: [], scalar: []};
        const frames = 60;
        for (let run = -2; run < 11; run++) {
            const order = run % 2 ? ['part', 'scalar'] : ['scalar', 'part'];
            for (const mode of order) {
                const typed = mode === 'part';
                let copied = 0;
                const start = process.hrtime.bigint();
                for (let i = 0; i < frames; i++) {
                    copied += copyFloats(memory, grid, destination, i * Math.PI / 30, n, typed);
                }
                const elapsed = Number(process.hrtime.bigint() - start);
                assert.equal(copied, frames * destination.length);
                if (run >= 0) samples[mode].push(elapsed / frames);
                for (let i = 0; i < count; i++) {
                    const base = 4 + 7 * i;
                    assert.deepEqual(Array.from(destination.subarray(base, base + 7)),
                        [i % 16 - 7.5, 0, Math.floor(i / 16) - 15.5, 0.8, 1, 0.8, i + 1]);
                }
            }
        }
        // Aim through the middle of the front row’s two central boxes.
        // Rear rows can legitimately be seen through gaps between boxes.
        assert.equal(copyFloats(memory, grid, destination, 0, n, false), destination.length);
        const image = render(destination, 128);
        const distance = 24 - destination[destination.length - 5];
        const right = Math.floor(64 + 64 / distance);
        assert.equal(image[64 * 128 + right], count - 7);
        assert.equal(image[64 * 128 + 127 - right], count - 8);
        assert.ok(image.every(id => id <= count));
        rows.push({count, frames, bytes: destination.byteLength, nsPerFrame: samples});
    }
    return rows;
}

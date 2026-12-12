// A host-owned destination stays valid even if the next call grows Wasm memory.
export function copyFloats(memory, read, destination, ...args) {
    if (!(destination instanceof Float64Array) || destination.buffer === memory.buffer)
        throw new TypeError('expected an independent Float64Array');
    const packed = read(...args, BigInt(destination.length));
    if (packed < 0n) throw new RangeError('float snapshot destination too short');
    const length = Number(packed >> 32n);
    const offset = Number(packed & 0xffffffffn);
    destination.set(new Float64Array(memory.buffer, offset, length));
    return length;
}

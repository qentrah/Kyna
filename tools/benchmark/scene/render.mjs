// Perspective rays in camera space. A pixel keeps the closest positive slab hit.
function hit(data, i, eye, ray, nearest) {
    let near = 0.01, far = nearest;
    for (let axis = 0; axis < 3; axis++) {
        const center = data[i + axis] - eye[axis];
        const half = data[i + axis + 3] / 2;
        if (Math.abs(ray[axis]) < 1e-12) {
            if (Math.abs(center) > half) return Infinity;
            continue;
        }
        const a = (center - half) / ray[axis], b = (center + half) / ray[axis];
        near = Math.max(near, Math.min(a, b));
        far = Math.min(far, Math.max(a, b));
        if (near > far) return Infinity;
    }
    return near;
}

export function render(data, side) {
    const [x, z, rx, rz] = data;
    const eye = [x, 0, z], ray = [0, 0, 0];
    const pixels = new Uint32Array(side * side);
    for (let y = 0; y < side; y++) {
        ray[1] = 0.5 - (y + 0.5) / side;
        for (let col = 0; col < side; col++) {
            const u = (col + 0.5) / side - 0.5;
            ray[0] = rz + u * rx;
            ray[2] = -rx + u * rz;
            let depth = Infinity;
            for (let i = 4; i < data.length; i += 7) {
                const distance = hit(data, i, eye, ray, depth);
                if (distance < depth) {
                    pixels[y * side + col] = data[i + 6];
                    depth = distance;
                }
            }
        }
    }
    return pixels;
}

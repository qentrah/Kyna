# Kyna WebAssembly experiments

[Download the offline collection](kyna-offline.zip), extract it and open **index.html**. On GitHub, use **Download raw file** if the file page shows a binary preview. No server, compiler or internet connection is needed after extraction. For the 3D scenes use a WebGL 2 browser. The channel experiment and recorded trace use SVG.

## Recordings

Each MP4 is a silent 1280 × 720 H.264 recording. Download a clip to play it locally if the browser cannot display the 3D scenes.

| Clip | What to look for |
| --- | --- |
| [Continuous swell](swell.mp4) | 1,024 staggered drops followed by floating motion on three crossing wave trains. |
| [Impact basin](basin.mp4) | 1,024 simultaneous drops, the splash and the subsequent decay of the ripples. |
| [Water in a channel](channel.mp4) | Dam break, symmetric pulse and still-water control. The dashed line tracks the analytical dam-break solution. |
| [Skyrail](skyrail.mp4) | A deterministic input replay through all ten rings to the finish. |

The recordings use browser renders sampled at controlled simulation steps. Skyrail and the 3D water clips advance at 60 simulation ticks per second with every other frame captured. The channel clip steps through precomputed profiles. Video frame cadence is independent of measured real-time performance.

## What is preserved

- **swell.html** embeds the Kyna Wasm simulation and Three.js renderer. The basin link opens the same file with the simultaneous-drop preset. Use **Save log** for timing and state samples from your own run.
- **channel.html** contains snapshots computed by Kyna Wasm. Scrub the timeline to inspect the water front.
- **trace.html** plots a sphere and its local water surface from a previous 1,024-actor run. It is a saved measurement.
- **skyrail.html** embeds the Kyna Wasm course, Three.js and a local font. Use WASD or the arrow keys to move and Space to jump.

This snapshot was assembled with Kyna at `48bdfac` and Kyna Labs through `910fdf1`. The laboratory sources remain separate. The language build has no dependency on this collection. Sphere motion is vertical and the water uses a height field. The experiments do not simulate full volumetric flow or collisions between spheres.

To verify the downloads, run `shasum -a 256 -c SHA256SUMS` from this directory with all five files present.

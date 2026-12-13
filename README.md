# Loom

A small real-time graphics engine for the web, written in Rust. It draws moving silk, and tilts the same cloth into the hills behind a city made from a year of days.

![Folds of midnight blue silk](images/silk.webp)

![A lit city at night, with silk hills behind it](images/city.webp)

- **Small.** 27 KB gzipped, compiled to WebAssembly. No outside libraries.
- **One sheet of cloth.** The silk and the hills are the same surface seen from two angles. The cursor pushes a real wave through it, worked out step by step in Rust.
- **Looks after itself.** It measures its own frame rate and lowers the sharpness a little when a device falls behind.
- **Steerable from the page.** Colour, speed, brightness, cursor strength and each effect can be changed while it runs.

## Try it

```sh
cd example
python3 -m http.server
```

Open http://localhost:8000 and drag **Camera** to the right. The compiled engine is included, so there is nothing to build. The city uses a made-up year.

## Use it

```js
import { start } from './loom.js';

const loom = await start(canvas, { reflections: 1, threads: 1, horizon: 1, glow: 1 });
loom.accent('#8fb0f8');
loom.days(days);          // [{ date: '2026-01-31', count: 4, level: 2 }, ...], oldest first
loom.pose(tilt, rise, 1, 0);
loom.frame(seconds);      // once per frame
```

## Layout

| Path | What it is |
|---|---|
| `loom/` | The core: camera, motion, the wave in the cloth, quality control, drawing layer |
| `silk-city/` | The effects, with their shaders |
| `example/` | A page to play with, and the JavaScript that hands WebGL2 to Rust |

The core knows nothing about silk or cities. Effects are written against one `Gpu` trait, so the drawing layer can be swapped.

## Build it

Needs [rustup](https://rustup.rs) with the `wasm32-unknown-unknown` target.

```sh
./build.sh
```

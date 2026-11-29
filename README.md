# maptool

A small web map picker: hover over a map image to read the world **X / Y / Z**
coordinates under the cursor, and click to copy them.

The page draws a color map (`color.png`) and reads elevation from a matching
heightmap (`height.png`). The coordinate math lives in a small Rust crate
compiled to WebAssembly (`maptool/`, published to `pkg/`).

## Run it

ES modules and WebAssembly don't load from `file://`, so serve the folder over
HTTP:

```sh
python3 -m http.server 8000
# then open http://localhost:8000
```

Clipboard copy needs a secure context, which `localhost` counts as.

## Configure

Edit the `CONFIG` block at the top of `app.js`:

| Setting | Meaning |
| --- | --- |
| `COLOR_MAP`, `HEIGHT_MAP` | Image files. They can differ in resolution but must cover the same area. |
| `Y_AT_0`, `Y_AT_255` | Height for heightmap pixel values 0 and 255 (8-bit grayscale, red channel). |
| `X_LEFT`, `X_RIGHT` | World X at the left and right edges. |
| `Z_TOP`, `Z_BOTTOM` | World Z at the top and bottom edges. |
| `DECIMALS` | Decimal places shown and copied. |

Leave the extents as `null` to use one world unit per image pixel.

Display convention: **X** = left→right, **Y** = height, **Z** = top→bottom.

## Rebuild the WebAssembly

Needs Rust and [`wasm-pack`](https://rustwasm.github.io/wasm-pack/):

```sh
cd maptool
cargo test                                   # unit tests
wasm-pack build --target web --out-dir ../pkg
```

Besides what the page uses, the crate also supports 16-bit and Terrain-RGB
heightmaps (`set_height_encoding`), lookups from world coordinates
(`sample_world`), and terrain ray casting (`raycast`).

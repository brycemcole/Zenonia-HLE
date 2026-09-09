# Map rendering foundation

The recovered map cell is a little-endian `u16`. `CMvMap::GetAttrib` at
`0x3d1bc` computes `(width * y + x) * 2` and reads the byte at `+1`, so the
high byte is the attribute and the low byte is the tile index. The map drawing
path treats low-byte zero as an empty cell on every foreground/room layer.
Tileset 3 frame zero is fully opaque; using it for `0x0100` in a foreground map
is the source of the blue/scattered foreground seen in the previous output.
Two-section background maps are different: their layer-0 zero cells use frame
zero as the continuous floor/water fill, and nonzero partial frames are overlaid
on that underpaint.

`CMvMap::GetBackgroundMapID` at `0x6e980` reads XlsMap column 3. XlsMap row 1
(`Outer Iris`) names background map 202 (`Ground Kanak Floor`), whose map
header names tileset 40. The compositor therefore renders the background map
first and the foreground map's three layers over it, preserving transparent
zero cells. The recovered first-town asset pairings are map 014 over map 206
and map 015 over map 205, both using background tileset 30.

The implementation is in `src/lib.rs`:

- `render_map_rgba` selects the recovered role from the section count:
  three-section foreground maps skip low-byte zero on all layers, while
  two-section base maps draw low-byte zero on layer 0 and skip it on upper
  layers.
- `render_base_map_rgba` and `render_overlay_map_rgba` make those roles
  explicit.
- Base layer 0 draws frame zero before each selected nonzero frame, preserving
  opaque pixels where a PZX frame has transparent pixels.
- `render_map_composite_rgba` alpha-composites the background before the
  foreground.
- `z3_native_map_composite_rgba` exposes the same background-first composition
  through the existing C header argument order and two-pass output contract.

Real-asset regression coverage is in `tests/map_rendering.rs`. The old and new
foreground opaque-pixel ratios (rendered at 16x16 pixels per cell) are:

| map | tileset | all-zero cells | old ratio | fixed ratio | layer-0 ratio |
| --- | ---: | ---: | ---: | ---: | ---: |
| 001 | 3 | 824 | 0.987 | 0.366 | 0.266 |
| 014 | 3 | 107 | 0.944 | 0.881 | 0.859 |
| 015 | 3 | 289 | 0.980 | 0.825 | 0.787 |
| 150 | 100 | 320 | 0.944 | 0.450 | 0.339 |
| 156 | 100 | 323 | 0.989 | 0.532 | 0.331 |

The upper layers add real map content, not a replacement terrain layer: their
fixed renders add 9,930 opaque pixels on map 014, 19,432 on map 015, 18,706 on
map 150, and 38,564 on map 156. Outdoor composites 014 and 015 remain
coherent with draw order 0, 1, 2. The room layer-0/all-layer images preserve
the indoor comparison; there is no recovered binary rule that suppresses
layers 1 or 2, so they remain in draw order 0, 1, 2.

Stable visual evidence from the recovered assets:

- `diagnostics/runtime/maps/map-001-composite-fixed.png`
- `diagnostics/runtime/maps/map-001-base-underpaint-diff.png`
- `diagnostics/runtime/maps/map-014-composite-fixed.png`
- `diagnostics/runtime/maps/map-014-base-underpaint-diff.png`
- `diagnostics/runtime/maps/map-014-layer0-fixed.png`
- `diagnostics/runtime/maps/map-014-layers-fixed.png`
- `diagnostics/runtime/maps/map-014-zero-cell-diff.png`
- `diagnostics/runtime/maps/map-015-layer0-fixed.png`
- `diagnostics/runtime/maps/map-015-layers-fixed.png`
- `diagnostics/runtime/maps/map-015-composite-fixed.png`
- `diagnostics/runtime/maps/map-015-base-underpaint-diff.png`
- `diagnostics/runtime/maps/map-015-zero-cell-diff.png`
- `diagnostics/runtime/maps/map-150-layer0-fixed.png`
- `diagnostics/runtime/maps/map-150-layers-fixed.png`
- `diagnostics/runtime/maps/map-150-zero-cell-diff.png`
- `diagnostics/runtime/maps/map-156-layer0-fixed.png`
- `diagnostics/runtime/maps/map-156-layers-fixed.png`
- `diagnostics/runtime/maps/map-156-zero-cell-diff.png`

The fixed composite SHA-256 values are:

- map 001 over base 202: `86fefee96c63df312e43eb01ed00222061cd143be0c1a79325e7cb4133546acb`
- map 014 over base 206: `9c26f9dab1d084f9f5aafa2efe607c74d989d698ab5c973b5bdb0236454f0166`
- map 015 over base 205: `c27b28d941b0ae47df09707801646ed65920ebd9d97a4691be1c6d3b6473e915`

The partial-frame regression uses real base maps 202 and 206: each has a
nonzero layer-0 cell whose selected PZX frame contains transparent pixels, yet
the rendered cell has no transparent output pixels because frame zero was
drawn first. Map 205 has no partial nonzero frame in its layer-0 cells, but its
zero cells still receive the same frame-zero underpaint.

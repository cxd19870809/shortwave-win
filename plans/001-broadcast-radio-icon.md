# 001 — Create a broadcast radio application icon

- **Status**: DONE
- **Commit**: unavailable; this source directory has no `.git` metadata.
- **Severity**: MEDIUM
- **Category**: Missed opportunity / product identity
- **Estimated scope**: 2–4 files, one vector source plus generated platform assets and configuration.

## Problem

The in-app brand mark in `ui/index.html` already uses a radio dot and broadcast arcs, but the packaged Windows icon is a separate raster asset (`icons/icon.ico`) and there is no `icons/icon.svg` source. The app window and installed application should communicate internet radio at a glance and match the interface mark.

Current in-app mark excerpt from `ui/index.html`:

```html
<rect width="48" height="48" rx="14" fill="url(#brand-gradient)"/>
<circle cx="17" cy="29" r="4.2" fill="#fff"/>
<path d="M21 20c5 1 9 5 10 10" fill="none" stroke="#fff" stroke-width="3.2" stroke-linecap="round"/>
<path d="M21 12c9 1.5 15.5 8 17 17" fill="none" stroke="#fff" stroke-width="3.2" stroke-linecap="round" opacity=".72"/>
```

`tauri.conf.json` bundles `icons/32x32.png`, `icons/128x128.png`, `icons/128x128@2x.png`, and `icons/icon.ico`. `icons/README.md` documents `icons/icon.svg` as the intended source but it is absent.

## Target

Create a clean square vector master at `icons/icon.svg` based on the existing radio-dot and broadcast-arcs mark. Use a warm orange-to-red rounded-square field, a clear white radio point, and two bold white arcs. Ensure the silhouette remains recognizable at 16–32 px; omit small lettering and fine decoration. Generate all currently configured PNG and ICO assets from that master with the repository-documented Tauri icon generator, keeping the existing configured paths valid.

## Repo conventions to follow

- Use the embedded brand mark in `ui/index.html` as the source of the visual language and palette.
- Keep the SVG source and platform assets under `icons/`, as described in `icons/README.md`.
- Keep the asset paths in `tauri.conf.json` synchronized with generated outputs.

## Steps

1. Add `icons/icon.svg` with the radio mark, using scalable paths and a square viewBox.
2. Run the Tauri icon generator documented in `icons/README.md` against that SVG, generating the configured sizes and Windows ICO.
3. Inspect the generated ICO and PNGs at native size and verify that the radio dot and both arcs remain distinct on light and dark desktop backgrounds.
4. Update `icons/README.md` only if the generator output names differ from its documented paths.

## Boundaries

- Do not change the interface layout, brand colors, app name, or unrelated artwork.
- Do not add dependencies solely to draw the SVG.
- If icon generation would overwrite user-created files beyond the listed icon assets, stop and report the paths.

## Verification

- **Mechanical**: confirm all four paths in `tauri.conf.json` exist after generation; run `cargo check` and the available Tauri packaging/config validation.
- **Feel check**: inspect the icon at 16, 32, 128, and 256 px, then view it in Windows Explorer and the app title bar. At small sizes, the center point and broadcast arcs must remain separate and recognizable.
- **Done when**: the same internet-radio mark appears in the window and generated Windows application icon, and all configured icon assets resolve.

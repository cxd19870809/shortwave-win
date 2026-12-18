# Icons

This directory should contain application icons for different platforms:

- `icon.ico` - Windows (required)
- `icon.icns` - macOS
- `32x32.png`, `128x128.png`, `128x128@2x.png` - Linux
- `icon.svg` - Source SVG

`icon.svg` is the source of truth for the Shortwave broadcast mark. Regenerate the configured Windows and UI assets with:

```bash
npx @tauri-apps/cli icon icons/icon.svg
```

The generator also creates macOS, iOS, and Android assets. This Windows port uses the configured PNG and ICO assets listed in `tauri.conf.json`.

Or download from: https://github.com/tauri-apps/tauri/tree/dev/examples/api/src-tauri/icons

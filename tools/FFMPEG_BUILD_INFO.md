# Bundled FFmpeg build audit

Shortwave for Windows uses an independently supplied FFmpeg executable only as
the HLS / HE-AAC fallback decoder. The executable is not stored in the source
repository; release folders bundle it next to `Shortwave.exe`.

- **Provider / build**: Gyan Doshi, FFmpeg 9.1 release essentials, 64-bit static
  Windows build.
- **Download page**: <https://www.gyan.dev/ffmpeg/builds/>
- **Archive URL**: <https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.7z>
- **Archive SHA-256** (published by gyan.dev at
  <https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.7z.sha256>):
  `835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c`
- **`bin/ffmpeg.exe` SHA-256** (pinned in `src/audio.rs`):
  `ED8F66CB877087A96F5BBB40A2944F0E764F2AD8870D5CB647360D912E62BC07`
- **Version check at runtime**: `ffmpeg -version` must start with
  `ffmpeg version 9.1` (actual: `ffmpeg version 9.1-essentials_build-www.gyan.dev`).
- **License**: GPLv3 (`--enable-gpl --enable-version3 --enable-static`, confirmed
  by the build's `README.txt` and `LICENSE`). The archive includes `LICENSE`;
  redistribution must preserve it and provide the corresponding source
  availability information required by the GPL.
- **Source code**: <https://github.com/FFmpeg/FFmpeg/commit/74e4393595> and
  <https://www.gyan.dev/ffmpeg/builds/>

Shortwave verifies the `ffmpeg.exe` SHA-256 and the version prefix before
launching it. It does not search `PATH` for an arbitrary FFmpeg installation.
An operator may override the location with `SHORTWAVE_FFMPEG_PATH`, but the
same hash and version checks still apply.

# 002 — Reduce persistent playback animation work

- **Status**: DONE
- **Commit**: unavailable; this source directory has no `.git` metadata.
- **Severity**: MEDIUM
- **Category**: Performance
- **Estimated scope**: 1–2 files, roughly 10–20 lines.

## Problem

`ui/styles.css` animates EQ bars continuously on each playing station card and on the bottom player. The app can show the same active playback state in both places; per-card animation work grows with rendered matching cards. The `.on-air-wave` is also continuously animated while playback is active. These animations are repeatedly visible throughout a listening session.

Current excerpts:

```css
.station-card.is-playing .avatar-eq { display: flex; }
.avatar-eq i { ... animation: eq 0.8s ease-in-out infinite; }
.player.is-playing .player-art .mini-eq { display: flex; }
.on-air-card.is-live .on-air-wave i { animation: wave 1s ease-in-out infinite; }
```

## Target

Keep one modest playback indicator in the bottom player and use a static indicator for playing station cards and the sidebar. The UI should continue to communicate the playing state through its existing labels and play/pause controls. No continuous animation should be required to understand that audio is playing.

## Repo conventions to follow

- Playback state is represented with existing `.is-playing` and `.is-live` classes in `ui/app.js`.
- Existing CSS keyframes are defined together at the bottom of `ui/styles.css`.
- Reuse the current selectors and markup; no animation library is present.

## Steps

1. In `ui/styles.css`, retain the mini EQ animation in the bottom player only if profiling confirms it has negligible cost; otherwise render it as static bars while playing.
2. Replace `.station-card.is-playing .avatar-eq` animated bars with a static play indicator or static bars; remove the `eq` animation from card children.
3. Replace the live sidebar wave animation with static bars or a static radio glyph, retaining the `ON AIR` label and live dot.
4. Remove any keyframe rules that become unused after these selector changes.

## Boundaries

- Do not change playback behavior, status events, or station card layout.
- Do not add JavaScript timers or a new animation dependency.
- If current markup does not support a static state clearly, stop and report the smallest needed markup change.

## Verification

- **Mechanical**: search `ui/styles.css` for `animation: eq` and `animation: wave`; confirm station-card and sidebar playback indicators no longer use them.
- **Feel check**: play a station with several visible cards and confirm the active station is still identifiable without multiple moving indicators. Pause and stop to confirm the state remains unambiguous.
- **Done when**: background listening does not keep multiple decorative playback indicators animating, and state remains clear.

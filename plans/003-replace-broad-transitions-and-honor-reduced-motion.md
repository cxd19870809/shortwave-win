# 003 — Replace broad transitions and honor reduced motion

- **Status**: DONE
- **Commit**: unavailable; this source directory has no `.git` metadata.
- **Severity**: MEDIUM
- **Category**: Performance / Accessibility
- **Estimated scope**: 1 file, roughly 15–30 lines.

## Problem

`ui/styles.css` uses `transition: all` on frequently used controls, which can animate unintended properties. The existing `prefers-reduced-motion` block begins at line 547, but continuous playback indicators and the skeleton shimmer need explicit coverage so users who request reduced motion do not receive those loops.

Current examples:

```css
.select-wrap select { transition: all .16s ease; }
.card-play { transition: all .17s ease; }
.secondary-btn, .ghost-btn, .primary-btn { ... transition: all .16s ease; }
.modal-close { ... transition: all .15s ease; }
```

## Target

Replace each `transition: all` in interactive control rules with explicit properties based on the properties that rule actually changes, such as `background-color`, `color`, `border-color`, `box-shadow`, `opacity`, or `transform`. Keep hover feedback under 200ms and use the repository's existing `ease` curve unless a shared token already exists. Add a `prefers-reduced-motion: reduce` rule that stops decorative infinite motion and removes positional movement while preserving immediate color, opacity, and focus feedback.

## Repo conventions to follow

- Motion is plain CSS in `ui/styles.css`; there is no motion package or token file.
- Existing transitions use short `.15s`–`.18s` timings and `ease`.
- Existing reduced-motion rules are at the end of `ui/styles.css`; extend that block rather than creating another system.

## Steps

1. Enumerate all `transition: all` declarations in `ui/styles.css` and identify each rule's hover, active, and focus property changes.
2. Replace each broad declaration with an explicit property list limited to those changes, using the existing duration where possible.
3. Extend the existing `@media (prefers-reduced-motion: reduce)` block to disable infinite decorative keyframes and reduce view/modal/toast movement while retaining opacity and focus state feedback.
4. Confirm the rules cover loading spinners and skeleton shimmer as well as playback indicators.

## Boundaries

- Do not remove useful focus-visible outlines or color/state feedback.
- Do not change markup or introduce new dependencies.
- Do not disable motion globally for users who have not requested reduced motion.

## Verification

- **Mechanical**: search for `transition: all` and confirm none remain in interactive control rules; inspect the reduced-motion block for coverage of infinite animations.
- **Feel check**: exercise button hover/press, modal open/close, toast entry, loading, and playback with normal motion, then toggle Windows “Animation effects” off and repeat. Focus and state feedback must remain visible while movement and looping effects are reduced.
- **Done when**: transitions affect only intended properties, and reduced-motion preference suppresses decorative movement without hiding interaction state.

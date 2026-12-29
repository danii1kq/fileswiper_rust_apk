# FileSwiper Preview

Android phone first, Russian UI. One primary action per page, safe insets,
20 dp gutters, 8 dp row gaps. Use the system font, 28 dp page titles,
20 dp filenames, 16 dp actions, 14 dp supporting text. Buttons have a 48 dp
minimum target and a visible focus state. Keep the preview uncropped and
its metadata outside the image. Use the light/dark roles in `nsh.json`.

## Motion and interaction

| Change | Normal | Reduced motion |
| --- | --- | --- |
| Press, focus, choose a filter | 120 ms surface change, focus outline | Instant |
| Enter a card | 160 ms preview fade | Instant |
| Drag | Horizontal travel after 12 dp, up to 4 degrees, named action | Translation and label |
| Cancel, reverse, interrupt | Return to centre in 180 ms | Instant |
| Decide | 180 ms exit, lock input until save succeeds | Swap after save |
| Undo | Return from the same side in 200 ms | Swap, announce result |
| Details and navigation | Preserve the current file, Back returns one level | Same |
| Review, receipt, errors | Update counts in place, preserve the draft on cancel | Same |

Provide button equivalents for every gesture. A preview-only source never
offers removal. Hide content on loss of foreground and forget the preview.
Keep the three-card exercise separate from both the sample library and
the user's decisions. No sounds, automatic playback or background cleanup.

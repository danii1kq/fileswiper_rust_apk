# FileSwiper

Android, one hand, Russian. Launch on a list of months, newest first, with
file counts, size, progress and a separate all-dates option. No thumbnails
before the user chooses a period. Show the current type and sort order on
the filter button. Filters apply together. With no grant, the
only setup is choosing between the device and individual files. The folded
blue folder and sunset print belong to the access screen. Elsewhere the
user's files are the artwork.

Graphite ink on warm paper, cobalt for primary actions, coral for the leftward
decision. Night mode uses charcoal and lighter inks. One uncropped preview,
a thin position line, metadata outside the image. Bottom controls mirror
swipe directions with Undo in the middle. The tray opens an editable list
with separate confirmation. System type, 34/22/16/14 dp, normal and bold.
16 dp outer gutter, 8 dp gaps, 24 dp stage corners, fully rounded buttons.
Touch targets at least 48 dp. Landscape places decisions beside the file.
Safe area on all edges. Label icon buttons and show keyboard focus.

## Motion inventory

| Interaction | Motion | Reduced motion |
| --- | --- | --- |
| Press, focus, sort | 100 ms opacity, visible focus | Instant |
| Month or filter | Press feedback, direct navigation, restore progress on return | Instant |
| Photo or PDF | 140 ms fade, native pinch and pan, zoom and reset controls | No fade |
| PDF page or text | Replace page after loading, reset zoom, native scroll | Same |
| Video | Start only on request, native playback controls, stop on exit or background | Same |
| Access and empty screens | Static illustration, scan status | Same |
| Preview arrives | 140 ms image fade | Instant |
| Drag | Track one finger, ±4° tilt, direction label | Translation and label |
| Cancel | 180 ms return to centre | Instant |
| Decision | 180 ms exit, lock until saved, Undo restores previous file | Swap |
| Tray, options, details | Direct navigation, Back preserves position | Same |
| Confirm | Freeze list while applying, announce verified result | Same |

No interface sounds or autoplay. Swiping only changes a local decision. Failed
operations never retry on their own. Hide file content in background.

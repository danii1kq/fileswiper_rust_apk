# FileSwiper

FileSwiper is a Russian-language file sorter for one-handed use on Android.
A pair of overlapping prints, a sunset and a mint check connect the launcher
icon, access screen and timeline. Seasonal landscape tiles help distinguish
months without exposing a single personal thumbnail. Only the deck and
viewer show private content. All artwork is local.

## Hierarchy

* The access screen teaches both gestures and explains when files move to
  Trash. Manual selection opens a read-only session.
* On the timeline the indigo cover opens all dates. The illustrated rows
  underneath open individual months. Show file counts, volume and progress
  with the active filter summary. Change type and order together.
* A card fits the entire image inside a rounded stage. File name and folder
  controls sit outside the gesture area. Left marks or skips, right keeps.
  Undo stays between the two. In landscape use a side rail.
* Keep the folder button next to the name in both the deck and viewer.
  Passing the file to a viewer is a separate, explicitly labelled action.
* The tray stays editable until a separate confirmation. State the amount
  selected, explain Android Trash and report only verified outcomes.
  Hide file content in the background. Never auto-retry a failed deletion.

## Visual system

Use the semantic tokens in `nsh.json`. Lavender mist and deep ink frame
raised paper surfaces. Indigo signals navigation, mint signals keeping and
coral signals marking. Use solid red for the final Trash action. Use the
system face at 14, 16, 19, 22 and 32 dp, with bold display titles. Allow
scaling, safe area on every edge and a minimum 48 dp hit target. Use a
16 dp gutter, a 4 dp spacing grid and 20 to 28 dp corners. Label all icon
buttons and show keyboard focus. Never rely on color alone.

## Motion inventory

| Event | Native feedback | Reduced motion |
| --- | --- | --- |
| Open a page | Short fade and upward settle | Instant |
| Access and timeline art | Prints lift and rotate into place once | Static |
| Press and select | Press in, release, check pops into place | Instant color and check |
| Drag | Follow one finger, tilt, show the decision at threshold | Translation and label |
| Cancel | Ease back to centre | Instant |
| Decide | Fly out while saving, next print rises into place | Swap |
| Undo | Slide back onto stack | Swap |
| Tray count | Brief scale pulse on change | Instant |
| Preview | Short image fade, native pan and zoom | No fade or zoom animation |
| Confirm | Lock until resolved and announce the outcome | Same |

Keep movement on opacity and transforms. Never block a tap for an entrance.
No repeating decoration, interface sounds or autoplay. Stop playback on exit
or background.

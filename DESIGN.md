# FileSwiper for Android

The library uses Konsta UI for React with the Material theme, a single
violet seed, lime actions and locally bundled Manrope type. Use the real App, Page, Navbar,
List, ListItem, Chip, Sheet, Radio, Progressbar and Button components.
Keep the toolbar above a horizontal strip of file types. Put a fast
all-dates action above the monthly covers. Each cover uses one of the
user's accessible photos or video frames, with a file count, volume,
name, progress and a single tap target. If no frame is available, use
a colored file-type glyph. Never substitute a sample in the library.
The access screen uses a separate example photo. Show horizontal images
in full with a blurred background. Match the launcher to the stacked
lime logo. Keep the viewer and final confirmation native.

## Interaction and motion

| Event | Feedback |
| --- | --- |
| Enter a section | Short fade with 8 px vertical travel |
| Select file types | Toggle chips together, update both library and month totals |
| Shuffle | Highlight the active mode above all dates and carry it into every month |
| Progress | Show reviewed count, percent and a proportional bar, cap partial work below 100% |
| Open options | Konsta bottom sheet with backdrop and Back dismissal |
| Swipe | Track horizontal intent, tilt up to six degrees, show the pending action |
| Release | Accept a short fast flick or deliberate drag, spring back on cancel, fly out in 130 to 210 ms while saving |
| Undo | Return the previous file, keep the position and marks in sync |
| Cover enters the viewport | Fade in a local, revision-checked thumbnail |
| Open a file | Full-quality active photo when safe, explicit play, native transport and decision controls |
| Review | Editable list, then a separate native confirmation |

Use 48 dp hit areas, visible focus, Android safe areas, Russian labels,
high contrast text in both themes and a side rail in landscape. Reduced
motion removes nonessential transitions. Keep manual selection read-only.
The system stores decisions and confirms Trash operations in Rust.

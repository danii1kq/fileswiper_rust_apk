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
| Select a category | Material state change and updated counts |
| Open options | Konsta bottom sheet with backdrop and Back dismissal |
| Swipe | Direct finger tracking, slight rotation and a named action at the threshold |
| Release | Return to center or exit to the selected side, then show the next file |
| Undo | Return the previous file, keep the position and marks in sync |
| Cover enters the viewport | Fade in a local, revision-checked thumbnail |
| Open a file | Native pan, zoom, playback and folder controls |
| Review | Editable list, then a separate native confirmation |

Use 48 dp hit areas, visible focus, Android safe areas, Russian labels,
high contrast text in both themes and a side rail in landscape. Reduced
motion removes nonessential transitions. Keep manual selection read-only.
The system stores decisions and confirms Trash operations in Rust.

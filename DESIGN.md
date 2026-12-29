# FileSwiper for Android

The library uses Konsta UI for React with the Material theme, a single
blue-green seed and system typography. Use the real App, Page, Navbar,
List, ListItem, Chip, Sheet, Radio, Progressbar and Button components.
Keep the toolbar, content and actions on one surface. Align file counts,
months and sizes. Group by year. No stock thumbnails, invented photos,
promotional panels or decorative gradients. Show user content only after
choosing a period. Keep the system viewer controls and final confirmation
native. The launcher icon stays unchanged.

## Interaction and motion

| Event | Feedback |
| --- | --- |
| Enter a section | Short fade with 8 px vertical travel |
| Select a category | Material state change and updated counts |
| Open options | Konsta bottom sheet with backdrop and Back dismissal |
| Swipe | Direct finger tracking, slight rotation and a named action at the threshold |
| Release | Return to center or exit to the selected side, then show the next file |
| Undo | Return the previous file, keep the position and marks in sync |
| Open a file | Native pan, zoom, playback and folder controls |
| Review | Editable list, then a separate native confirmation |

Use 48 dp hit areas, visible focus, Android safe areas, Russian labels,
high contrast text in both themes and a side rail in landscape. Reduced
motion removes nonessential transitions. Keep manual selection read-only.
The system stores decisions and confirms Trash operations in Rust.

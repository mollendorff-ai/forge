### Changed

- **`forge watch` runs on notify 9 and notify-debouncer-mini 0.8.** The debouncer now says when the operating system missed events (a rescan); `forge watch` treats that as a change to the model and runs again, where before it could not tell.

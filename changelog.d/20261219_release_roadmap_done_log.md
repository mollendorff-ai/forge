### Changed

- **Finished roadmap items have a log.** `scripts/roadmap-archive.py <lane>`
  moves a lane's `done:` items, word for word, to `.asimov/done/<lane>.yaml`
  at a release; `scripts/roadmap-ids.sh <lane>` lists the open items in a few
  lines. The checks that count an item id once, and find a done item behind a
  risk's row, read the logs too (ADR-098).

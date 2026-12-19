summary: Check the release signature, ZIP, package size and unpacked Render.app.

The footplate-views group runs `scripts/view-stage verify`.

- `done` goes to packed with the path, sizes, SHA-256 hashes and Mac checks
  on the bead. Nothing is published.
- `failed` returns to sign for a missing or bad signature.
- `question` goes to decide for any other failure, including a missing check.

summary: Build the named commit, sign and notarize Render.app and pack the ZIP.

The footplate-views group runs `scripts/view-stage build`. It uses a
detached worktree and leaves the ZIP and catalog under the yard's
artifacts. Its note gives the five commands to check and sign the entry.

- `done` goes to sign with the catalog ready.
- `failed` goes to decide with the build or signing error and Apple's log
  on a notarization refusal.
- `question` goes to decide for a correction to the bead or its setup.

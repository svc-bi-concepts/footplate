summary: Build Mac and Linux ZIPs from the named commit and prepare one catalog.

The footplate-views group runs `scripts/view-stage build`. It uses a
detached worktree on the build Mac and Debian 13 under Docker for
linux-x86_64. It signs, notarizes and staples Render.app, then leaves
both ZIPs and catalog.json under the yard's artifacts. The note gives
the catalog, its SHA-256 and the signing steps for {{operator}}'s laptop.

- `done` goes to sign with the catalog ready.
- `failed` goes to decide with the build or signing error and Apple's log
  on a notarization refusal.
- `question` goes to decide for a correction to the bead or its setup,
  including missing Docker or amd64 emulation.

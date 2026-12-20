summary: Check one release signature, both ZIPs, package sizes and renderers.

The footplate-views group runs `scripts/view-stage verify` on the build
Mac. It matches each ZIP to its entry, checks Linux paths and the ELF64
x86-64 header, and runs stapler and Gatekeeper on the unpacked Render.app.
Each package must fit in 25 MiB including the catalog and signature.

- `done` goes to packed with both paths, sizes, SHA-256 hashes and Mac checks
  on the bead. Nothing is published.
- `failed` returns to sign for a missing or bad signature.
- `question` goes to decide for any other failure, including a missing check.

summary: {{operator}} checks both entries and signs the catalog once on their laptop.

Check the view, version and both ZIP sizes and SHA-256 hashes in the
build note. Copy the build's `catalog.json` to a new directory on the
laptop. There, run `shasum -a 256 catalog.json` and compare it with the
catalog hash in the note. Stop if it differs.

Run the note's two minisign commands there, both with
`-x catalog.json.minisig`. Once the release key verifies the signature,
put `catalog.json.minisig` at the full path in the note on the build Mac.
Then choose Done. Put aside keeps this step open.

## Ask
kind: check
question: Have you signed catalog.json on your laptop and put the verified signature on the build Mac?
context:
- Check both entries and the catalog SHA-256 before signing. The build note gives the commands and destination.
- Done checks the signature and both ZIPs on the build Mac. Put aside to sign later.
move: done

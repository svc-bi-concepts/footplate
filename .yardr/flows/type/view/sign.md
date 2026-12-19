summary: mckean checks the catalog entry and signs it with the release key.

Use the five commands in the build note on the signing Mac. Check the
view, version, ZIP size and SHA-256 before signing. Choose Done once
minisign verifies the signature. Put aside keeps this step open.

## Ask
kind: check
question: Have you signed this view's catalog.json with the release key?
context:
- The build note gives the five commands. Check the entry against the ZIP before signing.
- Done sends the signature and package for verification. Put aside to sign later.
move: done

# brandforge: rules for agents

Read [README.md](README.md) first. Binding rules:

- Edit files with Edit/Write, not `cat >`, `sed -i` or Python heredocs through Bash. For many edits, write a script in
  the session scratchpad and run it.
- Fixtures, docs and the sample kit are synthetic ("Example Co"). Never copy a real client's name, texts or colours into
  this repo.
- Generated output is deterministic: write a file only when its bytes change, no timestamps. Keep the idempotency test
  green.
- The preview page loads nothing from the network; a test pins it.
- Cite the request id (`R-...`) in commits. Work on a branch; the maintainer lands.

## Recipes

Gate: `just q-check`. Prefix table (one prefix per concern, see the HQ practices on justfile layout):

| Prefix | Meaning |
| --- | --- |
| `q-` | quality: `q-fmt`, `q-lint`, `q-types`, `q-test`, `q-py`, `q-rust`, `q-check` (the gate: `q-py` + `q-rust`) |

The root `justfile` imports `just/*.just`.

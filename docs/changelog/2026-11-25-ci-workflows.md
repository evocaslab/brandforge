# ci-workflows: check and release workflows

Request: R-2611251011-e526 (item B-261124-public-workflows, from R-2611240152-8d82).

- `.github/workflows/check.yml`: `just q-check` on push to `main` and on pull requests.
- `.github/workflows/release.yml`: on a `v*` tag, the gate, `uv build`, `SHA256SUMS`, a build provenance attestation
  and a workflow artifact. No publish step until the maintainer decides.
- Actions pinned by SHA, read-only default token, GitHub-hosted runners only.

# macOS release binaries are cross-built on Linux (R-2612280904-e0e4)

`release.yml` builds `x86_64-apple-darwin` and `aarch64-apple-darwin` on `ubuntu-24.04` with `cargo-zigbuild` and Zig
(pinned by hash in `.github/zigbuild/requirements.txt`), so a release does not wait for a hosted macOS runner. The
targets, archive names, checksums and attestations are unchanged; the minimum macOS stays 10.12 (Intel) and 11.0
(Apple Silicon). The macOS binary can no longer be started in the job: the arm64 one is checked for its code signature.

# 2026-12-27: brand files are replaced in one step

`brand.yaml` (`migrate`, `dev`, `upgrade`), the files of `init` and `build`, and the `install:` copies were written in
place, so a crash or a full disk could leave half a file, in `install:` even half a file of the app's own. They are now
written to a temporary file beside the target and renamed over it (`src/safe_write.rs`). A link is still followed, an
existing file keeps its permissions and a read-only one is still refused.

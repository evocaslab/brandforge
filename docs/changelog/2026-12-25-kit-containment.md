# Kit paths stay inside the kit, and eleven related fixes

`build`, `book` and `frames` read a master through the same containment rule as `check`: a path in `brand.yaml` that
leaves the kit and its family folders is refused. `family-update` refuses to write through a link that leads out of the
vendored family folder.

Also fixed: inherited files from inside a relative kit folder, `potrace` traces and punctuation in names
(`init --from-image`, `init --from`), `migrate` and `description`, a declared animated favicon, `readme-logo` on a
lockup with only a `viewBox`, `resolve` on an outlined lockup, the contrast check of a `small-mark`-only kit and the
`report` status of a broken kit. The list per command is in [CHANGELOG.md](../../CHANGELOG.md).

What to do: a kit that pointed outside itself has to copy the file in. A kit whose only mark is a `small-mark` may now
get `mark-contrast`.

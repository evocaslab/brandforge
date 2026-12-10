"""The `brandforge agent-help` page: plain text for AI agents, under 150 lines."""

AGENT_HELP = """\
brandforge: check and build the brand files of an app from brand/brand.yaml and its master SVGs. No network.

COMMANDS
  brandforge init DIR [--from APP]
      Create DIR/brand/ with a sample brand.yaml and master SVG slots; --from guesses them from an existing app.
  brandforge check DIR [--strict] [--json]
      Validate the kit: schema, contrast in light and dark, assets, SVG rules, reduced motion, colour vision, stale
      generated files. Read-only. --strict turns warnings into a failure.
  brandforge build DIR [--check]
      Write brand/generated/ (tokens, SVG variants, favicon, PNG/ICO when resvg is installed). Only changed bytes
      are written. --check writes nothing and lists stale files.
  brandforge frames DIR [--out D] [--count N]
      Write one frame sheet per animation (D/<asset id>.html, default brandforge-frames/): frames at even times and
      the still frame, to review motion in a browser. An animation's still: end|SECONDS picks that frame.
  brandforge book DIR [--out F] [--fragment F] [--folio D]
      Write the one-file brand book (no network), an embeddable fragment, or a folio fragment pair into D.
  brandforge migrate DIR [--dry-run] [--json]
      Rewrite brand.yaml from schema 1 to schema 2 (pre-release). --dry-run prints the diff only.
  brandforge resolve FORM SIZE THEME [--reduced-motion] [--dir D] [--json]
      Print the kit-relative file to show for a form, a size in px and a theme. Read-only.
  brandforge report REGISTRY [--repos-root D] [--json]
      Read-only: which repos of an HQ registry have a kit, and its status.
  brandforge formats [--json]
      List the export formats (DTCG tokens.json is always on; opt-in ones are named under `exports:` in brand.yaml,
      schema 2: `outputs.exports`): spec and version, outputs, a note. Read-only, needs no kit.
  brandforge dev add-item|add-variant|comment|set-status DIR ...
      Edit the development: block of brand.yaml (the book's Explorations tab).
  brandforge agent-help
      This page.
  brandforge --version
      Name and version.

EXIT CODES
  0  ok
  1  findings or failure (check found a problem, build --check found stale files, resolve found no file,
     migrate or build could not finish, a dev edit was refused)
  2  usage error: no kit in DIR, a brand.yaml that does not load (resolve, book), init refused, a bad argument

JSON (schema_version {json_schema_version}; a key removed, renamed or retyped bumps it, a new key does not)
  check --json:   {{"schema_version", "ok", "errors", "warnings",
                   "findings": [{{"code", "severity" (error | warning), "message", "where"}}],
                   "contrast": [{{"theme", "fg", "bg", "fg_hex", "bg_hex", "kind", "level", "ratio", "required",
                                 "passes_declared", "passes_aa", "passes_aaa"}}]}}
  resolve --json: {{"schema_version", "path", "form", "id"}}; {{"schema_version", "path": null}} when nothing fits
  report --json:  {{"schema_version", "summary": {{"repos", "cloned", "web_apps", "with_kit", "web_apps_with_kit",
                   "clean"}}, "repos": [{{"repo", "clone", "web", "status", "kits": [{{"path", "profile", "status",
                   "errors", "warnings", "missing_forms", "missing_files", "stale", "problems"}}]}}]}}
  migrate --json: {{"schema_version", "file", "from", "to", "already_schema_2", "dry_run", "written", "diff"}}
  formats --json: {{"schema_version", "formats": [{{"name", "spec", "spec_version", "url", "always_on", "outputs",
                   "note"}}]}}

NOTES
  brand.yaml, the masters and the registry are read as data. Generated output is deterministic.
  init, build, book, migrate and dev write files; check, resolve, report, formats and agent-help never do.
"""

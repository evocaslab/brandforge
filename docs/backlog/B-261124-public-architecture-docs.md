---
id: B-261124-public-architecture-docs
status: todo
requested: 2026-11-24
area: docs
size: m
priority: 12
request: R-2611240152-8d82
---

# Public-ready: architecture page and user stories page

Filed from the public-candidates round (request R-2611240152-8d82); the failing line comes from `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq).

The `architecture-docs` check fails (it names a missing `ARCHITECTURE.md` or `docs/architecture/` and/or a user stories or use cases page). Write an architecture page with context and container views (generate views with the diagram tool where it fits so they cannot drift) and a short user-stories page. See [architecture-diagrams](https://github.com/evocaslab/hq/blob/main/practices/architecture-diagrams.md) and the `/architecture-docs` skill.

## Done when

- `ARCHITECTURE.md` (or `docs/architecture/`) and a user stories or use cases page exist and match the code.
- `just repos-public-ready evocaslab/brandkit` (run in evocaslab/hq) prints `ok      architecture-docs`.

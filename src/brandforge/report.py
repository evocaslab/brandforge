"""`brandforge report <registry>`: which repos of an HQ registry have a brand kit, and in what state.

Read-only: it reads the registry YAML and each clone, and never writes anywhere.
"""

import os
import re
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Literal, cast

import yaml

from .build import build
from .check import run_check
from .config import BRAND_FILE, GENERATED_DIR, ConfigError, load_brand
from .jsonout import JSON_SCHEMA_VERSION
from .profiles import MUST_HAVES

SKIP_DIRS = frozenset(
    {"node_modules", ".git", ".venv", "target", ".worktrees", "dist", "build", "__pycache__", "templates"}
)
MAX_DEPTH = 5
WEB_TAGS = frozenset({"vue", "web", "react", "svelte", "html", "frontend", "nuxt", "next"})
_URL = re.compile(r"[:/]([^/:]+)/([^/]+?)(?:\.git)?/?$")

type Status = Literal["ok", "warnings", "errors", "invalid", "no-kit", "not-cloned"]


@dataclass
class KitReport:
    path: str
    profile: str | None = None  # `profile:` of brand.yaml; None when the file does not load
    status: Status = "ok"
    errors: int = 0
    warnings: int = 0
    missing_forms: list[str] = field(default_factory=list)
    missing_files: list[str] = field(default_factory=list)
    stale: list[str] = field(default_factory=list)
    problems: list[str] = field(default_factory=list)


@dataclass
class RepoReport:
    repo: str  # owner/name
    clone: str | None
    web: bool
    kits: list[KitReport] = field(default_factory=list)

    @property
    def status(self) -> Status:
        if self.clone is None:
            return "not-cloned"
        if not self.kits:
            return "no-kit"
        order: list[Status] = ["invalid", "errors", "warnings", "ok"]
        found = {kit.status for kit in self.kits}
        return next(s for s in order if s in found)


def registry_files(registry: Path) -> list[Path]:
    """The YAML files of a registry: a file as given, or `work.yaml`/`personal.yaml` of a directory."""
    if registry.is_file():
        return [registry]
    for base in (registry / "shared", registry):
        found = [base / name for name in ("work.yaml", "personal.yaml") if (base / name).is_file()]
        if found:
            return found
    msg = f"no work.yaml or personal.yaml in {registry} or {registry / 'shared'}"
    raise FileNotFoundError(msg)


def default_repos_root(registry: Path) -> Path:
    """`repos/` of the HQ checkout that holds the registry (the nearest ancestor with a `repos` directory)."""
    for parent in registry.resolve().parents:
        if (parent / "repos").is_dir():
            return parent / "repos"
    return registry.resolve().parent / "repos"


def read_registry(files: list[Path]) -> list[tuple[str, list[str]]]:
    """`(owner/name, tags)` for every repo entry of the files."""
    out: list[tuple[str, list[str]]] = []
    for file in files:
        document: object = yaml.safe_load(file.read_text(encoding="utf-8"))
        if not isinstance(document, dict):
            continue
        entries: object = document.get("repos")  # pyright: ignore[reportUnknownMemberType, reportUnknownVariableType]
        if not isinstance(entries, list):
            continue
        for entry in entries:  # pyright: ignore[reportUnknownVariableType]
            if not isinstance(entry, dict):
                continue
            url: object = entry.get("url")  # pyright: ignore[reportUnknownMemberType, reportUnknownVariableType]
            tags: object = entry.get("tags") or []  # pyright: ignore[reportUnknownMemberType, reportUnknownVariableType]
            match = _URL.search(url) if isinstance(url, str) else None
            if match is None:
                continue
            tag_list = [str(t) for t in cast("list[object]", tags)] if isinstance(tags, list) else []
            out.append((f"{match.group(1)}/{match.group(2)}", tag_list))
    return out


def _walk(root: Path) -> list[Path]:
    """Directories under `root` (bounded depth, no vendor or build directories), shallowest first."""
    found: list[Path] = []
    base_depth = len(root.parts)
    for current, dirs, _files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        if len(Path(current).parts) - base_depth >= MAX_DEPTH:
            dirs[:] = []
        found.append(Path(current))
    return sorted(found, key=lambda p: (len(p.parts), str(p)))


def find_kits(clone: Path) -> list[Path]:
    return [d for d in _walk(clone) if (d / BRAND_FILE).is_file()]


def is_web(clone: Path, tags: list[str]) -> bool:
    if WEB_TAGS & set(tags):
        return True
    return any((d / "index.html").is_file() or (d / "package.json").is_file() for d in _walk(clone)[:200])


def inspect_kit(kit: Path, clone: Path) -> KitReport:
    result = KitReport(path=kit.relative_to(clone).as_posix() or ".")
    try:
        brand = load_brand(kit)
    except ConfigError as exc:
        result.status = "invalid"
        result.problems = exc.problems
        return result
    found = run_check(kit)
    result.errors, result.warnings = len(found.errors), len(found.warnings)
    result.profile = brand.profile
    must = MUST_HAVES[brand.profile]
    forms = {asset.form for asset in brand.assets}
    result.missing_forms = [form for form in must.forms if form not in forms]
    result.missing_files = [name for name in must.files if not (kit / GENERATED_DIR / name).is_file()]
    try:
        # Text files only: PNG bytes depend on the resvg version, so they are never called stale here.
        result.stale = sorted(build(kit, brand, dry=True, resvg_finder=lambda: None).stale)
    except (OSError, ConfigError) as exc:
        result.problems.append(str(exc))
    if result.errors:
        result.status = "errors"
    elif result.warnings or result.missing_forms or result.missing_files or result.stale:
        result.status = "warnings"
    return result


def make_report(registry: Path, repos_root: Path | None = None) -> list[RepoReport]:
    root = repos_root or default_repos_root(registry)
    out: list[RepoReport] = []
    for name, tags in read_registry(registry_files(registry)):
        clone = root / name
        if not clone.is_dir():
            out.append(RepoReport(name, None, web=bool(WEB_TAGS & set(tags))))
            continue
        item = RepoReport(name, str(clone), web=is_web(clone, tags))
        item.kits = [inspect_kit(kit, clone) for kit in find_kits(clone)]
        out.append(item)
    return out


def summary(items: list[RepoReport]) -> dict[str, int]:
    cloned = [i for i in items if i.clone is not None]
    return {
        "repos": len(items),
        "cloned": len(cloned),
        "web_apps": sum(1 for i in cloned if i.web),
        "with_kit": sum(1 for i in cloned if i.kits),
        "web_apps_with_kit": sum(1 for i in cloned if i.web and i.kits),
        "clean": sum(1 for i in cloned if i.status == "ok"),
    }


def to_dict(items: list[RepoReport]) -> dict[str, object]:
    return {
        "schema_version": JSON_SCHEMA_VERSION,
        "summary": summary(items),
        "repos": [{**asdict(i), "status": i.status} for i in items],
    }


def to_text(items: list[RepoReport]) -> str:
    lines: list[str] = []
    for item in sorted(items, key=lambda i: (i.status != "ok", i.status, i.repo)):
        if not item.kits:
            lines.append(f"{item.repo}: {item.status}{' (web app)' if item.web else ''}")
            continue
        for kit in item.kits:
            profile = kit.profile or "-"
            lines.append(
                f"{item.repo}: {kit.status} (kit {kit.path}, profile {profile}, "
                f"{kit.errors} errors, {kit.warnings} warnings)"
            )
            lines.extend(f"    problem: {p}" for p in kit.problems)
            if kit.missing_forms:
                lines.append(f"    missing forms: {', '.join(kit.missing_forms)}")
            if kit.missing_files:
                lines.append(f"    missing files: {', '.join(kit.missing_files)}")
            if kit.stale:
                lines.append(f"    stale: {', '.join(kit.stale)}")
    s = summary(items)
    lines.append(
        f"{s['repos']} repos, {s['cloned']} cloned, {s['web_apps']} web apps, "
        f"{s['with_kit']} with a kit ({s['web_apps_with_kit']} of the web apps), {s['clean']} clean"
    )
    return "\n".join(lines)

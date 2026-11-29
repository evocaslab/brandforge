"""`extends:` family kits (B-261129-extends-family-kits): merge rules, the chain, inherited paths, end to end."""

import shutil
from pathlib import Path

import pytest
from typer.testing import CliRunner

from brandforge import config, inherit
from brandforge.banner import BANNER_FILE
from brandforge.build import build, plan
from brandforge.check import run_check
from brandforge.cli import app
from brandforge.config import BRAND_FILE, ConfigError, FontFile, load_brand, parse_brand
from brandforge.inherit import ExtendsError, Resolved, merge, rebase, resolve
from brandforge.legal import reuse_snippet
from brandforge.migrate import MigrateError, migrate
from brandforge.scaffold import init_kit

runner = CliRunner()

MERGE_VECTORS: list[tuple[str, object, object, object]] = [
    ("map merge by key", {"a": 1, "b": 2}, {"b": 3, "c": 4}, {"a": 1, "b": 3, "c": 4}),
    ("scalar replaces", {"a": "x"}, {"a": "y"}, {"a": "y"}),
    ("list replaces, no append", {"a": [1, 2]}, {"a": [3]}, {"a": [3]}),
    ("null unsets a key", {"a": 1, "b": 2}, {"b": None}, {"a": 1}),
    ("null of an absent key", {"a": 1}, {"z": None}, {"a": 1}),
    (
        "nested maps merge recursively",
        {"roles": {"primary": {"light": "#000000", "dark": "#FFFFFF"}, "paper": {"light": "#FFFFFF"}}},
        {"roles": {"primary": {"light": "#111111"}}},
        {"roles": {"primary": {"light": "#111111", "dark": "#FFFFFF"}, "paper": {"light": "#FFFFFF"}}},
    ),
    ("nested null unsets", {"a": {"b": 1, "c": 2}}, {"a": {"c": None}}, {"a": {"b": 1}}),
    ("a map replaces a scalar", {"a": 1}, {"a": {"b": 2}}, {"a": {"b": 2}}),
    ("a scalar replaces a map", {"a": {"b": 2}}, {"a": 1}, {"a": 1}),
    ("a new subtree drops its nulls", {}, {"a": {"b": None, "c": 1}}, {"a": {"c": 1}}),
    ("list of maps replaces whole", {"a": [{"x": 1}]}, {"a": [{"y": 2}]}, {"a": [{"y": 2}]}),
    ("empty override keeps the base", {"a": 1}, {}, {"a": 1}),
]


@pytest.mark.parametrize(
    ("base", "override", "expected"), [v[1:] for v in MERGE_VECTORS], ids=[v[0] for v in MERGE_VECTORS]
)
def test_merge_vectors(base: object, override: object, expected: object) -> None:
    before = repr(base)
    assert merge(base, override) == expected
    assert repr(base) == before  # pure: the inputs are not changed


def test_constants_match_config() -> None:
    assert inherit.GENERATED_DIR == config.GENERATED_DIR
    assert inherit.SCHEMA_GROUPED == config.SCHEMA_GROUPED


def test_rebase_every_path_field_schema_1() -> None:
    document: dict[str, object] = {
        "schema": 1,
        "assets": [{"id": "mark", "path": "masters/mark.svg", "dark_path": "masters/dark.svg"}],
        "fonts": {"sans": {"license_file": "legal/OFL.txt", "files": [{"path": "fonts/a.woff2"}]}},
        "legal": {"license_file": "legal/arr.txt", "assets": {"mark": {"license_file": "legal/m.txt"}}},
        "book": {
            "downloads": [{"path": "masters/mark.svg"}, {"path": "generated/mark-mono.svg"}],
            "sections": [{"id": "voice", "files": {"en": "book/voice.en.md"}}],
        },
        "development": {"items": [{"variants": [{"path": "dev/a.svg"}, {"text": "Name"}]}]},
    }
    out = rebase(document, 1, "../family")
    assert out["assets"] == [
        {"id": "mark", "path": "../family/masters/mark.svg", "dark_path": "../family/masters/dark.svg"}
    ]
    assert out["fonts"] == {
        "sans": {"license_file": "../family/legal/OFL.txt", "files": [{"path": "../family/fonts/a.woff2"}]}
    }
    assert out["legal"] == {
        "license_file": "../family/legal/arr.txt",
        "assets": {"mark": {"license_file": "../family/legal/m.txt"}},
    }
    assert out["book"] == {
        "downloads": [{"path": "../family/masters/mark.svg"}, {"path": "generated/mark-mono.svg"}],
        "sections": [{"id": "voice", "files": {"en": "../family/book/voice.en.md"}}],
    }
    assert out["development"] == {
        "items": [{"variants": [{"path": "../family/dev/a.svg"}, {"text": "Name"}]}]
    }
    assert document["assets"] == [{"id": "mark", "path": "masters/mark.svg", "dark_path": "masters/dark.svg"}]


def test_rebase_schema_2_fonts_and_odd_values() -> None:
    document: dict[str, object] = {
        "tokens": {"type": {"families": {"sans": {"files": [{"path": "fonts/a.woff2"}]}}}},
        "assets": [{"path": "/abs.svg"}, {"path": "https://x.test/a.svg"}, {"path": 5}, "junk"],
    }
    out = rebase(document, 2, "fam")
    assert out["tokens"] == {"type": {"families": {"sans": {"files": [{"path": "fam/fonts/a.woff2"}]}}}}
    assert out["assets"] == [{"path": "/abs.svg"}, {"path": "https://x.test/a.svg"}, {"path": 5}, "junk"]
    assert rebase(document, 2, ".") == document


ROOT = Path("/repo")


def _reader(files: dict[str, dict[str, object]]) -> inherit.Reader:
    def read(path: Path) -> dict[str, object]:
        key = path.relative_to(ROOT).as_posix()
        if key not in files:
            raise FileNotFoundError(2, "No such file or directory")
        return files[key]

    return read


def _resolve(files: dict[str, dict[str, object]], start: str = "app/brand/brand.yaml") -> Resolved:
    return resolve(files[start], ROOT / start, ROOT, _reader(files))


def test_chain_of_three() -> None:
    files: dict[str, dict[str, object]] = {
        "core/brand.yaml": {"schema": 1, "a": 1, "b": {"x": 1, "y": 1}, "assets": [{"path": "m.svg"}]},
        "family/brand.yaml": {"schema": 1, "extends": "../core/brand.yaml", "b": {"y": 2}, "c": [1]},
        "app/brand/brand.yaml": {"schema": 1, "extends": "../../family/brand.yaml", "c": [2], "a": None},
    }
    resolved = _resolve(files)
    assert resolved.document == {
        "schema": 1,
        "extends": "../../family/brand.yaml",
        "b": {"x": 1, "y": 2},
        "assets": [{"path": "../../core/m.svg"}],
        "c": [2],
    }
    assert resolved.family_dirs == ("../../family", "../../core")


def test_no_extends_is_unchanged() -> None:
    files: dict[str, dict[str, object]] = {"app/brand/brand.yaml": {"schema": 1, "a": 1}}
    assert _resolve(files) == Resolved({"schema": 1, "a": 1}, ())


def test_family_in_the_same_directory_adds_no_family_dir() -> None:
    files: dict[str, dict[str, object]] = {
        "app/family.yaml": {"schema": 1, "assets": [{"path": "m.svg"}]},
        "app/brand.yaml": {"schema": 1, "extends": "family.yaml"},
    }
    resolved = _resolve(files, "app/brand.yaml")
    assert resolved.family_dirs == ()
    assert resolved.document["assets"] == [{"path": "m.svg"}]


ERROR_VECTORS: list[tuple[str, dict[str, dict[str, object]], str]] = [
    (
        "cycle",
        {
            "app/brand/brand.yaml": {"schema": 1, "extends": "../a.yaml"},
            "app/a.yaml": {"schema": 1, "extends": "b.yaml"},
            "app/b.yaml": {"schema": 1, "extends": "a.yaml"},
        },
        "cycle: app/a.yaml -> app/b.yaml -> app/a.yaml",
    ),
    ("self cycle", {"app/brand/brand.yaml": {"schema": 1, "extends": "brand.yaml"}}, "cycle"),
    ("missing parent", {"app/brand/brand.yaml": {"schema": 1, "extends": "../nope.yaml"}}, "cannot be read"),
    ("URL", {"app/brand/brand.yaml": {"schema": 1, "extends": "https://example.test/b.yaml"}}, "URL"),
    ("absolute", {"app/brand/brand.yaml": {"schema": 1, "extends": "/etc/brand.yaml"}}, "absolute"),
    ("drive", {"app/brand/brand.yaml": {"schema": 1, "extends": "C:\\brand.yaml"}}, "drive letter"),
    ("not a string", {"app/brand/brand.yaml": {"schema": 1, "extends": 3}}, "relative path"),
    ("empty", {"app/brand/brand.yaml": {"schema": 1, "extends": " "}}, "relative path"),
    (
        "leaves the repository",
        {"app/brand/brand.yaml": {"schema": 1, "extends": "../../../elsewhere/brand.yaml"}},
        "leaves the repository",
    ),
    (
        "schema mismatch",
        {
            "app/brand/brand.yaml": {"schema": 2, "extends": "../f.yaml"},
            "app/f.yaml": {"schema": 1},
        },
        "must use the same schema version",
    ),
]


@pytest.mark.parametrize(
    ("files", "message"), [v[1:] for v in ERROR_VECTORS], ids=[v[0] for v in ERROR_VECTORS]
)
def test_chain_errors(files: dict[str, dict[str, object]], message: str) -> None:
    with pytest.raises(ExtendsError, match=message):
        _resolve(files)


# --- end to end over real kits -------------------------------------------------------------------------------


def _family(tmp_path: Path) -> Path:
    """A fresh `brandforge init` kit at <tmp>/family (brand.yaml, masters, fonts, legal, book files)."""
    init_kit(tmp_path)
    family = tmp_path / "family"
    shutil.move(tmp_path / "brand", family)
    return family


def _child(tmp_path: Path, body: str, name: str = "lib") -> Path:
    kit = tmp_path / name
    kit.mkdir()
    (kit / BRAND_FILE).write_text(body, encoding="utf-8")
    return kit


LIBRARY = (
    "schema: 1\nname: {en: Example Lib, uk: Приклад Бібл}\nprofile: library\nextends: ../family/brand.yaml\n"
)


def test_library_kit_with_only_name_and_extends_builds_a_banner(tmp_path: Path) -> None:
    _family(tmp_path)
    kit = _child(tmp_path, LIBRARY)
    brand = load_brand(kit)
    assert brand.profile == "library"
    assert brand.name["en"] == "Example Lib"
    assert brand.family_dirs == ("../family",)
    assert brand.assets[0].path == "../family/masters/mark.svg"
    svg = plan(kit, brand).texts[BANNER_FILE]
    assert "<text" not in svg
    assert svg.count("<path ") == 2  # the name and the tagline, drawn from the family's font
    assert 'aria-label="Example Lib"' in svg
    build(kit, brand, resvg_finder=lambda: None)
    assert (kit / BANNER_FILE).is_file()
    assert not (tmp_path / "family" / "generated").exists()  # output goes to the child kit only
    assert not build(kit, load_brand(kit), resvg_finder=lambda: None).written  # idempotent
    report = run_check(kit)
    assert report.errors == [], report.errors


def test_inherited_files_are_found_by_check_and_reuse(tmp_path: Path) -> None:
    _family(tmp_path)
    kit = _child(tmp_path, LIBRARY)
    brand = load_brand(kit)
    snippet = reuse_snippet(brand)
    assert snippet is not None
    assert '"family/masters/mark.svg"' in snippet  # normalised from brand/../family/...
    (tmp_path / "family" / "fonts" / "inter-semibold-subset.woff2").unlink()
    codes = [f.code for f in run_check(kit).errors]
    assert "font-file-missing" in codes


def test_child_overrides_and_unsets(tmp_path: Path) -> None:
    _family(tmp_path)
    kit = _child(
        tmp_path,
        LIBRARY + "legal: null\nroles:\n  primary: {light: '#123456'}\nbudgets: {svg_bytes: 9000}\n",
    )
    brand = load_brand(kit)
    assert brand.legal is None
    assert brand.roles["primary"].light == "#123456"
    assert brand.roles["primary"].dark != "#123456"  # the family's dark value stays
    assert brand.budgets.svg_bytes == 9000
    assert "licence-missing" in [f.code for f in run_check(kit).warnings]


def test_child_paths_stay_relative_to_the_child(tmp_path: Path) -> None:
    _family(tmp_path)
    own = "assets:\n  - {id: mark, form: mark, path: own.svg}\nbook: null\nlegal: null\ndevelopment: null\n"
    kit = _child(tmp_path, LIBRARY + own)
    shutil.copyfile(tmp_path / "family" / "masters" / "mark.svg", kit / "own.svg")
    brand = load_brand(kit)
    assert [a.path for a in brand.assets] == ["own.svg"]  # lists replace whole


def test_merged_result_is_validated(tmp_path: Path) -> None:
    _family(tmp_path)
    kit = _child(tmp_path, LIBRARY + "colour: oops\n")
    with pytest.raises(ConfigError, match="colour"):
        load_brand(kit)
    kit2 = _child(tmp_path, LIBRARY + "pairs: [{fg: nope, bg: paper}]\n", "lib2")
    with pytest.raises(ConfigError, match="unknown role 'nope'"):
        load_brand(kit2)


def test_check_reports_and_build_refuses_a_broken_chain(tmp_path: Path) -> None:
    kit = _child(tmp_path, "schema: 1\nextends: ../missing/brand.yaml\n")
    report = run_check(kit)
    assert [f.code for f in report.errors] == ["config-invalid"]
    assert "extends:" in report.errors[0].message
    result = runner.invoke(app, ["build", str(kit)])
    assert result.exit_code != 0
    assert not (kit / "generated").exists()


def test_parent_outside_the_repository(tmp_path: Path) -> None:
    _family(tmp_path)
    repo = tmp_path / "repo"
    (repo / ".git").mkdir(parents=True)
    kit = repo / "brand"
    kit.mkdir()
    (kit / BRAND_FILE).write_text("schema: 1\nextends: ../../family/brand.yaml\n", encoding="utf-8")
    with pytest.raises(ConfigError, match="leaves the repository"):
        load_brand(kit)


def test_bad_family_yaml(tmp_path: Path) -> None:
    (tmp_path / "family.yaml").write_text("- a list\n", encoding="utf-8")
    kit = _child(tmp_path, "schema: 1\nextends: ../family.yaml\n")
    with pytest.raises(ConfigError, match="must be a mapping"):
        load_brand(kit)


def test_extends_needs_the_file_path() -> None:
    with pytest.raises(ConfigError, match="read from its path"):
        parse_brand("schema: 1\nextends: ../family/brand.yaml\n")


def test_font_paths_into_a_family_dir_only_with_extends() -> None:
    with pytest.raises(ValueError, match="stay inside"):
        FontFile(path="../family/fonts/a.woff2")
    context = {config.FAMILY_DIRS: ("../family",)}
    assert FontFile.model_validate({"path": "../family/fonts/a.woff2"}, context=context).path
    with pytest.raises(ValueError, match="stay inside"):
        FontFile.model_validate({"path": "../family/../x/a.woff2"}, context=context)
    with pytest.raises(ValueError, match="stay inside"):
        FontFile.model_validate({"path": "../other/a.woff2"}, context=context)


def test_schema_2_child_and_family(tmp_path: Path) -> None:
    family = _family(tmp_path)
    migrate(family)
    kit = _child(tmp_path, "schema: 2\nprofile: library\nextends: ../family/brand.yaml\n")
    brand = load_brand(kit)
    assert brand.extends == "../family/brand.yaml"
    assert "../family/fonts/inter-semibold-subset.woff2" in [f.path for f in brand.fonts["sans"].files]
    assert plan(kit, brand).texts[BANNER_FILE].count("<path ") == 2
    mixed = _child(tmp_path, LIBRARY, "mixed")
    with pytest.raises(ConfigError, match="same schema version"):
        load_brand(mixed)


def test_migrate_refuses_a_kit_with_extends(tmp_path: Path) -> None:
    _family(tmp_path)
    kit = _child(tmp_path, LIBRARY)
    with pytest.raises(MigrateError, match="extends"):
        migrate(kit)

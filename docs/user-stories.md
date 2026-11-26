# User stories

Reviewed against the code on 2026-11-26.

Who uses brandforge and what they need. One entry per goal, the Given/When/Then lines that confirm it, and the tests
that prove it; `dossier check stories` checks the form. Names are synthetic. Status: `built` (every line names a test
that exists), `partial`, `planned`, `gap`.

## Index

| Id | Goal | Actor | Status |
| --- | --- | --- | --- |
| US-1 | start a brand kit | developer of an app | built |
| US-2 | start the kit from an existing app | developer with an existing app | built |
| US-3 | generate the brand files the app imports | developer of an app | built |
| US-4 | know which file to show | developer of an app | built |
| US-5 | the same toolchain on every machine | developer of an app | partial |
| US-6 | fail the build on a brand problem | maintainer or CI | built |
| US-7 | catch a stale generated file before merge | maintainer or CI | built |
| US-8 | see the brand state of many repos | maintainer of many repos | built |
| US-9 | review every asset in one offline page | designer | built |
| US-10 | keep open design choices in git | designer | built |
| US-11 | read the brand rules without developer parts | client | built |
| US-12 | a brand that works with colour-vision deficiency and reduced motion | user of the app | built |
| US-13 | embed the brand book in another page | website owner | built |
| US-14 | let an AI agent use brandforge | AI coding agent | built |

## US-1: start a brand kit

```yaml
schema: 1
id: US-1
actor: developer of an app
goal: start a brand kit
why: so that my app gets a sample brand/ kit to fill in
status: built
accept:
  - gwt: Given an app without a kit, when I run brandforge init ., then brand/ holds a sample brand.yaml and master SVGs, and a second init refuses to overwrite them.
    test: test_cli_init_then_refuses_second_time
proof:
  cmd: brandforge init .
```

## US-2: start the kit from an existing app

```yaml
schema: 1
id: US-2
actor: developer with an existing app
goal: start the kit from an existing app
why: so that the kit starts from my favicon, logo, manifest and colours, and I see what was guessed
status: built
accept:
  - gwt: Given an app with a favicon, a logo and a theme colour, when I run brandforge init . --from <app>, then the kit takes them and the guesses are printed.
    test: test_init_from_guesses_assets_and_colours
  - gwt: Given an empty app, when I run init --from, then the sample kit is kept.
    test: test_init_from_an_empty_app_keeps_the_sample
proof:
  cmd: brandforge init . --from .
```

## US-3: generate the brand files the app imports

```yaml
schema: 1
id: US-3
actor: developer of an app
goal: generate the brand files the app imports
why: so that colour tokens, dark and one-colour SVGs, the favicon and PNG/ICO icons come from one source
status: built
accept:
  - gwt: Given a valid kit, when I run brandforge build ., then tokens.css carries both theme mechanisms and tokens.json both themes.
    test: test_tokens_css_has_both_theme_mechanisms
  - gwt: Given a kit with masters, when build runs, then dark variants are remapped and the mono variant uses currentColor.
    test: test_variants_are_remapped_and_mono_uses_current_colour
  - gwt: Given a built kit, when build runs again, then nothing changes.
    test: test_second_run_changes_nothing
proof:
  cmd: brandforge build .
```

## US-4: know which file to show

```yaml
schema: 1
id: US-4
actor: developer of an app
goal: know which file to show
why: so that I pick the right file for a form, size and theme, including under reduced motion
status: built
accept:
  - gwt: Given the shared resolve vectors, when resolve runs on each, then it picks the expected file or none.
    test: test_resolve_vectors
  - gwt: Given a built kit, when I run brandforge resolve animated 64 dark --reduced-motion, then it prints the still dark file.
    test: test_cli_resolve
proof:
  cmd: brandforge resolve favicon 32 dark
```

## US-5: the same toolchain on every machine

```yaml
schema: 1
id: US-5
actor: developer of an app
goal: the same toolchain on every machine
why: so that resvg and the locked dependencies are the same everywhere
status: partial
accept:
  - gwt: Given the Docker image, when I run build in it, then PNG and ICO files are written by the pinned resvg.
    test: test_build_writes_valid_pngs_and_ico
  - gwt: Given two machines, when both build the sample kit in the image, then the outputs are byte-equal.
proof:
  cmd: just docker-run build .
```

## US-6: fail the build on a brand problem

```yaml
schema: 1
id: US-6
actor: maintainer or CI
goal: fail the build on a brand problem
why: so that a low contrast pair, a missing asset, an external URL, an unguarded animation or hard-to-tell colours never merge
status: built
accept:
  - gwt: Given a kit, when brandforge check runs, then it exits 0 when clean, 1 on findings or under --strict with a warning, and 2 without a kit.
    test: test_cli_check_exit_codes
  - gwt: Given a pair below its contrast level, when check runs, then it is an error.
    test: test_low_contrast_pair_fails
  - gwt: Given a master with an external URL, a script or foreignObject, when check runs, then each is an error.
    test: test_external_url_script_and_foreign_object
  - gwt: Given an animated SVG without a reduced-motion block, when check runs, then it is flagged.
    test: test_hand_written_animation_without_reduced_motion_block
proof:
  cmd: brandforge check . --strict
```

## US-7: catch a stale generated file before merge

```yaml
schema: 1
id: US-7
actor: maintainer or CI
goal: catch a stale generated file before merge
why: so that the committed brand/generated/ always matches brand.yaml
status: built
accept:
  - gwt: Given an edit after a build, when brandforge build . --check runs, then it lists the stale files, writes nothing and exits 1.
    test: test_check_mode_lists_stale_files_and_writes_nothing
  - gwt: Given a fresh build, when build --check runs, then it exits 0.
    test: test_cli_build_and_build_check
proof:
  cmd: brandforge build . --check
```

## US-8: see the brand state of many repos

```yaml
schema: 1
id: US-8
actor: maintainer of many repos
goal: see the brand state of many repos
why: so that I see which repos have a kit, which must-have files are missing and which kits are stale
status: built
accept:
  - gwt: Given a registry with a repo that has a kit, when brandforge report runs, then it lists the kit and its missing files and changes nothing.
    test: test_report_finds_a_kit_and_is_read_only
  - gwt: Given a registry without kits, when report runs, then each repo is no-kit or not-cloned.
    test: test_report_without_kits
proof:
  cmd: brandforge report <registry> --json
```

## US-9: review every asset in one offline page

```yaml
schema: 1
id: US-9
actor: designer
goal: review every asset in one offline page
why: so that I see every asset on light and dark, at small sizes, with contrast, typography and animations
status: built
accept:
  - gwt: Given a kit, when brandforge book . runs, then the page loads nothing from the network.
    test: test_preview_is_self_contained
  - gwt: Given a kit in two languages, when the book is written, then it has both languages and every section.
    test: test_preview_has_both_languages_and_every_section
proof:
  cmd: brandforge book .
```

## US-10: keep open design choices in git

```yaml
schema: 1
id: US-10
actor: designer
goal: keep open design choices in git
why: so that candidates and their comments live in git and show in the Explorations tab
status: built
accept:
  - gwt: Given a brand.yaml without a development block, when a dev helper runs, then it adds the block and keeps the rest of the file.
    test: test_helpers_build_a_block_from_nothing_and_keep_the_rest_of_the_file
  - gwt: Given variants of an item, when the book is written, then they sit on light and dark and the pick is marked.
    test: test_variants_sit_on_light_and_dark_and_the_pick_is_marked
proof:
  cmd: brandforge dev add-item . <id> --kind <kind> --title <title>
```

## US-11: read the brand rules without developer parts

```yaml
schema: 1
id: US-11
actor: client
goal: read the brand rules without developer parts
why: so that I see the brand rules and downloads without developer sections or file paths
status: built
accept:
  - gwt: Given a kit with audience client, when the book is written, then the developer parts are hidden.
    test: test_client_audience_hides_developer_parts
proof:
  cmd: brandforge book .
```

## US-12: a brand that works with colour-vision deficiency and reduced motion

```yaml
schema: 1
id: US-12
actor: user of the app
goal: a brand that works with colour-vision deficiency and reduced motion
why: so that key colours stay distinguishable and animations show a still frame
status: built
accept:
  - gwt: Given two roles that a simulation makes too close, when check runs, then it warns per simulation and theme.
    test: test_indistinct_roles_are_a_warning_per_simulation_and_theme
  - gwt: Given an animated asset, when build runs, then the SVG is guarded by prefers-reduced-motion.
    test: test_animated_svg_is_guarded_and_build_is_idempotent
proof:
  cmd: brandforge check .
```

## US-13: embed the brand book in another page

```yaml
schema: 1
id: US-13
actor: website owner
goal: embed the brand book in another page
why: so that the brand book sits inside another page without style leaks
status: built
accept:
  - gwt: Given a kit, when brandforge book . --fragment F runs, then the fragment CSS never applies outside its root.
    test: test_fragment_css_never_leaks_outside_the_root
  - gwt: Given a fragment, when it is read, then it loads nothing from the network.
    test: test_fragment_loads_nothing_from_the_network
proof:
  cmd: brandforge book . --fragment F
```

## US-14: let an AI agent use brandforge

```yaml
schema: 1
id: US-14
actor: AI coding agent
goal: let an AI agent use brandforge
why: so that an agent learns the commands, exit codes and JSON shapes without guessing
status: built
accept:
  - gwt: Given brandforge, when brandforge agent-help runs, then it names every command, the exit codes and the JSON schema_version in under 150 lines.
    test: test_cli_agent_help_names_every_command_and_the_json_contract
  - gwt: Given a kit, when check --json runs, then the output carries schema_version.
    test: test_cli_check_json
proof:
  cmd: brandforge agent-help
```

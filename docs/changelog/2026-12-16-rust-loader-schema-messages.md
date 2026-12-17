# Rust loader words schema errors like Python (R-2612152039-704d)

A kit that fails the JSON Schema now gets the same problem lines from the Rust loader as from Python, byte for byte:
`path: <message> (schema FILE #/schema/path)`. Values are shown with Python's `repr` (`'white'`, `None`, `True`,
`{'a': 1}`, floats as Python prints them), the text is `jsonschema`'s, the schema path leaves out `$ref`, an `anyOf`
shows the deepest non-null branch (first in Python's visiting order on a tie), and a `propertyNames` failure names the
object. Covered keywords: `type`, `required`, `additionalProperties`, `enum`, `const`, `pattern`, `minLength`,
`maxLength`, `minItems`, `maxItems`, `uniqueItems`, `minProperties`, `propertyNames`, `minimum`, `maximum`,
`exclusiveMinimum`, `anyOf`; a unit test fails when a schema gains a keyword outside that set. 43 loader vectors
(`tests/data/parity/loader.json`, recorded from Python before its removal) compare whole lines, and the `check` and
`dev` parity tests no longer skip them.

Known gaps: a string with an unassigned Unicode code point is shown unescaped (Python escapes it as `\x`/`\u`), since
std has no code point category table; `additionalProperties` ties inside an `anyOf` follow a Python `set`, whose order
is arbitrary, so Rust uses the schema's key order. YAML wording (`not valid YAML`) still differs by library.

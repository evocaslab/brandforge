"""The `--json` output contract shared by every command that has the flag."""

# The version of every `--json` output shape, as the `schema_version` key. Bump it on a breaking change: a key
# removed, renamed or retyped. A new key is not breaking.
JSON_SCHEMA_VERSION = 1

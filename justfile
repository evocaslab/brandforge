import 'just/quality.just'
import 'just/docker.just'
import 'just/release.just'

default:
    @just --list

# Ommascan public-profile scan; needs `ommascan` on PATH and OMMASCAN_RULES (findings: fix or record in docs/security.md)
[group('quality')]
q-ommascan:
    ommascan scan static . --rules "${OMMASCAN_RULES:?set OMMASCAN_RULES to the ommascan rules directory}" --preset public --format result

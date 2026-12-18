import 'just/quality.just'
import 'just/docker.just'
import 'just/release.just'

default:
    @just --list

# Bulwark public-profile scan; needs `bulwark` on PATH and BULWARK_RULES (findings: fix or record in docs/security.md)
[group('quality')]
q-bulwark:
    bulwark scan static . --rules "${BULWARK_RULES:?set BULWARK_RULES to the bulwark rules directory}" --preset public --format result

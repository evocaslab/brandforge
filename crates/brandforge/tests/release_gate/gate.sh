#!/usr/bin/env bash
# Stand-in for a repo's local gate record in release_gate.rs: exits FAKE_LOCAL_EXIT (no record by default).
set -euo pipefail
exit "${FAKE_LOCAL_EXIT:-1}"

# ci/self-hosted-runner: the check job runs on the org's self-hosted runners

Request: R-2611281418-978d.

- `check.yml` takes `runs-on` from the repo variable `RUNNER` (set to `["self-hosted","hq-ci"]`: evocaslab's ephemeral
  containerized runners), with `ubuntu-24.04` as the fallback when it is unset. The repo is private and the hosted
  minutes ran out, so the `check` job had stopped running. `release.yml` stays on hosted runners for now.

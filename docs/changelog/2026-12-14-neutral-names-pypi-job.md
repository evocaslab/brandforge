# docs/neutralize-private-names: neutral wording, gated PyPI job

Request R-2612141314-b331.

- Public docs no longer name private apps or link to private pages.
- `release.yml` has a PyPI job (trusted publishing, environment `pypi`) that runs only when the repo variable
  `PUBLISH_PYPI` is `true`, and the build refuses a tag that differs from the package version. Nothing is published yet.

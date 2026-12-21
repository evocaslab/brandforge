# A kit may have no mark (`assets: []`)

A library kit with no logo of its own (it carries the umbrella colours and the plain name) now passes `brandforge check`
with `assets: []`. The schema no longer demands at least one asset; `assets` stays a required key, so an empty list says
"no mark" on purpose. Commands that draw a mark (preview, brand book usage rules) still need an asset.

# Values: costs, and a product kit's own values

A value may carry `costs`: what is given up for it, one line per language; the brand book and the `design-md` export show
it. A kit with `extends:` lists 1-5 values of its own: inheritance drops the family's `values`, so they are implied and
never copied, and the brand book links to the family file. A brand without `extends:` still lists 3-5 (a list of 6 is
refused everywhere). Python and Rust loaders agree. R-2612141553-bc56, R-2612141855-eae4.

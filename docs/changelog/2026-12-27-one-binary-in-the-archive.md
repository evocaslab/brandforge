# A release archive half the size

In the release archives `evocaslab-brandforge` is now a link to `brandforge`, not a second copy of it. Measured on the
0.4.0 binary for x86_64 Linux: 11.6 MB to download and 33 MB unpacked before, 5.8 MB and 17 MB after.

What to do: nothing if you unpack the whole archive. If you copy only `evocaslab-brandforge` out of it, copy
`brandforge` and link the long name to it, or use `cp -L`.

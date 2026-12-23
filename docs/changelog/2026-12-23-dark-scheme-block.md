# A master's own dark-scheme block

- `brandforge check` accepts a role's `dark` value inside `@media (prefers-color-scheme: dark)` and reports any other
  colour there (`svg-colour-not-a-role`).
- The dark variant keeps that block as written instead of remapping its colours.

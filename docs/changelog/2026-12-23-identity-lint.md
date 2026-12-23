# Text rules for tagline, mission and vision

- `brandforge check` warns (so `--strict` fails), per language, on a tagline over 8 words, a tagline that repeats
  `description`, a mission or vision of more than one sentence and a mission over 35 words. Each finding names the field
  and the language.
- `description` (the descriptor) is a new optional field of a kit, localized like the tagline.

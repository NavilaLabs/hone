# StatusMark

Zeigt einen Zustand als Glyphe plus Wort in Mono; Farbe ist nur Verstärkung.

- `h-mark--done` ■, `--open` □, `--fail` ✕, `--skip` ⁄. Die Glyphe kommt aus CSS, das Wort steht im Text.
- Farbe nach Bedeutung: `--ok` für bindend oder bestanden, `--bad` für fehlgeschlagen, `--accent` für „deine Entscheidung“, `--muted` für übersprungen oder nicht bindend. Ohne Farbklasse: `ink`.
- `--struck` streicht durch: für `skipped` und berechnetes `superseded`.
- Das Wort ist der Protokollbegriff (`accepted`, `proposed`, `superseded`, `pass`, `fail`, `skipped`), optional mit Zusatz nach einem Mittelpunkt (`done · approved`, `skipped · no new terms`).
- Nie eine Glyphe ohne Wort, nie eine Farbe ohne Glyphe.

# Tag

Kurze Metadaten in Mono mit 1px-Rahmen: Attribute, Kind, Profil, Status-Abzeichen.

- **Default** (`h-tag`): Attribute als `key: value` (`type: feature`, `size: M`).
- **Inverted** (`--inverted`): das eine gewählte Merkmal, z. B. `profile: full`.
- **Muted** (`--muted`): Nebeninfo wie `config sha256:5be2…` oder die Ticket-ID.
- **Risk** (`--risk`): `risk: high` mit `bad`-Rahmen.
- **Binding** (`--binding`): `ACCEPTED · binding`, gefüllt in `ok`. Nur für bindenden Status.
- **Accent** (`--accent`, `--accent-outline`): `BLOCKING` bei Threads, `BLOCKED` bei Plugins. Versalien sind hier erlaubt, weil der Tag als Label wirkt.
- Tags sind nicht klickbar. Was filtert, ist ein Tab oder eine Checkbox.

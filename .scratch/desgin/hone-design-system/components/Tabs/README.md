# Tabs

Schaltet zwischen Teilmengen derselben Liste um, etwa Artefakte nach Kind.

- `role="tablist"` mit Buttons `role="tab"` und `aria-selected`. Pfeiltasten wechseln.
- Aktiv: Text `ink`, 600, 3px-Unterlinie in `ink` (`border-step`). Inaktiv: `ink-muted`, keine Linie.
- Anzahl in Mono hinter dem Namen.
- Die Tabs kommen aus Daten (`kinds` der Konfiguration), nicht aus dem Code. Ein Projekt ohne `test-plan` hat keinen Tab dafür.
- Tabs filtern; sie wechseln nie die Seite. Für Seiten gibt es die Navigation.

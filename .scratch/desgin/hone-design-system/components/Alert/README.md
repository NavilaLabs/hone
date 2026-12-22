# Alert

Meldet etwas, das eine Entscheidung braucht, mit 2px-Rahmen in `accent` und den Handlungen direkt daneben.

- **Alert** (`h-alert`, `role="alert"`): Titel (was ist passiert), Detail in Mono (Belege wie beide Hashes), Folge (*gate will not run*), rechts die Handlungen, primär zuletzt.
- **Finding** (`h-finding`): ein Befund eines Gates, 1px-Rahmen in `bad`. Zeile 1 Code (`error public-api/changed-without-decision`), Zeile 2 Nachricht in Inter, Zeile 3 Ort (`path#symbol`) gedämpft. Steht direkt unter der Zeile des Gates.
- Höchstens ein Alert pro Seite, oben im Inhalt. Mehr Probleme gehören in eine Tabelle.
- Kein Alert für Erfolg. Erfolg zeigt der Status, nicht eine Meldung.

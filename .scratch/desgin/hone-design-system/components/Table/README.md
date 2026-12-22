# Table

Die Hauptform für Listen: Artefakte, Gates, Events, Geräte, Befehle.

- Immer in `h-table-wrap` (1px-Rahmen, scrollt seitlich, wenn zu breit). Die Seite scrollt nie seitlich.
- Kopf auf `surface`, `ink-muted`, 500, Inter 13px. Zellen 12px / 14px Innenabstand, 1px-Linie unten.
- `h-table--data` setzt alle Zellen in Mono (Event log, Gates); einzelne Textspalten (Titel) gehen zurück auf Inter.
- Erste Spalte ist die ID als Link, fett, wenn die Zeile gewählt ist.
- Auswahl: `aria-selected="true"` färbt die Zeile `surface-2`. Im Event log ist die gewählte Zeile invertiert (`h-row--inverted`), weil das Detail daneben steht.
- Zahlen rechtsbündig (`h-num`), Zeiten gedämpft.
- Status steht als StatusMark in einer eigenen Spalte; bei Artefakten *Declared* und *Effective* nebeneinander.
- Fehlerzeilen zuerst sortieren, darunter ein ausgeklappter Befund (Alert › Finding) über alle Spalten.

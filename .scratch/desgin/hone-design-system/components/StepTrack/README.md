# StepTrack

Die Schritte eines Tickets nebeneinander, in der Reihenfolge des Profils, mit Zustand und dem aktuellen Schritt in `accent`.

- Eine Zelle pro Schritt: Nummer (Mono, gedämpft), Name (Inter 600), StatusMark.
- Die Oberkante (3px, `border-step`) trägt den Zustand: `ink` = done, `accent` + `surface`-Fläche = aktueller Schritt, `line` = offen, gestrichelt `ink-muted` = skipped.
- Übersprungene Schritte bleiben in der Reihe, durchgestrichen, mit Grund (`skipped · no new terms`).
- Die Nummerierung ist hier echte Information (Reihenfolge der Schritte), deshalb steht sie da.
- Der aktuelle Schritt zeigt, was ihn blockiert (`✕ 1 gate failing` in `bad`).
- Unter etwa 1000px brechen die Zellen in mehrere Reihen um, die Reihenfolge bleibt von links oben nach rechts unten.

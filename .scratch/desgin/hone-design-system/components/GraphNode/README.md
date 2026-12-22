# GraphNode

Ein Artefakt im Link-Graph, verbunden durch beschriftete Kanten.

- Knoten (`h-node`): Kind in Mono-Versalien gedämpft, ID in Mono fett, Titel, Status. 1px-Rahmen in `ink` auf `bg`.
- Gewählt (`--selected`): invertiert, 2px-Rahmen in `accent`, Kind-Zeile in `accent` mit „SELECTED“.
- Berechnet oder abgelöst (`--computed`): gestrichelter Rahmen, gedämpft. Die ID bleibt lesbar in `ink`.
- Kanten (`h-edge`): 2px in `ink`, Pfeilspitze als Dreieck, Label in Mono über der Linie. Die Pfeilrichtung folgt dem gespeicherten Vorwärtslink.
- Der Graph liegt auf `surface` mit Punktraster im 24px-Abstand (`h-graph`).
- Knoten sind einzeln platzierte Elemente, kein Bild, damit man sie auswählen und anspringen kann.

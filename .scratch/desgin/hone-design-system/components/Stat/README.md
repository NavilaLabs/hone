# Stat

Eine Reihe großer Zahlen als Zusammenfassung vor dem Detail, nur wo die Zahlen der Kern der Seite sind (Check run, Sync).

- Reihe in `h-stats`, Kacheln durch 1px-Linien getrennt, keine Abstände dazwischen.
- Label in Mono-Versalien gedämpft, Zahl im Stil `stat` (Mono 40px 700), Einheit kleiner und gedämpft (`2.4s`), optional eine Notiz darunter.
- `h-stat--bad`: der Exit-Code 1 als volle `bad`-Fläche. Das ist die einzige große Zustandsfläche im System. Exit 0 bleibt neutral, Exit 2 bekommt keinen Füllton, sondern einen Alert.
- Drei bis fünf Kacheln. Mehr gehören in eine Tabelle.

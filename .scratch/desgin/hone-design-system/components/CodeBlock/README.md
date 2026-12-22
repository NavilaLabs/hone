# CodeBlock

Zeigt Befehle, YAML und JSON genau so, wie man sie kopiert oder in Dateien findet.

- `h-code` auf `surface` mit 1px-Linie, Mono 13px, Zeilenhöhe 1.7, scrollt seitlich. `h-code--wrap` bricht lange IDs um (Event-Detail).
- Befehle beginnen mit `$` in `accent` (`h-code__prompt`), danach der vollständige Aufruf mit allen Optionen.
- In YAML sind Schlüssel gedämpft (`h-code__key`), der eine wichtige Wert (Event-Typ) in `accent`.
- Inline-Code im Fließtext: `h-code-inline` auf `surface-2`.
- Kein Syntax-Highlighting über diese zwei Farben hinaus. Daten sollen wie Daten aussehen.
- Neben jedem längeren Block steht *Copy* oder *Copy JSON*.

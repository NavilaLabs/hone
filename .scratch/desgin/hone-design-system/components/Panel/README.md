# Panel

Ein gerahmter Block mit Kopfleiste für Nebeninformation: Links, Review, Capabilities, Auswahlregeln.

- Kopfleiste (`h-panel__head`) auf `surface` in `label`-Schrift, optional mit einer kleinen Handlung rechts (*Copy JSON*).
- Inhalt entweder als Definitionsliste (`h-dl`: Schlüssel gedämpft links, Wert rechts, beide Mono) oder frei (`h-panel__body`).
- `h-panel--bad` mit `h-panel__head--bad` nur für ungültige Daten (ungültiges Event).
- Panels stehen in Seitenspalten oder in einem Raster mit 24px Abstand. Panels werden nicht verschachtelt.
- Berechnete Werte bekommen den Zusatz *(computed)* in `ink-muted`, z. B. *verified by*.

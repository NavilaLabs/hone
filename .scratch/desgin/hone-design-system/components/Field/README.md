# Field

Beschriftete Eingabe: Textfeld, Suche, Auswahl und mehrzeiliger Text, alle auf `surface` mit 1px-Linie.

- Jedes Feld hat ein sichtbares `<label>`. Die globale Suche hat ein verstecktes Label und den Tastenhinweis `/` (`h-kbd`).
- Platzhalter nennen, wonach man sucht (*Search IDs, paths, symbols*), nie die Beschriftung selbst.
- Fehler stehen unter dem Feld in Mono und `bad`, mit dem genauen Grund (*ID must be kind prefix + 8 characters*). Das Feld bekommt `aria-invalid="true"`.
- Auswahlfelder (`h-select`) bekommen `border-radius: 0`; manche Browser runden sonst.
- Filter in Toolbars stehen als Label links neben dem Feld (*Effective status*, *Type*, *Ticket*).
- Höhe 36px (`control-md`), Textarea wächst vertikal.

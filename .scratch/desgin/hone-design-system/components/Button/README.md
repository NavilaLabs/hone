# Button

Löst eine Handlung aus; pro Ansicht gibt es genau eine primäre Schaltfläche in `accent`.

- **Primary** (`h-btn h-btn--primary`): die Handlung, für die die Seite da ist (*Run hone check*, *Supersede*, *Send*, *Approve new hash*). Steht ganz rechts.
- **Secondary** (`h-btn`): 1px-Rahmen in `ink`. Alle weiteren Handlungen (*Skip step*, *Explain status*, *Resolve*).
- **Accent outline** (`h-btn--accent-outline`, meist mit `h-btn--sm`): eine Bestätigung in einer Zeile (*Confirm* für unbestätigten Kontext).
- **Quiet** (`h-btn--quiet`): Rahmen in `line`, für Werkzeuge wie *Copy JSON* oder Seitenwechsel.
- Höhen: 44px Standard (`control-lg`), 36px (`--md`) in Toolbars, 32px (`--sm`) nur in Zeilen und Panel-Köpfen.
- Text: Verb zuerst, Satzanfang groß, kein Punkt. Befehle dürfen wörtlich stehen (*Run hone check*, *hone resolve*).
- Deaktiviert nur mit Grund in der Nähe. Lieber aktiv lassen und beim Klick erklären.
- Ecken immer eckig, nie Icons allein ohne `aria-label`.

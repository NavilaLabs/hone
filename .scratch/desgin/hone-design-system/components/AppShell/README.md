# AppShell

Der Rahmen jeder Seite: Kopfzeile, Seitennavigation und Inhaltsbereich.

- **Kopfzeile** (`h-header`, 56px): Wortmarke `hone_`, Projekt-ID und Name in Mono, Abstand, Suche, Person mit Rolle (`alice · architect`).
- **Navigation** (`h-nav`, Basis 232px): Gruppen *Workspace* und *Project* mit `h-label`, darin NavItems.
- **Inhalt** (`h-main`): Abstände 32 / 40 / 48px, Abschnitte mit 32px Abstand.
- Die Zeile aus Navigation und Inhalt bricht um (`flex-wrap`): unter etwa 800px steht die Navigation über dem Inhalt. Sie ist nie `position: sticky` und nie `100vh` hoch.
- Ein Screen in einer geteilten Ansicht (Thread) legt seine Spalten in `h-main` und setzt dessen Abstand auf 0.

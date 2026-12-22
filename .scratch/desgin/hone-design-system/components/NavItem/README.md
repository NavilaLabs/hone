# NavItem

Ein Eintrag der Seitennavigation; der aktive ist invertiert.

- Echter Link (`<a href>`), 44px hoch, Text links, optional ein Zähler rechts in Mono.
- Aktiv: `aria-current="page"`, Fläche `ink`, Text `bg`, 600. Das ist die einzige invertierte Fläche in der Navigation.
- Hover: `surface-2`.
- Zähler zeigen, was Aufmerksamkeit braucht: Anzahl offener Threads, `1 fail` in `bad` bei Checks. Keine Zähler für reine Mengen, die sich nie ändern.
- Reihenfolge folgt der Arbeit: Tickets, Artifacts, Link graph, Checks, Threads, Event log; dann Projekt: Profiles, Plugins, Sync.

# hone Mockups · V2 Ticket workspace

Acht Screens, jeweils Dark und Light. Akzent: Indigo, dark `#6b8cff`, light `#1d4ed8`.

## Aufbau

- **Header:** Navigation außerhalb des Tickets (Tickets, Artifacts, Profiles, Plugins, Sync) und das offene Ticket als Chip.
- **Links:** Explorer des Tickets, einklappbar (Steps, Artifacts, Context, Review, Runs).
- **Mitte:** Tabs mit Views und Editoren.
- **Rechts:** Assistant über hone mcp, an dieselben Gates gebunden.
- **Unten:** Statuszeile mit Profil, Schritt, Gates und Sync.

## Inhalt

| Ordner | Inhalt |
| --- | --- |
| `png/dark/`, `png/light/` | Screenshots, 1440px breit, doppelte Auflösung |
| `html/dark/`, `html/light/` | Eigenständige HTML-Seiten, im Browser öffnen. Links zwischen den Screens funktionieren. Schriften von Google Fonts (Internet nötig). |
| `source/` | Originaldateien des Design-Canvas (`V2*.dc.html`). Laufen nur im Canvas. Die Light-Varianten binden die Dark-Datei mit `theme="light"` ein; Header, Explorer, Assistant und Statuszeile sind eigene Teile. |

## Screens

01 Tickets · 02 Ticket overview · 03 Artifact editor · 04 Check run · 05 Review inline · 06 Link graph (Seitenleisten eingeklappt) · 07 Event log · 08 Profiles (Projektebene)

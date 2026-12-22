# Patterns

Die zehn Screens von hone. Jeder folgt dem Seitenaufbau aus dem Brand Book: Kontextzeile, Titel, Aktionen, dann Zusammenfassung vor Detail.

## Ticket

**Zweck:** Wo steht ein Ticket, und was blockiert es?

- Kontext: `tk-…` und externe Schlüssel (`jira PAY-123`).
- Meta-Tags: Attribute (`type`, `size`, `risk`), das gewählte Profil invertiert, der eingefrorene Konfigurations-Hash gedämpft. `risk: high` mit `bad`-Rahmen.
- **StepTrack** mit allen Schritten des Profils. Der aktuelle Schritt hat `accent` oben und `surface` als Fläche.
- Darunter zweispaltig: Artefakte des Tickets (Table) und `context.observed` (Liste mit *Confirm* für unbestätigte Einträge).
- Aktionen: *Skip step* (sekundär), *Run hone check* (primär).

## Artifacts

**Zweck:** Alle Artefakte im geprüften Verzeichnis finden und filtern.

- Tabs nach Kind (`kinds`) mit Anzahl. Die Kinds kommen aus der Konfiguration, nicht fest aus dem Code.
- Filter *Effective status*.
- Table: ID (Mono, Link), Kind, Title, Ticket, Declared, Effective, Created. `living`-Artefakte zeigen `living` statt Status und `—` statt Ticket.
- Fußzeile mit Seitenzählung und dem Hinweis, dass `superseded` berechnet ist.

## Decision (Artefakt-Detail)

**Zweck:** Ein Artefakt lesen, seine Links und sein Review sehen.

- Kontext: Dateipfad. Status-Tag gefüllt, wenn bindend.
- Links: Artefakttext (`prose`, höchstens 720px), rechts Panels für **Links** (gespeicherte Vorwärtslinks, berechnete Rückwärtslinks mit „computed“) und **Review** (Approvals mit Rolle, Hash in Mono).
- Aktionen: *Explain status*, *Supersede* (primär). Ein bindendes Artefakt hat kein *Edit*: Änderungen laufen über `supersedes`.

## Check run

**Zweck:** Ergebnis von `hone check` auf einen Blick, dann die Ursache.

- CodeBlock mit dem genauen Aufruf.
- Stat-Reihe: Exit-Code (Fläche in `bad` bei 1), Passed, Failed, Duration.
- Table der Gates, fehlgeschlagene zuerst, mit ausgeklapptem Befund (Code, Nachricht, Ort) in einem `bad`-Rahmen.
- Klassen der Gates benennen: `pure`, `exec`, `plugin · wasm`.

## Link graph

**Zweck:** Beziehungen eines Artefakts verstehen.

- Filter nach Link-Typ als Checkboxen.
- Graph auf `surface` mit Punktraster (24px). Der gewählte Knoten invertiert mit `accent`-Rahmen, `superseded` gestrichelt, Kanten 2px mit Pfeilspitze und Label in Mono.
- Legende im Graph, Hinweis darunter: nur Vorwärtslinks sind gespeichert.

## Review thread

**Zweck:** Diskutieren und entscheiden, verankert am Text.

- Dreiteilig: Thread-Liste, Thread, Antwortfeld.
- Thread-Liste: Art (`blocking` als `accent`-Fläche, sonst Rahmen), Status, Titel, Anker und Autor. Gelöste Threads gedämpft und durchgestrichen.
- Der Thread zeigt das verankerte Zitat auf `surface`, dann Nachrichten (Message).
- Antwortfeld mit *Request changes* und *Send*, darunter der Event-Typ, der geschrieben wird.

## Event log

**Zweck:** Nachvollziehen, was im Prozess-Store passiert ist.

- Filter nach Typ und Ticket.
- Table in Mono: Time, Device · seq, Type, Author, Payload-Kurzform. Die gewählte Zeile invertiert.
- Rechts das vollständige Event als YAML (CodeBlock), Schlüssel gedämpft, Typ in `accent`, mit *Copy JSON*.

## Profiles

**Zweck:** Sehen, welche Schritte ein Profil verlangt und woher das kommt.

- Matrix Schritte × Profile. Die Spalte des meistgenutzten oder gewählten Profils ist invertiert.
- Zellen: `■ required`, `□ optional`, `—`. Projektänderungen gegenüber dem Paket in `accent` mit Herkunft („removed by project“, „required · project“).
- Darunter: Auswahlregeln (erste passende gewinnt) und die Quellen von Level 2.

## Plugins

**Zweck:** Vertrauen in Plugins und `exec`-Gates prüfen und erteilen.

- Alert mit 2px `accent`-Rahmen, wenn ein Hash nicht zum Lockfile passt. Beide Hashes in Mono, Folge („gate will not run“), Aktionen *Show diff* und *Approve new hash*.
- Pro Plugin ein Panel: Name, Schritt, Status-Tag (`APPROVED` gefüllt in `ok`, `BLOCKED` gerahmt in `accent`) und die Capabilities als Liste.
- Table der freigegebenen Befehle mit den weitergegebenen Umgebungsvariablen.

## Sync

**Zweck:** Ist mein Prozess-Store mit den anderen Geräten abgeglichen?

- Kontext: der geteilte Ordner. Aktionen *Change folder*, *Sync now*.
- Stat-Reihe: Last sync, Pulled, Pushed, Invalid.
- Table der Geräte mit Meter für die bekannte `seq` und dem Zustand.
- Ungültige Events in einem Panel mit `bad`-Kopf: Datei, Zeile, Grund. Sie werden nicht gelesen, aber immer gemeldet.

## Leere, Laden, Fehler

- **Leer:** Satz, was hier erscheinen wird, und die Handlung, die es erzeugt (*No threads yet. Select text in an artifact to open one.*). Kein Bild.
- **Laden:** Zeilen in voller Höhe mit `surface`-Balken, keine Spinner über 300ms ohne Text.
- **Fehler beim Ausführen** (Exit 2): Alert mit `accent`-Rahmen, was nicht lief und warum (*Plugin directory .hone/plugins/ not found*).

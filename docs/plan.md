# Projektplan: „Airline" — Airline-Tycoon-Manager im Undercut-UI-Stil

## Context

Ziel ist ein neues Wirtschaftssimulations-Spiel, in dem der Spieler eine Fluggesellschaft aufbaut und verwaltet — spielmechanisch angelehnt an *Airline Tycoon*, aber mit der UI-Sprache aus dem beigefügten Trailer zu *The Undercut: Racing Manager*. Das Arbeitsverzeichnis `C:\Users\JensF\Documents\Development\Airline` ist derzeit leer; dies ist ein Greenfield-Projekt.

**Zielplattformen:** Windows, macOS, Linux, Web — plus iOS und Android. Diese Anforderung ist der wichtigste Architekturtreiber: sie schließt einen reinen Desktop-Stack aus und verlangt von Anfang an eine Trennung von Simulation und Darstellung sowie ein Layout-System, das von 1920px bis 390px funktioniert.

**Getroffene Entscheidungen (mit dem Nutzer abgestimmt):**
- Eigener, deterministischer Simulationskern in **Rust**, headless, ohne Game-Engine; im Web als WASM, auf Desktop/Mobile nativ.
- UI in **Web-Tech** (TypeScript), Shell **Tauri 2** für alle sechs Plattformen.
- Zeitmodell **hybrid**: Echtzeit-Tag mit Pause und Zeitraffer, dazu „Tag überspringen" → Ergebnis-Report für kurze Mobile-Sessions.
- Umfang dieses Dokuments: vollständige Roadmap bis Early Access.

---

## 1. UI-Referenz — was aus dem Trailer übernommen wird

Aus den analysierten Frames ergeben sich zwei klar getrennte UI-Modi. Beide werden übernommen:

**A) Management-Chrome (hell, datendicht)** — Frames „Scouting", „Marketing", „Infrastructure", „R&D"
- Schmale linke **Icon+Label-Sidebar**, aktives Element rot hervorgehoben; Sektionen visuell gruppiert (Betrieb / Wirtschaft / Verwaltung), unten ein permanenter **Ressourcen-Block** (Uhrzeit, Budget, laufende Kosten, Kapazitäten wie „25/25", „0/20").
- Oben dünne **Titelleiste** mit Firmenname + Phase/Datum links, „Back"-Button rechts.
- Darunter **zweistufige Tab-Leiste**: Haupt-Tabs (z. B. Sponsors / Suppliers / Missions) und darunter Filter-Chips (All / Engine / Tires / Fuel).
- Inhalt fast immer als **dichte, sortierbare Tabelle**: Zeilenhöhe ~28 px, Zebra-Streifen, farbcodierte Wert-Chips (grün/gelb/rot), Mini-Bars, Fortschrittsbalken, Länderflaggen, Favoriten-Sterne.
- Häufiges **Master-Detail-Layout**: Liste links, Inspector-Panel rechts mit Zusammenfassungs-Karten (vgl. „Infrastructure": Budget Summary + Selected Department).
- Reichhaltige **Hover-Tooltips** mit Erklärtext zu jedem Wert und jeder Aktion.
- **Statusleiste unten** mit kontextuellen Tastaturhinweisen („Tab: Switch | Esc: Back | Double-click: Profile").

**B) Live-Sim-View (dunkel, Vollbild)** — Frame „Rennen"
- Dunkles Overlay-HUD über einer 2D-Weltansicht; oben Wetter/Zeit/Fortschritt + Ansichts-Tabs (Live / Events / Data / Result / Strategy), rechts eine **Ranglisten-Leiste**, links unten eine **Übersichtskarte**, unten ein **Event-Ticker** und eine **Telemetrie-Leiste** mit Detailwerten.
- **Zeitraffer-Buttons x1 / x2 / x4 / x8 / x16** direkt neben der Pause.

**Übertragung auf das Airline-Thema:** Der Live-View wird eine **Weltkarte mit Flugbewegungen** (Großkreis-Routen, Flugzeug-Icons, Wetter-/Störungslayer). Rangliste rechts = Konkurrenz-Airlines nach Marktanteil; Telemetrie unten = die selektierte Maschine (Auslastung, Verspätung, Treibstoff, Crew-Dienstzeit).

**Der Airline-Tycoon-Anteil:** Ton und Humor (schrullige Konkurrenten mit eigenen Persönlichkeiten, Zufallsereignisse, überzeichnete Charter-Aufträge), das opportunistische Kurzfrist-Geschäft (Charterbörse, Flugzeug-Gebrauchtmarkt, Sabotage-nahe Aktionen im Rahmen), und der Aufbau-Loop rund um eine Heimatbasis. Der *Look* bleibt aber die nüchterne Manager-Oberfläche, kein Point-and-Click-Büro.

---

## 2. Technische Architektur

### 2.1 Warum kein Godot/Unity, aber auch keine komplette Eigenentwicklung

Der spielentscheidende Teil dieses Genres ist die **Informationsdichte**: sortierbare Tabellen mit tausenden Zeilen, Tooltips, Master-Detail-Panels, Text-Layout in vielen Sprachen. Genau das ist in Godot/Unity handgebaute Fleißarbeit, während der Browser-Layout-Engine das gratis mitbringt. Umgekehrt braucht dieses Spiel **keine** 3D-Pipeline, kein Physik-System, kein Animation-Blending — also fast nichts, wofür man eine große Engine bezahlt.

Die Lösung ist deshalb eine Zweiteilung:
- **Eigener Kern** dort, wo Kontrolle zählt: die Simulation. Deterministisch, headless, ohne Framework, vollständig unit-testbar.
- **Erprobte Standard-Tools** dort, wo Eigenbau nur Zeit kostet: UI (DOM), Karte (Canvas/WebGL), Plattform-Shell (Tauri).

```
┌─────────────────────────────────────────────────────────┐
│  Shell:  Tauri 2  (Win/macOS/Linux/iOS/Android) │ Web    │
├─────────────────────────────────────────────────────────┤
│  UI-Schicht (TypeScript)                                │
│   • Management-Screens: DOM, virtualisierte Tabellen     │
│   • Live-Map: Canvas2D/WebGL (PixiJS)                    │
│   • State: nur Ableitung aus Sim-Snapshots, kein Zustand │
├─────────────────────────────────────────────────────────┤
│  Bridge  (typisierte Commands + Snapshot-Events)         │
│   Web/Mobile → WASM in Web Worker │ Desktop → Tauri IPC  │
├─────────────────────────────────────────────────────────┤
│  Sim-Kern (Rust, no_std-nah, keine I/O)                  │
│   world · economy · scheduling · flightops · ai · events │
├─────────────────────────────────────────────────────────┤
│  Content (RON/JSON, moddbar): Flughäfen, Flugzeugtypen,  │
│  Nachfragemodell, Ereignisse, Lokalisierung              │
└─────────────────────────────────────────────────────────┘
```

### 2.2 Der Simulationskern (Rust)

**Grundprinzipien:**
- **Keine Wanduhr im Kern.** Der Kern kennt nur `tick(sim_minutes)`. Zeitraffer und Pause sind reine UI-Konzepte — das macht Determinismus, Tests und „Tag überspringen" trivial.
- **Seeded RNG pro Subsystem** (`rand_pcg`, ein Stream je Domäne). Gleicher Seed + gleiche Befehlsfolge = identischer Spielverlauf. Das ist die Grundlage für Replay-Tests, Bug-Reports und späteres Async-Multiplayer.
- **Command/Event-Modell**: UI sendet `Command`-Enums, der Kern gibt `Event`-Enums und einen `Snapshot` zurück. Die UI mutiert nie Spielzustand.
- **Datenorientiert statt OOP**: Entitäten als `SlotMap<Key, T>`-Arenen (Flugzeuge, Routen, Personal, Verträge). Kein ECS-Framework nötig — die Entitätszahlen (~10⁴) rechtfertigen den Overhead nicht.

**Crate-Struktur (Cargo-Workspace):**

| Crate | Inhalt |
|---|---|
| `sim-core` | Weltzustand, Tick-Loop, Command/Event, Snapshot, Save/Load |
| `sim-econ` | Nachfrage, Preisbildung, Kosten, Bilanz, Kredite, Kerosinmarkt |
| `sim-ops` | Flugplan, Slots, Turnaround, Crew-Dienstzeiten, Wartung, Störungen |
| `sim-ai` | Konkurrenz-Airlines (Persönlichkeitsprofile → Strategie) |
| `sim-content` | Laden/Validieren der Content-Dateien, Modding-Schema |
| `sim-wasm` | wasm-bindgen-Fassade für Web/Mobile-WebView |
| `sim-ffi` | Tauri-Command-Fassade für native Builds |
| `sim-testbench` | Headless-Runner: 10 Spieljahre in CI durchsimulieren, Balancing-Metriken |

**Kritische Designentscheidung — Zeitauflösung:** Der Kern tickt in **1-Minuten-Schritten** für Flugbewegungen und in **Tages-Schritten** für Wirtschaft. Ein simulierter Tag = 1440 Minuten-Ticks; bei ~2000 aktiven Flügen und ~10⁴ Entitäten muss ein Tag deutlich unter 100 ms durchlaufen, damit x16-Zeitraffer und „Tag überspringen" flüssig bleiben. Das wird ab Woche 1 mit `criterion` gemessen, nicht am Ende gehofft.

**Save-Games:** `serde` + `postcard` (kompakt, schnell) mit expliziter Versionsnummer und Migrationskette. Autosave täglich, Ringpuffer über 5 Slots.

### 2.3 UI-Schicht (TypeScript)

- **Framework: Svelte 5** (oder SolidJS). Begründung: feingranulare Reaktivität ohne VDOM — bei 60 Snapshot-Updates/Sekunde auf Tabellen mit hunderten Zeilen ist das der relevante Unterschied. React wäre möglich, erzwingt aber deutlich mehr Memoisierungs-Disziplin.
- **Tabellen: TanStack Table (headless) + TanStack Virtual.** Sortieren/Filtern/Gruppieren aus der Bibliothek, Rendering komplett eigen — nötig, weil das Zeilendesign (Chips, Bars, Flaggen) das Kernstück des Looks ist.
- **Karte: PixiJS** (WebGL, Canvas-Fallback). Weltkarte als vereinfachte Vektor-Geometrie (Natural Earth, vorverarbeitet), Flugzeuge als Sprite-Batch. Zoom/Pan mit Trägheit, damit sich Touch gut anfühlt.
- **Design-System zuerst.** Vor dem ersten Screen entsteht ein Token-Set (Farben, Abstände, Zeilenhöhen, Chip-Skalen) und eine Komponentenbibliothek: `DataTable`, `StatChip`, `MiniBar`, `Tooltip`, `TabBar`, `FilterChips`, `InspectorPanel`, `StatusBar`, `SidebarNav`. Alle Screens sind danach reine Kompositionen daraus. Ohne diesen Schritt divergiert der Look nach dem fünften Screen.
- **Theming:** helles Management-Theme + dunkles Live-Theme als Token-Sets, dazu ein echter Dark-Mode fürs Management (User-Erwartung 2026).

### 2.4 Mobile-Strategie — der eigentliche Risikopunkt

Eine 12-Spalten-Tabelle funktioniert auf 390 px nicht. Das wird **nicht** per Media-Query nachträglich gelöst, sondern im Komponentendesign:

- **Adaptive Densität:** `DataTable` bekommt eine deklarative Spaltenpriorität (`primary` / `secondary` / `detail`). Auf schmalen Viewports kollabieren `detail`-Spalten in eine zweite Zeile pro Eintrag („Card-Modus"), `secondary` verschwindet hinter dem Detail-Panel.
- **Navigation:** Sidebar → Bottom-Tab-Bar + Drawer. Master-Detail → Stack-Navigation (Liste → Detail als eigener Screen mit Zurück).
- **Interaktion:** Jeder Hover-Tooltip braucht ein Tap-Äquivalent (Long-Press oder ⓘ-Affordanz). Jede Tastenkombination braucht einen sichtbaren Button. Das ist eine Regel für alle Screens, keine Nacharbeit.
- **Session-Design:** „Tag überspringen" + Ergebnis-Report ist der primäre Mobile-Loop; der Echtzeit-Live-View ist auf Mobile das Bonus-, nicht das Hauptfeature.
- **Frühe Verifikation:** Ab Meilenstein M2 läuft in jedem Sprint ein Build auf echtem iOS- und Android-Gerät. Tauri-2-Mobile ist jung — Überraschungen (WebView-Versionen, Dateisystem-Pfade, Safe Areas, Hintergrund-Suspendierung) sollen in Monat 3 auftreten, nicht in Monat 12.

**Fallback-Kriterium:** Falls sich Tauri 2 Mobile bis Ende M3 als nicht tragfähig erweist, ist der Ausweichpfad **Capacitor** für iOS/Android bei identischer UI- und WASM-Schicht. Die Architektur ist so geschnitten, dass dieser Tausch nur die Shell betrifft.

---

## 3. Spielsysteme

### 3.1 Kern-Loop

```
Planen (Routen, Flotte, Preise, Personal, Marketing)
   ↓
Tag simulieren  ──►  live auf der Karte verfolgen
   │                 ODER überspringen → Report
   ↓
Auswerten (Auslastung, Pünktlichkeit, Reputation, Bilanz)
   ↓
Reagieren (Störungen, Konkurrenz, Ereignisse, Charter-Angebote)
   ↓  [zurück zu Planen]
Woche/Monat/Quartal: Berichte, Kredite, Ziele, Ranglisten
```

### 3.2 Systeme im Detail

| System | Inhalt | Analog im Trailer |
|---|---|---|
| **Hub / Dashboard** | Kennzahlen, offene Entscheidungen, Nachrichten-Badges | „Hub" |
| **Flotte** | Kauf/Leasing/Verkauf, Konfiguration (Sitzplan, Klassen), Wartungszustand, Alter, Verbrauch | „Car" / R&D |
| **Flugzeugmarkt** | Neu- und Gebrauchtmarkt, Lieferfristen, Herstellerbeziehungen, Rabatte | „Supplier Market" |
| **Routennetz** | Strecken planen, Frequenz, Umlaufpläne, Slot-Verfügbarkeit, Landerechte | Kalender/Strategie |
| **Preise & Yield** | Preise je Klasse, Auslastungssteuerung, Sonderangebote | — |
| **Personal** | Piloten, Kabinen-Crew, Techniker, Bodenpersonal; Skills, Ermüdung, Gehalt, Streikrisiko | „Scouting" / Driver Market |
| **Akademie** | Ausbildung, Typerating, Nachwuchs | „Academy" |
| **Infrastruktur** | Hub-Ausbau, Gates, Wartungshalle, Lounges, Ausbildungszentrum — je Abteilung Level + laufende Kosten | „Infrastructure" (1:1 übernehmbar) |
| **Marketing** | Kampagnen, Markenimage, Vielfliegerprogramm, Allianzen | „Marketing" |
| **Lieferanten** | Kerosin-Kontrakte (Hedging!), Catering, Bodenabfertigung, Wartungsverträge | „Suppliers" (1:1) |
| **Finanzen** | GuV, Bilanz, Cashflow, Kredite, Anleihen, später Börsengang | „Finance" |
| **Charterbörse** | Kurzfristige, gut bezahlte Einzelaufträge mit Sonderbedingungen — der Airline-Tycoon-Opportunismus | „Missions" |
| **Ereignisse** | Wetter, Streiks, Vulkanasche, Ölpreisschocks, Messen, Großveranstaltungen, Pandemien | News/Email |
| **Konkurrenz-KI** | 5–12 KI-Airlines mit Persönlichkeitsprofilen (Billigheimer, Premium, Regional-Platzhirsch, aggressiver Expandierer) | AI-Teams |
| **Live-Ops-View** | Weltkarte, Flugbewegungen, Störungen in Echtzeit, Eingriffsmöglichkeiten (umleiten, streichen, Ersatzmaschine) | Rennansicht |

### 3.3 Das Nachfragemodell — Herzstück des Balancings

Nachfrage entsteht pro **Städtepaar** und **Reisesegment** (Geschäft / Privat / Besuch / Tourismus). Je Segment gelten eigene Gewichte für Preis, Umsteigezeit, Abflugzeit, Airline-Reputation und Direktflug-Präferenz. Die Verteilung auf konkurrierende Angebote erfolgt über ein **Multinomial-Logit-Modell** — Standard in der realen Verkehrsplanung, mit einem einzigen Parameter (Preiselastizität je Segment) sehr gut steuerbar und für den Spieler intuitiv nachvollziehbar („billiger = mehr Passagiere, aber nicht linear").

Saisonalität, Wochentagsprofil und Ereignis-Modifikatoren sind Multiplikatoren obendrauf. Das gesamte Modell liegt in Content-Dateien, nicht im Code — Balancing ohne Neukompilierung.

### 3.4 Progression

Vier Ären mit unterschiedlicher Flugzeugverfügbarkeit und Regulierung — Start wahlweise 1960 (Regulierung, Propeller/frühe Jets), 1985 (Deregulierung), 2005 (Low-Cost-Ära) oder Sandbox. Ziele sind pro Szenario definiert (Marktanteil, Vermögen, Streckenzahl, Übernahme eines Konkurrenten).

---

## 4. Projektstruktur

```
Airline/
├─ crates/                  # Rust-Workspace (Abschnitt 2.2)
│  ├─ sim-core/  sim-econ/  sim-ops/  sim-ai/
│  ├─ sim-content/  sim-wasm/  sim-ffi/  sim-testbench/
├─ app/                     # TypeScript-Frontend (Vite + Svelte)
│  ├─ src/lib/design/       # Tokens, Basiskomponenten
│  ├─ src/lib/table/        # DataTable, Virtualisierung, Chips
│  ├─ src/lib/map/          # PixiJS-Weltkarte
│  ├─ src/lib/bridge/       # generierte, typisierte Sim-API
│  ├─ src/screens/          # Hub, Fleet, Network, Staff, Finance, ...
│  └─ src/live/             # Live-Ops-View
├─ content/                 # Flughäfen, Flugzeugtypen, Ereignisse, i18n
├─ src-tauri/               # Shell-Konfiguration, Desktop + Mobile
├─ tools/                   # Content-Pipeline, Balancing-Auswertung, Mod-Editor
└─ docs/                    # Design-Doku, ADRs, Balancing-Notizen
```

**Typsicherheit über die Bridge:** Rust-Typen für Command/Event/Snapshot werden mit `ts-rs` automatisch nach TypeScript exportiert. Ein Feldwechsel im Kern erzeugt damit sofort einen Compilerfehler im Frontend statt eines stillen `undefined`. Das ist der wichtigste Einzelmechanismus gegen Reibung in einem Zwei-Sprachen-Projekt und wird in M0 eingerichtet.

---

## 5. Roadmap

| M | Dauer | Ergebnis | Abnahmekriterium |
|---|---|---|---|
| **M0 — Skelett** | 3 Wo | Cargo-Workspace, Vite/Svelte-App, Tauri-Shell, WASM-Build, `ts-rs`-Bridge, CI (Test + 6 Plattform-Builds) | Ein Rust-Zähler wird per Command erhöht und im UI angezeigt — auf Windows, im Web und auf einem Android-Gerät |
| **M1 — Design-System** | 3 Wo | Tokens, `DataTable` mit Virtualisierung + Spaltenprioritäten, Chips, Tooltips, Sidebar, Statusleiste, Storybook | 5000-Zeilen-Tabelle scrollt mit 60 fps; dieselbe Tabelle ist auf 390 px bedienbar |
| **M2 — Vertikaler Slice** | 6 Wo | 1 Hub, 3 Flugzeuge, 10 Strecken, ein Tag Simulation, Screens Hub/Flotte/Netz/Finanzen, Live-Karte, Save/Load | Ein Spieltag ist end-to-end spielbar und ergibt eine plausible Bilanz; Build läuft auf iOS + Android |
| **M3 — Wirtschaft** | 8 Wo | Nachfragemodell, Preise/Yield, Kosten, Kredite, Kerosinmarkt, Quartalsberichte, `sim-testbench` | 10 Jahre Headless-Simulation ohne Absturz und ohne Geldmengen-Explosion |
| **M4 — Konkurrenz** | 6 Wo | KI-Airlines mit Persönlichkeiten, Marktanteilskampf, Slots als knappe Ressource | Eine KI-Airline gewinnt gegen einen passiven Spieler |
| **M5 — Tiefe** | 8 Wo | Personal, Wartung, Infrastruktur, Marketing, Lieferanten, Charterbörse, Ereignisse | Alle Screens aus Abschnitt 3.2 vorhanden und verzahnt |
| **M6 — Content & Feel** | 6 Wo | Weltdaten (~800 Flughäfen, ~120 Flugzeugtypen), Ären, Szenarien, Tutorial, Sound, Lokalisierung DE/EN | Eine vollständige Kampagne ist ohne Erklärung von außen spielbar |
| **M7 — Mobile-Politur** | 5 Wo | Touch-Layouts aller Screens, Bottom-Nav, Session-Loop, Store-Compliance (Datenschutz, Alterseinstufung, Icons) | TestFlight- und Play-Internal-Test-Build wird angenommen |
| **M8 — Early Access** | 5 Wo | Steam-Integration (Cloud-Saves, Achievements), Mod-Editor, Telemetrie, Bug-Report-Kanal, Store-Seiten | Release-Kandidat auf allen sechs Plattformen |

**Gesamt ≈ 50 Wochen** bis Early Access bei einer Vollzeit-Person; die Content-Meilensteine M5/M6 sind gut parallelisierbar, falls weitere Beteiligte dazukommen.

**Sinnvoller erster Ausschnitt, falls das zu groß ist:** M0–M2 (12 Wochen) ergeben bereits einen spielbaren, vorzeigbaren Prototyp auf allen Zielplattformen und beantworten alle offenen technischen Risiken.

---

## 6. Risiken und Gegenmaßnahmen

| Risiko | Gegenmaßnahme |
|---|---|
| **Tauri 2 Mobile ist noch jung** | Ab M0 auf echten Geräten bauen; Capacitor als vorbereiteter Ausweichpfad (nur Shell betroffen) |
| **WASM-Performance im Zeitraffer** | Sim im Web Worker; `criterion`-Benchmarks ab M2 in CI mit Budget „1 Spieltag < 100 ms" |
| **Datendichte vs. Touch** | Spaltenprioritäten im `DataTable` von Anfang an; Tap-Äquivalent für jeden Tooltip als Review-Regel |
| **Balancing kippt spät** | `sim-testbench` ab M3: nächtliche 10-Jahres-Läufe mit Kennzahl-Diagramm, Regressionen werden sichtbar bevor sie sich einbrennen |
| **Zwei Sprachen erzeugen Reibung** | `ts-rs`-Codegen als einzige Wahrheitsquelle; keine handgeschriebenen Typen an der Bridge |
| **Scope-Explosion (klassisch im Genre)** | Systeme aus 3.2 sind nach M2 eingefroren; Neues geht in einen Post-EA-Backlog |
| **Weltdaten-Lizenzen** | Nur offene Quellen (OurAirports CC0, Natural Earth Public Domain); keine Herstellermarken in Flugzeugnamen, sondern generische Typbezeichnungen |

---

## 7. Verifikation

**Sim-Kern**
- `cargo test --workspace` — Unit-Tests je Subsystem
- **Determinismus-Test:** identischer Seed + identische Befehlsfolge → byte-identischer Snapshot-Hash nach 365 Tagen
- **Save-Roundtrip:** speichern → laden → weitersimulieren muss denselben Hash liefern wie ununterbrochenes Simulieren
- **Langlauf in CI:** `sim-testbench` simuliert 10 Spieljahre; Assertions gegen Bilanz-Explosion, negative Bestände, Endlosschleifen

**UI**
- Storybook mit visuellen Regressionstests der Basiskomponenten
- Playwright-E2E gegen den Web-Build: neues Spiel → Route anlegen → Tag simulieren → Bilanz prüfen
- Performance-Budget als Test: 5000-Zeilen-Tabelle, Frame-Zeit < 16 ms

**Plattformen**
- CI baut alle sechs Targets bei jedem Merge in `main`
- Manueller Smoke-Test je Meilenstein auf: Windows, macOS, einem Linux, Chrome, einem iPhone, einem Android-Gerät
- Mobile-Checkliste: Safe Areas, Rotation, App-Suspendierung während laufender Simulation, Save bei Kill

**Balancing**
- Nächtlicher Report aus `sim-testbench`: Vermögensverlauf, Marktanteile, Auslastung, Konkurserate der KI — als Diagramm in `docs/balancing/`

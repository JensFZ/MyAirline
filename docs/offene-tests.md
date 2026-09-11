# Offene Tests

Was noch geprüft werden muss — gesammelt aus den Arbeiten an Grafik und M5, aus
dem Verifikationsplan in [`plan.md`](plan.md) (Abschnitt 7) und aus dem, was im
README als unbestätigt steht.

Automatisiert ist bereits abgedeckt: 191 Rust-Tests (`cargo test --workspace
--exclude airline-shell`), 33 Frontend-Tests (`pnpm --dir app test`),
`svelte-check`, Determinismus- und Save-Roundtrip-Tests, der
Zehn-Jahres-Lauf im Testbench. Diese Liste enthält, was **darüber hinaus** fehlt.

Abgehakte Punkte (`[x]`) sind erledigt und bleiben zur Nachvollziehbarkeit
stehen.

Legende: **P1** blockiert oder ist sichtbar kaputt · **P2** unbestätigt, kann
Spieler treffen · **P3** Absicherung, Politur, Messung

---

## 1. Sofort — CI

- [x] **P1 · `cargo fmt --all --check` schlug fehl.** `crates/sim-core/src/staff.rs:81`
      war nicht formatiert. Behoben in `392c17d`; `cargo fmt --all --check` ist
      lokal sauber.
- [x] **P1 · CI-Lauf auf GitHub angesehen.** Der erste Lauf überhaupt fand
      zwei Fehler, die lokal nicht sichtbar waren:
      - *Lint*: CI nimmt das aktuelle stable Rust (1.98.1), lokal lief 1.92.
        Der neue Lint `manual_checked_ops` schlug in `market.rs` an.
      - *Desktop-Shell* (alle drei Systeme): Das Frontend bündelt den Web-Worker,
        der das nicht eingecheckte WASM-Paket importiert; der Job erzeugte es nie.
      Beides behoben. Lokal jetzt mit `cargo +1.98.1` gegenprüfen, solange die
      Standard-Toolchain älter ist als die von CI.
      Der zweite Lauf zeigte, dass der Lint-Schritt aus einem ganz anderen Grund
      rot war, seit es CI gibt: `sim-ffi` hängt an Tauri, Tauri zieht unter Linux
      GTK nach, und dem Sim-Job fehlten die Systempakete — clippy starb in
      `atk-sys`, bevor es eine Zeile prüfte. Dahinter wartete der nächste Fehler:
      Die IPC-Tests schickten die Windows-Herkunft `http://tauri.localhost`, unter
      Linux ist die App-Herkunft `tauri://localhost`, also lehnte Tauri jeden
      Aufruf als fremd ab. Beides gefunden, indem der Sim-Job in einem
      Linux-Container (`rust:latest`) nachgestellt wurde.
- [x] **P2 · Lokale Toolchain hinkt CI hinterher.** Lokal auf 1.98.1
      aktualisiert und in `rust-toolchain.toml` festgenagelt; die CI-Jobs
      installieren dieselbe Version (`dtolnay/rust-toolchain@1.98.1`).
- [x] **P2 · Die IPC-Tests liefen bisher nur unter Windows.** Der Desktop-Job
      führt `cargo test -p sim-ffi` jetzt auf Linux, macOS und Windows aus.
- [x] **P3 · Node-20-Warnungen in CI.** checkout, setup-node, upload-artifact
      auf v7, pnpm/action-setup auf v6 (alle node24); `jetli/wasm-pack-action`
      (node16, nicht mehr gepflegt) durch `taiki-e/install-action` ersetzt.
- [x] **P2 · Frontend-Tests laufen nicht in CI.** Der Frontend-Job ruft jetzt
      `pnpm --dir app test` auf (33 Tests: Art-Registry und Kartenprojektion).

## 2. Plattformen — nie auf echtem Gerät gelaufen

- [ ] **P1 · Android auf einem Gerät** (`pnpm android:init`). Laut Plan ab M2
      in jedem Sprint vorgesehen, bisher nie passiert.
- [ ] **P1 · iOS auf einem Gerät** (`pnpm ios:init`, braucht Xcode).
- [ ] **P2 · Desktop-Shell (Tauri) mit M5-Stand.** `airline-shell` ist von
      `cargo test` ausgeschlossen, alle Browser-Prüfungen liefen im Vite-Dev-Server
      mit WASM-Backend. Die native Simulation hinter der Shell ist seit Personal
      nicht mehr durchgeklickt worden.
- [ ] **P2 · Smoke-Test je Plattform** laut Plan: Windows, macOS, Linux,
      Chrome, iPhone, Android.
- [ ] **P2 · Mobile-Checkliste:** Safe Areas, Rotation, App-Suspendierung
      während laufender Simulation, Speichern beim Beenden durch das System.

## 3. Oberfläche — Pfade, die im Browser nicht bestätigt wurden

Bestätigt wurden jeweils das Rendern und der Hauptpfad. Offen sind die Stellen,
an denen das Klicken mit dem Test-Browser nicht zuverlässig ging:

- [ ] **P2 · Lieferanten: Menge von Hand eingeben.** Das Zahlenfeld nahm Eingaben
      aus der Automatisierung nicht zuverlässig an. Zu prüfen: Eingabe wird
      übernommen, die Laufzeit-Buttons werden aktiv, die **Take-or-pay-Warnung**
      erscheint bei Menge über dem Verbrauch (auch bei Verbrauch 0).
- [ ] **P2 · Lieferanten: Kontrakt mit laufenden Strecken.** Geprüft nur ohne
      Verkehr. Mit Flugbetrieb: „Abgesichert“ zeigt einen sinnvollen Prozentsatz,
      Kursverlauf erscheint nach einigen Tagen, Chip günstig/mittel/teuer stimmt.
- [ ] **P2 · Streckendialog.** Das Eröffnen einer Strecke über das Formular
      scheiterte in der Automatisierung mehrfach („Unbekannter Flughafen“), weil
      Platzhalter wie Werte aussahen. Von Hand prüfen, ob Platzhaltertext
      irreführend ist oder ob ein echter Fehler vorliegt.
- [ ] **P2 · Charter: Auswahl bei mehreren passenden Maschinen.** Das `<select>`
      erscheint erst ab zwei bereiten Flugzeugen und wurde nie gesehen.
- [ ] **P2 · Charter: verpasste Frist sichtbar.** Vertragsstrafe in der Bilanz
      und Rückmeldung im Feed, wenn ein angenommener Auftrag verfällt.
- [ ] **P2 · Flughäfen: „+N reserviert“ von Rivalen.** Tritt erst nach Jahren auf
      (Rivalen kaufen Gates erst bei Auslastung ≥ 50 %). Nie im Browser gesehen.
- [ ] **P2 · Flughäfen: Werft mit belegtem Platz.** „1 · 1 belegt“ und
      gesperrter Minus-Button, während eine Maschine in der eigenen Werft steht.
- [ ] **P2 · Marketing über Wochen.** Bekanntheit steigt und fällt sichtbar; die
      Rivalen-Werte in der Tabelle füllen sich.
- [ ] **P2 · Lage-Panel mit Störung im eigenen Netz.** Gesehen nur mit einem
      Ereignis außerhalb des Netzes (abgedimmt). Zu prüfen: eigene Störung steht
      oben, roter Chip; Kerosinschock zeigt „Sprit“.
- [ ] **P2 · Navigation mit 11 Einträgen.** Bei schmalem Fenster klappt die App
      auf die Bottom-Navigation mit „Mehr“ um. Prüfen, dass alle neuen Screens
      (Flughäfen, Marketing, Lieferanten, Charter) über „Mehr“ erreichbar sind und
      die Seitenleiste auf kleinen Desktop-Höhen nicht abschneidet.
- [ ] **P3 · Neue Screens im dunklen Live-Theme** und in der kompakten Dichte.
- [ ] **P3 · Tabellen der neuen Screens in der Kartenansicht** (schmale Breite):
      beschriftete Zellen, keine Doppelbuttons ohne Kontext — bei Flughäfen
      wurde genau das schon einmal gefunden.

## 4. Spielstände

- [ ] **P1 · Alte Spielstände werden abgelehnt.** Version 7 → 13 in dieser
      Serie, `MIN_SUPPORTED_VERSION` ist jedes Mal mitgezogen. Jeder vorher
      angelegte Spielstand ist unlesbar. Prüfen, dass die App das **verständlich
      meldet** statt still zu scheitern — und entscheiden, ob vor einer
      Veröffentlichung Migrationen nötig sind.
- [ ] **P2 · Autosave mit laufendem Charter, Kontrakt und Ereignis** speichern,
      laden, weiterspielen. Der Roundtrip-Test deckt den Kern ab, nicht die
      Darstellung danach (Brett, Kontrakte, Lage-Panel).

## 5. Simulation — mechanisch getestet, spielerisch unbestätigt

- [ ] **P2 · Charter ohne Rückweg.** Eine Maschine auf Charter, deren Zielflughafen
      während des Auftrags gesperrt wird: Sie kommt verspätet oder gar nicht zurück,
      die Frist läuft ab. Verhalten ist plausibel, aber ungetestet — insbesondere,
      ob die Maschine nach der Strafe am Ziel steckenbleibt.
- [ ] **P2 · Charter-Maschine bekommt keine Crew.** `recrew` bemannt zuerst
      Maschinen mit Strecke. Bei Personalmangel steht die Charter-Maschine,
      der Auftrag verfällt mit Strafe. Absicht oder Falle? Mit Test festhalten.
- [x] **P1 · Werft-Autowartung schnappte sich eine Charter-Maschine.**
      `hangars::due` prüfte nur „frei“ und „unter 45 %“. Jetzt ausgenommen:
      eine Maschine mit angenommenem Charter geht auf den Auftrag, nicht in die
      Werft. Von Hand kann der Spieler sie weiterhin schicken. Abgesichert durch
      `a_base_leaves_an_aircraft_with_a_charter_alone` (vor dem Fix rot).
- [ ] **P3 · Mehrere Störungen gleichzeitig am selben Flughafen** multiplizieren
      sich (Test vorhanden). Spielerisch prüfen, ob eine Totalsperre der
      Heimatbasis über fünf Tage fair wirkt.
- [ ] **P3 · Rivalen nehmen Charter** zu einem Fixkostensatz eines `nb-150`,
      unabhängig von ihrer Flotte — eine Vereinfachung, die im Code steht, aber
      nie gemessen wurde.

## 6. Balancing — Aussagen, die auf einem Szenario beruhen

Der Testbench fährt einen einzigen geskripteten Spieler (zwei Strecken, eine
Maschine, kapazitätsbegrenzt). Mehrere Ergebnisse gelten nur dafür:

- [ ] **P2 · Zweites Testbench-Szenario mit freier Kapazität.** Werbung,
      Nachfrageschübe und Konkurrenz auf eigenen Strecken ließen sich im
      Referenzszenario kaum messen, weil die Maschine ohnehin zu 93 % voll ist.
- [ ] **P2 · „Tage mit Konkurrenz auf eigener Strecke“ ist unbrauchbar als
      Kennzahl** (schwankte 145–1540 ohne Bezug zum Spieler). Durch die
      marktweiten Zahlen ersetzt — die CI-Prüfung und das README sollten sich
      nicht mehr darauf stützen.
- [ ] **P2 · Baltic Wings geht seit dem Kerosinmarkt jede Dekade pleite.**
      Bei jeder getesteten Volatilität. Als realistisch akzeptiert — bestätigen,
      dass das gewollt ist.
- [ ] **P3 · Werft-Amortisation bei ~3 Maschinen** ist eine Hochrechnung aus zwei
      Messpunkten, keine dritte Messung.
- [ ] **P3 · Kurz- gegen Langstrecken-Verhältnis** liegt bei 1,94 (Grenze 2,0).
      Voraussetzung für Rivalen-Werften; jede Änderung an Gebühren oder
      Verschleiß kann den Wächtertest kippen.
- [ ] **P3 · Nächtlicher Balancing-Report** (Plan, Abschnitt 7) mit Diagrammen
      in `docs/balancing/` existiert nicht.
- [ ] **P3 · Testbench-Laufzeit.** `--fuel` braucht ~200 s, `--charter` ~30 s.
      Für CI zu lang; nur der Standardlauf ist in der Pipeline.

## 7. Aus dem Verifikationsplan, nie begonnen

- [ ] **P2 · Playwright-E2E** gegen den Web-Build: neues Spiel → Strecke →
      Tag simulieren → Bilanz prüfen. Hätte die Formular-Probleme aus Abschnitt 3
      reproduzierbar gemacht.
- [ ] **P3 · Storybook** mit visuellen Regressionstests der Basiskomponenten.
- [ ] **P3 · Performance-Budget:** Tabelle mit 5000 Zeilen, Frame-Zeit < 16 ms.
- [ ] **P3 · Frame-Zeit der Karte** mit vollem Rivalenverkehr — gemessen wurde
      nur beim Umstieg auf Flugzeug-Silhouetten (G4).

## 8. Grafik

- [x] **P3 · Konkurrenz-Portraits.** Statt gemalter Dateien acht Vektor-Porträts
      gezeichnet (`portrait-art.ts`), da kein Bildgenerator zur Verfügung steht.
      Visuell geprüft (Vorschau-Rendering und im echten Konkurrenz-Screen) und
      vier gefundene Zeichenfehler behoben.
- [x] **P3 · Key Art.** Die vorhandene Vorfeldszene (`KeyArt.svelte`) ist die
      endgültige Lösung, keine Notlösung bis zu einer gemalten Version.
- [ ] **P3 · Ereignisbilder** existieren nicht; Fallback ist ein Icon aus dem
      Icon-Set, das ist ungeprüft. Sollten sie einmal gemalt werden (Prompts in
      `docs/art-prompts.md`), einmal eine Beispieldatei in `app/public/art/`
      ablegen und prüfen, dass sie ohne Codeänderung erscheint.
- [ ] **P3 · Neue Icons** (Megafon, Fass, Klemmbrett) im Artboard
      `app/artboards/icons.html` bei 15 px ansehen — bisher nur im Seitenmenü.

# Grafik-Plan: Einbindung und Reihenfolge

Was gebaut wird, in welcher Reihenfolge, und wo es im bestehenden UI landet.
Die Stilregeln stehen in [art-direction.md](art-direction.md), die Prompts für
Raster-Assets in [art-prompts.md](art-prompts.md).

## Ausgangslage

Das Spiel hatte bis hierher **keine einzige Grafik**. Alles Sichtbare war Text,
CSS und Canvas-Primitive:

- Navigation: Unicode-Zeichen `⌂ ⇄ ✈ ⊕ €` in `app/src/App.svelte`
- Flugzeugmarkt: neun Zahlenspalten, kein Bild — dort entscheidet der Spieler
  über 28 bis 232 Mio.
- Acht Konkurrenten mit Namen, Basis und Persönlichkeit, aber ohne jede
  visuelle Identität
- Karte: Flughäfen als `ctx.arc`-Kreise, Flugzeuge als nackte Pfeilspitze
- Startbildschirm: `<h1>Airline</h1>` über zwei Eingabefeldern

Das Fundament stand allerdings schon: `lib/design/tokens.css` definiert eine
vollständige Farb- und Dichte-Sprache. Grafik wird daran angeschlossen, nicht
danebengestellt.

---

## A — Konkurrenz bekommt Gesichter

Die Konkurrenz-KI (Persönlichkeiten, `opportunity_score`, Netz-Tausch) ist im
UI unsichtbar: acht Zeilen Text. Größter Hebel pro Aufwand.

### A1 · Airline-Wappen, prozedural (SVG)

Ein deterministischer Generator statt acht gezeichneter Logos — denn **der
Spieler benennt seine Airline frei**, und ein Spieler ohne Logo neben acht
Konkurrenten mit Logo wäre der falsche Eindruck.

```
crest(name) → hash(name) → { form, teilung, primär, sekundär, symbol, monogramm }
```

- 6 Wappenformen: Rundschild, Spitzschild, Kreis, Hexagon, Banner, Raute
- 5 Teilungen: voll, horizontal, diagonal, Chevron, Ring
- 8 Symbole: Schwinge, Kranich, Stern, Anker, Berg, Welle, Sonne, Pfeil
- 12 kuratierte Farbpaare, abgestimmt auf die Tokens, nie `--accent`
- Monogramm aus den Initialen, wenn kein Symbol gezogen wird

Deterministisch heißt: dieselbe Airline hat in jedem Spielstand dasselbe Wappen,
ohne dass etwas gespeichert werden muss. Ein Test friert die Ausgabe für die
acht Content-Namen ein.

**Einbindung:** Marktanteils-Rangliste im `LiveView` · Konkurrenzliste im `Hub` ·
Streckenkonflikt in `Network` (dort zeigt `RouteView.competing_offers` heute nur
eine Zahl) · `TitleBar` für die eigene Airline.

### A2 · Persönlichkeits-Portraits (Raster, mit Vektor-Stufe dazwischen)

Acht Prompts in [art-prompts.md](art-prompts.md#1-konkurrenz-portraits) — für
den Fall, dass sie einmal extern erzeugt werden. Da diesem Projekt kein
Bildgenerator zur Verfügung steht, sind die acht Figuren zusätzlich als
Vektorgrafik gezeichnet (`portrait-art.ts`): dieselbe Beschreibung, dieselbe
Handschrift, ohne externes Werkzeug. `Portrait.svelte` prüft in dieser
Reihenfolge: gemalte Datei → gezeichnetes Porträt → Wappen. Das Spiel
funktioniert also auch ohne ein einziges Raster-Asset vollständig und mit
Gesichtern statt bloßer Wappen.

**Einbindung:** neuer Screen **Konkurrenz** — Liste aller Gesellschaften samt
Spieler, dazu ein Detailpanel mit Portrait, Wappen, Beschreibung der
Persönlichkeit, Marktanteil und der Zahl der gemeinsamen Strecken. Das ist
zugleich der erste Ort, an dem dem Spieler die KI-Persönlichkeiten überhaupt
erklärt werden.

*Umgesetzt als eine Zahl statt einer Streckenliste:* `contestedRoutes` wird im
Kern gezählt. Acht Gesellschaften mit je zwanzig Strecken wären 160 Einträge in
jedem Snapshot, bei bis zu sechzehn Snapshots pro Sekunde — für eine Frage, die
ein Integer breit ist.

---

## B — Flotte und Flugzeugmarkt (SVG)

### B1 · Seitenansichten, fünf Muster

Gemeinsame Konstruktionslinie (gleiche Fensterhöhe, gleiche Fahrwerkslage),
sodass die fünf Muster nebeneinander eine Familie ergeben und der
Größenunterschied **maßstäblich stimmt** — 70 Sitze gegen 380 soll man sehen,
nicht lesen.

| Muster | Merkmale |
|---|---|
| Meridian RJ-70 | Kurzer Rumpf, T-Leitwerk, Hecktriebwerke |
| Aeris 150 | Klassischer Narrowbody, zwei Flügeltriebwerke |
| Aeris 190LR | Gestreckter Narrowbody, Winglets |
| Continental 280 | Widebody, zwei große Triebwerke, hohes Leitwerk |
| Continental 380X | Sehr langer Widebody, vier Triebwerke |

Drei Detailstufen im selben `viewBox`:

- **micro** (< 32 px): reine Silhouette — Karte
- **inline** (48–96 px): Silhouette, Fenster, Triebwerke — Tabellenzeilen
- **hero** (> 200 px): plus Türen, Fahrwerk, Leitwerksfläche — Detail-Panels

Die Livree ist **nicht** Teil der Silhouette: der Rumpf trägt eine Fläche, die
mit der Wappenfarbe der besitzenden Airline gefüllt wird, das Leitwerk zeigt in
der hero-Stufe das Wappen. So sieht man auf der Karte, wessen Maschine fliegt.

### B2 · Weitere Grafik

- **Zustand** statt nackter Prozentzahl: die Silhouette wird mit steigendem
  Verschleiß matter, ab einer Schwelle mit Wartungssymbol.

  *Umgesetzt über die Lackfarbe.* Transparenz und Entsättigung wurden zuerst
  probiert und lesen beide nicht: das Flugzeug ist zu vier Fünfteln creme und
  grau, also bringt Ausblenden auf hellem Panel nichts und Entsättigen einer
  fast farblosen Fläche ebenso wenig. Der Verschleiß muss die Körperfarbe
  selbst verschieben. Auch dann bleibt es ein weiches Signal — der genaue Wert
  steht im Balken daneben, das Wartungssymbol trägt die Handlungsaufforderung.
- **Sitzplan** als schematische Draufsicht, Reihen aus der Sitzzahl generiert —
  bereitet den späteren Klassen-Konfigurator vor.
- **Reichweiten-Ring** im Markt-Detail: verfügbare Reichweite als Kreis auf
  einer Mini-Karte um die Heimatbasis. Beantwortet die eigentliche Kauffrage
  („wohin komme ich damit?") direkt.

**Einbindung:** neue erste Spalte in `Market.svelte` und `Fleet.svelte`
(`priority: 'primary'`, 56 px, inline-Stufe); Detail-Panel mit hero-Stufe.

---

## C — Startbildschirm und Identität

- **C1 · Spiel-Logo (SVG):** Wortmarke „AIRLINE" mit einer stilisierten
  Schwinge, die den Schriftzug durchschneidet. Skaliert in einer Datei für
  Titelleiste, Startbild und Ladebildschirm.
- **C2 · Key Art — entschieden als Vektor.** `KeyArt.svelte` zeichnet die
  Vorfeldszene aus der Flugzeuggeometrie, hell für den Start und dunkel für
  das Laden. Das ist die endgültige Fassung, kein Fallback bis zu einer
  gemalten Version — dieses Projekt hat keinen Bildgenerator zur Hand, und
  die gezeichnete Szene erreicht dieselbe Handschrift wie der Rest des Spiels.
  Der Bildbereich hinter dem Formular wird abgedunkelt.
- **C3 · App-Icon:** das heutige PIL-generierte `src-tauri/icon-source.png`
  bekommt die Handschrift aus C1 und wird über die Tauri-Icon-Pipeline neu
  erzeugt.
- **C4 · Ereignisbilder:** [Prompts](art-prompts.md#3-ereignisbilder-wenn-das-ereignissystem-kommt)
  liegen bereit, sobald das Ereignissystem kommt. Fallback ist ein Icon.

---

## D — Karte und Icon-Set (SVG)

### D1 · Icon-Set statt Unicode

Die fünf Navigationszeichen rendern auf jeder Plattform anders und passen zu
keiner Handschrift. Ersetzt durch ~24 eigene Icons: die fünf Navigationspunkte,
Zeitsteuerung (Pause, x1–x16, Tag überspringen), Kredit, Wartung, Verspätung,
Wetter, Warnung, Speichern, Sortierpfeile, Info-Affordanz für die Tap-Tooltips.
24 px Grid, 2 px Kontur, `currentColor`.

### D2 · Kartenmarker

- **Flugzeuge:** micro-Silhouette aus B1 statt der Pfeilspitze, zum Kurs
  gedreht, nach Wappenfarbe eingefärbt, Größe nach Muster gestaffelt. Unterhalb
  eines Zoomlevels zurück auf den Pfeil — Lesbarkeit vor Detail.
- **Flughäfen:** dreistufig nach Catchment statt Einheitskreis; die eigene Basis
  mit Wappen.
- **Störungen:** Wetter- und Verspätungssymbole aus D1, an die Route geheftet.

Alles bleibt Canvas2D — SVG-Pfade werden einmalig in `Path2D` übersetzt und
gecacht. Kein Renderpfadwechsel, keine Performance-Regression; der
Frame-Zeit-Vergleich vorher/nachher gehört zur Abnahme.

---

## Reihenfolge

Bewusst so geschnitten, dass **jeder Schritt für sich abschließbar** ist. G1 und
G2 allein heben das Spiel bereits sichtbar, auch wenn danach nichts folgt.

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **G0** | `art-direction.md`, `lib/art/`-Gerüst, `Icon.svelte` + Registry | Ein Icon rendert in beiden Themes und beiden Dichten korrekt |
| **G1** | Icon-Set (D1), Unicode ersetzt | Keine Textglyphe mehr im UI; `svelte-check` 0 Fehler |
| **G2** | Wappen (A1) in Hub, LiveView, Network, TitleBar | Acht Konkurrenten + Spieler unterscheidbar; Determinismus-Test grün |
| **G3** | Flugzeug-Silhouetten (B1) in Markt und Flotte | Fünf Muster, drei Stufen, Größenverhältnis maßstäblich |
| **G4** | Kartenmarker (D2) | Frame-Zeit nicht schlechter als vorher — gemessen, nicht geschätzt |
| **G5** | Logo (C1), Startbildschirm, App-Icon (C3) | Startbildschirm ohne Raster-Datei ansehnlich, mit Datei besser |
| **G6** | Vektor-Porträts (A2) + Ladepfad für eine gemalte Datei; Key Art (C2) endgültig als Vektor | Acht Porträts gezeichnet und geprüft; eine gemalte Portrait-Datei in `public/art/` würde ohne Code-Eingriff erscheinen |
| **G7** | Markt-/Flotten-Extras (B2) | — |

Nach jedem Schritt: `svelte-check`, Web-Build, Tauri-Build, Bundle-Größe
protokolliert.

## Was dieser Plan bewusst nicht tut

- **Kein Umbau der Datenflächen.** Tabellen, Chips und Zahlen bleiben. Grafik
  kommt in eigene Panels und in genau eine neue Spalte je Tabelle.
- **Keine Animation** außer der bestehenden Kartenbewegung.
- **Keine Raster-Assets im Repository, bevor sie existieren.** Jeder Raster-Slot
  hat einen Vektor-Fallback, der für sich funktioniert.
- **Keine externe Bibliothek.** Die Handschrift ist der Punkt.

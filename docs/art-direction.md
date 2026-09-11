# Art Direction

Die Regeln, nach denen jede Grafik in diesem Spiel entsteht — für handgezeichnetes
SVG genauso wie für extern erzeugte Raster-Assets. Sie stehen hier, damit der Look
nicht bei der fünften Grafik auseinanderläuft.

## Grundhaltung: Akzente in Slots

Das Spiel hat zwei Oberflächen, und nur eine davon bekommt Comic-Charakter.

**Die Datenflächen bleiben nüchtern.** Tabellen, Zahlen, Chips, Balken, das
Chrome — das ist eine Informationsoberfläche, und ihre Zeilenhöhe von 26 px und
die fünfstufige Farbkodierung aus `tokens.css` sind das Werkzeug des Spielers.
Dort kommt keine Illustration, keine Textur, kein Hintergrundbild hin.

**Der Comic lebt in abgegrenzten Flächen:** Konkurrenz-Portraits, Flugzeug-
Illustrationen, Startbildschirm, Ereignisbilder, Kartenmarker. Der Kontrast ist
die Absicht — die Zahlen sind ernst gemeint, die Welt drumherum nicht ganz.
Das ist die Aufteilung, die Airline Tycoon hatte.

## Handschrift

| Merkmal | Festlegung | Warum |
|---|---|---|
| Kontur | Durchgehende Außenkontur, 2–3 px bei 24 px Icon-Größe, leicht ungleichmäßig | Comic-Anmutung entsteht über die Linie, nicht über Farbe |
| Ecken | Gerundete Kappen und Gehrungen, keine spitzen Winkel | Freundlich statt technisch |
| Perspektive | Streng orthogonal: Flugzeuge in reiner Seitenansicht, Flughäfen frontal | Erlaubt eine gemeinsame Silhouettenreihe über alle Muster |
| Schattierung | Genau zwei Werte je Fläche (Grundton + eine dunklere Seite), keine Verläufe | Bleibt bei 16 px lesbar, bleibt klein, bleibt themebar |
| Palette | Ausschließlich Token-Farben aus `tokens.css` | Grafik darf die Farbkodierung der Tabellen nicht entwerten |
| Proportion | Leicht überzeichnet: kurze Rümpfe, große Triebwerke, große Köpfe | Der Tycoon-Ton, ohne albern zu werden |
| Tonalität | Trockener Humor, kein Slapstick | Die Zahlen daneben sind ernst gemeint |

### Farbe

Grafik zieht ihre Farben aus `app/src/lib/design/tokens.css` und aus keiner
anderen Quelle. Zwei Reservierungen sind bindend:

- **`--accent` (`#c1272d`) gehört der Navigation.** Aktive Navigationspunkte und
  destruktive Aktionen benutzen sie. Eine Illustration, die rot leuchtet, zieht
  den Blick von genau der Stelle weg, an der er sein soll.
- **Die Wertskala (`--value-great` … `--value-bad`) gehört den Zahlen.** Kein
  dekoratives Grün, kein dekoratives Rot.

Für Illustrationen bleibt: `--bg-chrome` und `--bg-chrome-dark` als Tiefen,
`--fg-inverse`/`--bg-panel` als Cremeflächen, `--highlight` (`#f2b705`) als
sparsamer Blickfang, dazu die zwölf kuratierten Wappenfarben aus
`lib/art/crest.ts`.

### Themefähigkeit

Jede Vektorgrafik muss im hellen Management-Theme **und** im dunklen
`.theme-live` funktionieren, in beiden Dichten (`comfortable` und touch unter
900 px bzw. bei `pointer: coarse`). Deshalb:

- SVG wird **inline** als Svelte-Komponente eingebettet, nicht als `<img src>`.
  Nur so erbt es `currentColor` und CSS-Variablen.
- Icons zeichnen ausschließlich in `currentColor` — nie in einer festen Farbe.
- Illustrationen mit Eigenfarbe definieren ihre Flächen über CSS-Variablen mit
  Fallback, damit ein Theme sie überschreiben kann.

## Harte Regeln

1. **Keine realen Marken.** Das Content-Set ist bewusst generisch („Meridian
   RJ-70", „Continental 380X", „Lufttransal"). Keine Hersteller-Silhouette, die
   eindeutig identifizierbar ist, kein reales Airline-Logo, kein realer Mensch.
2. **Kein Text in Raster-Assets.** Schrift gehört ins DOM — wegen Lokalisierung,
   Skalierung und Lesbarkeit. Prompts enthalten deshalb immer
   `no text, no lettering, no watermark`.
3. **Jeder Raster-Slot hat einen Vektor-Fallback.** Das Spiel muss ohne eine
   einzige Bilddatei vollständig und ansehnlich sein. Kein Platzhalterkasten,
   kein „Bild fehlt".
4. **Keine Animation** außer der bestehenden Kartenbewegung. Sie kostet Bundle
   und Akku und löst kein Problem, das dieses Spiel hat.
5. **Keine externe Icon- oder Illustrationsbibliothek.** Die Handschrift ist der
   Punkt; ein Fremdset hätte eine andere.
6. **Keine Schrift in der Wortmarke.** Ein Logo in `system-ui` ist auf Windows,
   macOS und Android ein anderes Logo. Die sieben Buchstaben sind gezeichnet.

**Ausnahme zur Akzent-Regel:** Die Marke selbst (Plate-Keil, App-Icon, Favicon)
trägt `--accent`. Sie steht nur auf dem Startbildschirm und außerhalb der
Anwendung, also nie neben einer aktiven Navigation, mit der sie konkurrieren
könnte.

## Größenbudget

Der Web-Build liegt heute bei rund 148 kB JS, 370 kB WASM und 32 kB
`land.json`. Grafik darf das nicht kippen:

| Posten | Budget |
|---|---|
| Icon-Set (~24 Icons) | < 6 kB |
| Flugzeug-Silhouetten (5 Muster, 3 Stufen) | < 8 kB |
| Wappen-Generator | < 3 kB |
| **Vektor gesamt** | **< 20 kB** |
| Portrait (WebP 512×512) | ≤ 40 kB, lazy |
| Key Art (WebP 16:9) | ≤ 250 kB, lazy |

Raster-Assets werden ausnahmslos lazy geladen und zählen damit nicht ins
Startbudget. Nach jedem Grafikschritt wird die Bundle-Größe protokolliert.

## Wo die Grafik lebt

```
app/src/lib/art/
  Icon.svelte          Icon-Renderer, Pfade aus der Registry
  icons.ts             Name → SVG-Pfaddaten
  Aircraft.svelte      Seitenansicht je Muster, drei Detailstufen
  aircraft-art.ts      type_id → Silhouette, Fallback nach Sitzzahl
  Crest.svelte         Airline-Wappen
  crest.ts             deterministischer Generator aus dem Namen
  Logo.svelte          Marke und Wortmarke
  logo.ts              gezeichnetes Alphabet + Markengeometrie
  Portrait.svelte      Raster-Portrait → Vektor-Porträt → Wappen
  portrait-art.ts      acht gezeichnete Konkurrenz-Gesichter
  VectorPortrait.svelte Renderer für portrait-art.ts
  KeyArt.svelte        Startbild, Fallback auf eine gezeichnete Vorfeldszene
app/public/art/        Raster-Assets: portraits/, keyart/, events/
```

Getrennt von `lib/design/` (Komponenten) und `lib/map/` (Projektion und Canvas),
weil Grafik von beiden benutzt wird und zu keinem von beiden gehört.

## Vollständigkeit als Test

Ein Test prüft, dass jedes `type_id` aus `content/aircraft_types.json` eine
Silhouette hat und jeder Name aus `content/competitors.json` ein Wappen erzeugt.
Ein neues Flugzeugmuster soll die Darstellung nicht still brechen, sondern den
Test rot machen.

## Rechte

Alle Vektorgrafiken entstehen im Projekt. Raster-Assets werden mit den Prompts
aus [art-prompts.md](art-prompts.md) erzeugt oder beauftragt; Herkunft und
Werkzeug jedes Assets gehören nach `app/public/art/CREDITS.md` — vor einer
Veröffentlichung ist das ohnehin erforderlich.

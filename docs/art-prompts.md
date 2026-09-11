# Prompt-Katalog für Raster-Assets

Alles, was nicht als SVG entsteht, wird mit diesen Prompts erzeugt. Die
Stilregeln stehen in [art-direction.md](art-direction.md) und sind hier bereits
eingearbeitet — Prefix und Suffix nicht verändern, sonst verliert die Sammlung
ihren Zusammenhalt.

## Wie das benutzt wird

1. Prompt aus diesem Dokument nehmen: **Prefix + Mitte + Suffix**, in dieser
   Reihenfolge, als ein Prompt.
2. Erzeugen — geeignet sind Midjourney v7 (`--ar 1:1 --style raw`), Ideogram,
   oder ein lokales SDXL mit einem Ligne-claire-LoRA.
3. Auf Zielgröße bringen und als WebP speichern (`cwebp -q 82`).
4. Unter dem angegebenen Dateinamen in `app/public/art/…` ablegen.
5. Zeile in `app/public/art/CREDITS.md` ergänzen: Datei, Werkzeug, Datum.

**Kein Code-Eingriff nötig.** Die Ladeschicht sucht die Datei am angegebenen
Pfad; ist sie da, wird sie benutzt, ist sie es nicht, greift der Vektor-Fallback.
Das Spiel ist ohne jedes Asset aus diesem Dokument vollständig spielbar.

---

## 1. Konkurrenz-Portraits

**Ablage:** `app/public/art/portraits/<slug>.webp`
**Größe:** 512 × 512, ≤ 40 kB
**Fallback:** acht handgezeichnete Vektor-Porträts (`lib/art/portrait-art.ts`,
`VectorPortrait.svelte`) — dieselben acht Figuren aus den Prompts unten, im
selben Ligne-claire-Stil wie Flugzeuge und Wappen gezeichnet statt gemalt,
weil diesem Projekt kein Bildgenerator zur Verfügung steht. Erst wenn keine
Datei *und* kein gezeichnetes Porträt zu einem Namen passt (praktisch: nur der
Spieler selbst), greift zuletzt das bloße Wappen.

### Prefix (bei allen acht identisch)

```
Character portrait, head and shoulders, 2D comic illustration in a clean European
ligne-claire style. Bold uniform ink outlines, flat colour fills with exactly one
darker shade per surface, no gradients, no rendering. Muted warm palette: cream
#f6f5f1, charcoal #26262a, muted olive, dusty blue. Neutral off-white background,
subtle vignette. Facing slightly off-camera, three-quarter view. Square 1:1
composition, head occupies the upper two thirds. Airline industry setting, 1990s.
```

### Suffix (bei allen acht identisch)

```
No text, no logos, no watermark, no lettering of any kind. Consistent line weight
throughout.
```

### Die acht Mitten

Vier Persönlichkeiten aus `sim-ai`, je zwei Ausprägungen — damit „Nordwind
Express" und „Baltic Wings" nicht dieselbe Person sind.

| Datei | Airline | Persönlichkeit | Mitte |
|---|---|---|---|
| `nordwind-express.webp` | Nordwind Express | LowCost | `A wiry, restless man in a rumpled short-sleeved shirt with a loosened tie and a cheap plastic name badge, sleeves rolled up, holding a pocket calculator. Sharp cost-cutting grin, tired eyes, thinning hair.` |
| `baltic-wings.webp` | Baltic Wings | LowCost | `A brisk woman in a plain unbranded polo shirt with a headset around her neck, arms crossed, a clipboard tucked under one arm. Blunt practical expression, no jewellery, hair tied back.` |
| `lufttransal.webp` | Lufttransal | Premium | `A composed older man in an immaculate double-breasted suit with a silk pocket square, silver hair, gold-rimmed glasses. Faintly condescending half-smile, chin slightly raised.` |
| `alpina.webp` | Alpina | Premium | `An elegant woman in a tailored charcoal jacket with a discreet silk scarf and pearl earrings, perfect posture. Cool measured expression, appraising gaze.` |
| `hanseatic-air.webp` | Hanseatic Air | RegionalIncumbent | `A stout, weathered man in a worn captain's jacket with faded braid on the sleeves, an unlit pipe in hand, grey beard. Immovable, contented, sceptical of anything new.` |
| `danube-air.webp` | Danube Air | RegionalIncumbent | `A middle-aged woman in a slightly dated uniform blazer, reading glasses pushed up into her hair, a coffee cup in hand. Patient, unimpressed, deeply institutional.` |
| `vuelo-sur.webp` | Vuelo Sur | Expansionist | `A young man in an open-collared shirt with expensive sunglasses pushed up on his forehead, leaning forward, gesturing mid-sentence. Ambitious, over-caffeinated energy.` |
| `iberflight.webp` | Iberflight | Expansionist | `A sharply dressed woman in a bold blazer with a wide confident smile, pointing at something off-frame. Aggressive optimism, an unfolded map visible at the edge of frame.` |

Der Dateiname ist der sluggifizierte Airline-Name aus `content/competitors.json`.
Kommt ein Konkurrent dazu, gilt dasselbe Muster; ohne Datei erscheint sein
Wappen.

---

## 2. Key Art

**Entscheidung: entfällt.** Die gezeichnete Vorfeldszene aus derselben
Flugzeuggeometrie (`KeyArt.svelte`) ist die endgültige Lösung, kein Platzhalter
bis zu einer gemalten Version. Die Prompts bleiben hier stehen, falls das
irgendwann anders entschieden wird.

**Ablage, falls doch gemalt wird:** `app/public/art/keyart/title.webp` und
`title-night.webp`
**Größe:** 1920 × 1080, ≤ 250 kB

### Startbildschirm (Tagfassung)

```
Wide cinematic 2D comic illustration in a clean European ligne-claire style, bold
uniform ink outlines, flat colour fills with one shade of shadow per surface, no
gradients. A busy 1990s airport apron at golden hour seen from a low angle: three
airliners of different sizes parked at gates with jet bridges, ground crew with
baggage carts, a fuel truck, a control tower in the middle distance. Warm palette
of cream #f6f5f1, deep charcoal #26262a, dusty red #c1272d and amber #f2b705.
Slightly exaggerated cartoon proportions: stubby fuselages, oversized engines.
Composition leaves the left third relatively empty and low-contrast. No text, no
brand names, no airline logos, no lettering, no watermark. 16:9.
```

Das leere linke Drittel ist kein Zufall: dort stehen Logo und die beiden
Eingabefelder des Startformulars.

### Ladebildschirm (Nachtfassung)

Dieselbe Szene, dieser Austausch im Prompt:

```
…at night under sodium apron floodlights, wet tarmac reflecting the lights, deep
charcoal #26262a and #17171a dominant, warm amber #f2b705 pools of light, a
single aircraft being towed…
```

---

## 3. Ereignisbilder (wenn das Ereignissystem kommt)

**Ablage:** `app/public/art/events/<event-id>.webp`
**Größe:** 768 × 512 (3:2), ≤ 60 kB
**Fallback:** ein Symbol aus dem Icon-Set

### Prefix

```
2D comic illustration in a clean European ligne-claire style, bold uniform ink
outlines, flat colour fills with one shade of shadow per surface, no gradients.
Muted warm palette: cream #f6f5f1, charcoal #26262a, dusty red #c1272d, amber
#f2b705. 1990s aviation setting. 3:2 landscape composition, single clear focal
subject.
```

### Suffix

```
No text, no logos, no watermark, no lettering of any kind.
```

### Motive

| Datei | Mitte |
|---|---|
| `strike.webp` | `Ground crew standing idle beside an unloaded baggage cart in front of a parked airliner, arms folded, hand-lettered picket signs held blank and turned away from the viewer.` |
| `volcanic-ash.webp` | `A grey ash plume drifting across a pale sky over an empty airport apron, aircraft parked in a row under a thin layer of dust, one figure sweeping.` |
| `oil-shock.webp` | `A fuel truck parked beside an airliner, the driver looking at a fuel gauge with alarm, the tanker body dominating the frame from a low angle.` |
| `storm.webp` | `An airliner on a rain-lashed apron at dusk, windsock stretched horizontal, ground crew in wet-weather gear leaning into the wind.` |
| `trade-fair.webp` | `A crowded airport terminal concourse with a dense queue of travellers carrying identical branded-blank exhibition cases, departure boards blank.` |

---

## 4. Was ausdrücklich nicht per Prompt entsteht

Diese Dinge sind SVG im Repository und kommen nie aus einem Generator — sie
müssen exakt, klein, themebar und deterministisch sein:

- Das Icon-Set (`lib/art/icons.ts`)
- Die Flugzeug-Seitenansichten (`lib/art/aircraft-art.ts`)
- Die Airline-Wappen (`lib/art/crest.ts`, prozedural aus dem Namen)
- Das Spiel-Logo und das App-Icon
- Sämtliche Kartenmarker

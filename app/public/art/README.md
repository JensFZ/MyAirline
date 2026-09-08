# Raster-Assets

Dieses Verzeichnis ist absichtlich fast leer. Die gemalten Bilder gehören nicht
ins Repository — sie werden mit den Prompts aus [`docs/art-prompts.md`](../../../docs/art-prompts.md)
erzeugt und hier abgelegt.

**Eine Datei ablegen genügt.** Es gibt keine Registry, keine Liste, keinen
Code-Eingriff. Die Komponenten suchen den Pfad; ist die Datei da, wird sie
benutzt, ist sie es nicht, zeichnet der Vektor-Fallback. Das Spiel ist ohne
jede Datei aus diesem Verzeichnis vollständig spielbar.

| Verzeichnis | Datei | Fallback |
|---|---|---|
| `portraits/` | `<airline-slug>.webp`, 512×512 | das prozedurale Wappen der Airline |
| `keyart/` | `title.webp`, `title-night.webp`, 1920×1080 | eine gezeichnete Vorfeldszene |
| `events/` | `<event-id>.webp`, 768×512 | ein Symbol aus dem Icon-Set |

Der Airline-Slug entsteht aus dem Namen in `content/competitors.json` über
`slug()` in `app/src/lib/art/portraits.ts` — Kleinschreibung, Umlaute
transliteriert, alles andere zu Bindestrichen. „Nordwind Express" wird zu
`nordwind-express`.

Wer eine Datei ergänzt, trägt sie in [`CREDITS.md`](CREDITS.md) ein.

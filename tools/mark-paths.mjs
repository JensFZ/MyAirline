/*
 * Prints the application mark as JSON, for tools/build_icon.py.
 *
 * The icon rasteriser is Python, because that is where the image library is,
 * and Python cannot import TypeScript. Rather than have it read path data out
 * of logo.ts with regular expressions - which was the first version, and broke
 * the moment the mark stopped being a literal string - it asks Node, which can
 * import the real module.
 *
 *   node --experimental-strip-types tools/mark-paths.mjs
 */
import {
  MARK_PLATE,
  MARK_WEDGE,
  MARK_CRAFT,
  MARK_CRAFT_TRANSFORM,
  MARK_COLORS,
} from '../app/src/lib/art/logo.ts';

process.stdout.write(
  JSON.stringify(
    {
      plate: MARK_PLATE,
      wedge: MARK_WEDGE,
      craft: MARK_CRAFT,
      craftTransform: MARK_CRAFT_TRANSFORM,
      colors: MARK_COLORS,
    },
    null,
    2,
  ),
);

# Craft Anything — design reference (fonts, themes, sizes, UI/UX)

Notes taken from the Craft Anything source, mainly `crates/ui-egui/src/theme.rs` (its design system), for reference when styling Pelican Stats. Values are copied as facts; no code was copied.

## Look and feel
- "A calm desktop look": neutral graphite (dark) or warm near-white (light) surfaces, a slightly darker sidebar, lightly rounded cards and controls, sentence-case text everywhere, ink-filled main buttons.
- One app colour, indigo/blue, for highlights, progress, links and selection.
- Fixed scales: every text size, gap, icon size and padding comes from a short list (below), never an ad-hoc number.

## Fonts
| Use | Font | Notes |
|---|---|---|
| Interface text | **Figtree** (variable) | three weights from one file: Regular 400, Medium 500, Semibold 600; headings use Semibold |
| Code, paths, numbers | **JetBrains Mono** Regular | |
| Web viewer (`apps/craft-anything-web`) | **DM Sans** Regular / Bold | |
| Other scripts | optional "craft-fonts" fallbacks (e.g. Nanum Gothic, BIZ UDPGothic), sans faces first | |
| HTML reports | `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace` for code | |

Font files live in `assets/fonts/` (OFL licence).

## Type scale (points)
| Token | Size | Use |
|---|---|---|
| TITLE | 26 | screen title |
| SECTION | 18 | step / dialog title |
| CARD | 16 | card or list-item title |
| LEAD | 17 | line under a title |
| BODY | 15 | reading text |
| SMALL | 14 | secondary text, list rows |
| LABEL | 13 | small-control labels, section captions |
| CAPTION | 12 | fine print: paths, counts, notes |
| TINY | 11 | tags in tight spots |
| CODE | 12.5 | JetBrains Mono |

## Spacing, shape and sizes
- Spacing steps: 2, 4, 8, 12, 16, 24, 32. Item spacing 8×8; button padding 12 horizontal.
- Padding: menu 4, tight 8, panel 12, card 16, roomy 24, row 16×12, bar 16×8.
- Corner radius: 4 (tags, segments), 6 (controls, fields), 8 (cards, dialogs).
- Control heights: Small 24, Medium 32, Large 40, Hero 48.
- Icons: 12, 14, 16, 20, 24, 32.
- Strokes 1 px. Settings layout widths: rail 720, labels 560, controls 400, content inset 14.

## Themes
Two themes plus "system" (default: follow the OS appearance; dark when unknown).

| Token | Studio (dark) | Studio Light |
|---|---|---|
| chrome (title bar, rails) | #101014 | #E9E8E4 |
| canvas | #121316 | #F2F1EE |
| card | #1B1C1F | #FAF9F7 |
| card border | #343436 | #CECDCB |
| raised | #222325 | #E9E8E4 |
| field | #222326 | #FFFFFF |
| field border | #6C6C6C | #868585 |
| hover / pressed | #2A2B2E / #333437 | #E4E4E1 / #DBDAD8 |
| text | #F2F1EE | #101014 |
| text dim / faint | #B3B3B2 / #8D8D8D | #3D3D40 / #5D5C5E |
| icon | #A8A8A6 | #4F4F52 |
| accent (brand) | #1659C4 | #1659C4 |
| accent hover | #2D81FF | #2D81FF |
| accent as text | #74AAFF | #1659C4 |
| accent soft wash | #2D81FF @ alpha 44 | #2D81FF @ alpha 28 |
| text on accent | white | white |
| separator | #242527 | #DBDAD8 |
| shadow | black @ 120 | black @ 20 |
| danger | #FF6259 | #B3261E |
| warning | #E0A23A | #9A6700 |
| success | #5BBF8F | #127536 |
| code background | #060607 | #E9E8E4 |

Confidence colours (evidence): seen it #3FB27F, worked out #5B8DEF, best guess #E0A23A, unknown #8A8A93.

## UX patterns worth reusing
- Fields are a shade lighter than the card they sit on so they read as "something to use".
- Brand blue meets WCAG AA with white text; a lighter ink blue is used for text on dark backgrounds.
- Sentence case for all labels; plain, short wording for non-coders.

## Pelican Stats today (for comparison)
Light egui theme, Menlo 12.5 pt for results/commands, Helvetica for the interface (fallback Hack / Ubuntu-Light), accent #1C5CA0, errors #C81E1E.

# Bundled faces

Built into `duskytunes-ui` (`crates/duskytunes-ui/src/theme.rs`), so no system font install is needed.
They are fixed weights cut from the variable originals.

| File | Used for | Source | License |
| --- | --- | --- | --- |
| `Geologica-Regular.ttf`, `Geologica-SemiBold.ttf` | Text, controls and numbers | [google/fonts `ofl/geologica`](https://github.com/google/fonts/tree/main/ofl/geologica) | SIL OFL 1.1, `Geologica-OFL.txt` |
| `GrenzeGotisch-SemiBold.ttf` | Titles on a dark ground | [google/fonts `ofl/grenzegotisch`](https://github.com/google/fonts/tree/main/ofl/grenzegotisch) | SIL OFL 1.1, `GrenzeGotisch-OFL.txt` |
| `Forum-Regular.ttf` | Titles on a light ground | [google/fonts `ofl/forum`](https://github.com/google/fonts/tree/main/ofl/forum) | SIL OFL 1.1, `Forum-OFL.txt` |

`faces/` holds the type of the other interfaces. Each file is one weight, cut down to Latin letters
(the brush face: numbers and a few signs), some set tighter for titles, and named "Dt ..." since a
changed font may not carry the original's name. Only the interface in use loads its own.

| File | Interface | Made from |
| --- | --- | --- |
| `DtGrotesk*` | Minimal | Hanken Grotesk |
| `DtFlex-*` | Material You | Google Sans Flex |
| `DtRound-*` | Glass | Manrope |
| `DtDidone*` | Magazine | Bodoni Moda |
| `DtPixel-*`, `DtPress-*` | Arcade | Pixelify Sans, Press Start 2P (without the joined fi, which reads as an A) |
| `DtBang-*`, `DtComic-*` | Comic | Bangers, Comic Neue |
| `DtMincho-*`, `DtBrush-*` | Ink | Shippori Mincho, Yuji Boku |
| `DtSigns-*` | Metro | Overpass |
| `DtOrbit-*` | Cosmos | Jost |
| `DtPen-*`, `DtTyped-*` | Scrapbook | Reenie Beanie, Special Elite |
| `DtMarquee-*`, `DtDeco-*` | Deco | Limelight, Josefin Sans |
| `DtSystem-*` | Desktop, with `DtPress-*` for its lamps | Arimo |
| `DtTitle-*` | Cinema, with `DtOrbit-*` for text | League Gothic |
| `DtDial-*` | Chrono | Marcellus |
| `DtRace-*` | Grand Prix | Barlow Condensed |
| `DtCard-*`, `DtTable-*` | Cards | Gloock, Lustria |
| `DtPlan-*` | Blueprint | Jura |
| `DtGrain-*`, `DtShade-*` | Dither | Instrument Serif, Instrument Sans |
| `DtChrome-*` | Mercury (with `DtShade-*`) | Syne |
| `DtWall-*`, `DtLabel-*` | Gallery | Newsreader, Familjen Grotesk |
| `DtSwim-*`, `DtLane-*` | Pool | Jost |
| `DtFlap-*`, `DtGate-*` | Departures | Sofia Sans Condensed |
| `DtGrand-*`, `DtScore-*` | Piano | Gilda Display, Alegreya Sans |
| `DtPeak-*`, `DtTrail-*` | Summit | Epilogue, Red Hat Display |

All of them are under the SIL OFL 1.1, `faces/OFL.txt`, except Special Elite, which is under the
Apache License 2.0, `faces/SpecialElite-Apache-2.0.txt`.

# Duskytunes skins

A skin is one `skin.json` that recolours Duskytunes: eight colours for the night and eight for the
day, plus the corners, the accent and how much of the cover shines through. Pick one in
Settings; editing its file repaints the running app at once.

- **Format reference:** [`docs/SKINS.md`](../docs/SKINS.md) — every key, the resolution order,
  live reload, the `system` skin, and matugen.
- **Schema:** [`skin.schema.json`](skin.schema.json) — reference it with
  `"$schema": "../skin.schema.json"`.
- **Validate:** `duskytunes-cli skin check skins/<id>` (also `skin list`, `skin show <id>`).

## Shipped skins

All of them have a night and a day version.

| Skin | Starts as | About |
| --- | --- | --- |
| **[Arcade](arcade/skin.json)** | night | Indigo, coin yellow and a bright pink, from the arcades. |
| **[Broadsheet](broadsheet/skin.json)** | day | Newsprint: warm paper, black ink and one deep red. |
| **[Concrete](concrete/skin.json)** | day | Grey slabs, black ink and safety orange. |
| **[Dusk](dusk/skin.json)** | night | The last light of the day: indigo sky, a peach horizon. |
| **[Ember](ember/skin.json)** | night | By the fire: deep umber, warm bone and amber. |
| **[Espresso](espresso/skin.json)** | night | Dark roast, crema and a touch of caramel. |
| **[Forest](forest/skin.json)** | night | Under tall pines: deep green, pale lichen, fresh moss. |
| **[Graphite](graphite/skin.json)** | night | Pencil on paper. Greys only, so the covers bring the colour. |
| **[Lavender](lavender/skin.json)** | night | A field in the evening: grey violet and soft purple. |
| **[Mist](mist/skin.json)** | day | Fog, slate and a quiet teal. |
| **[Neon](neon/skin.json)** | night | A city after midnight: ink blue, soft pink and a cool cyan. |
| **[Nordic](nordic/skin.json)** | night | Slate, frost and clear northern light. |
| **[Ocean](ocean/skin.json)** | night | Deep water and foam, with a coral accent. |
| **[Olive](olive/skin.json)** | night | Olive groves and old brass. |
| **[Paper](paper/skin.json)** | night | Our own: black paper, warm bone ink and one red sun. |
| **[Phosphor](phosphor/skin.json)** | night | The glow of an old green screen, with amber. |
| **[Porcelain](porcelain/skin.json)** | day | White china painted in cobalt blue. |
| **[Rosewood](rosewood/skin.json)** | night | Dusty rose on dark polished wood. |
| **[Saffron](saffron/skin.json)** | day | Spice market: ground saffron on warm cream. |
| **[Sage](sage/skin.json)** | day | Soft grey green, quiet and easy on the eyes. |
| **[Terracotta](terracotta/skin.json)** | day | Sun-baked clay and warm plaster. |
| **[Vapor](vapor/skin.json)** | night | An old poster in the sun: violet, pink and teal. |
| **[Velvet](velvet/skin.json)** | night | A lounge at closing time: dark wine and gilt. |
| **[Verdigris](verdigris/skin.json)** | night | Old copper: green patina, and the bright metal below it. |

## Contributing

Fork from Settings or copy `paper/`, edit, `duskytunes-cli skin check`, capture a preview, open a PR
into `skins/<id>/`. Full checklist — license (CC0/MIT), no proprietary fonts, 800×500 preview — is
in [`docs/SKINS.md`](../docs/SKINS.md#submitting-a-skin).

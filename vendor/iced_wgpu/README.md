# iced_wgpu 0.14.0, with cut corners

An unmodified copy of [`iced_wgpu` 0.14.0](https://crates.io/crates/iced_wgpu) (MIT, see `LICENSE`) but
for one thing: in `src/shader/quad.wgsl` and `src/shader/image.wgsl` a **negative corner radius cuts
the corner off straight** instead of rounding it. Every box and cover in Duskytunes is cut that way,
and drawing it in the renderer's own box shader costs exactly what a round corner does.

The workspace's `Cargo.toml` puts it in place of the published crate (`[patch.crates-io]`). To move to
a newer iced, copy the new version here and carry `cut_box_sdf` over.

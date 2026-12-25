# Les programmes graphiques, déjà compilés

GPUI les compile avec `fxc.exe`, qui n'existe que sous Windows. Ces seize fichiers sont ceux de `gpui-pre-d3d11` 0.3.16, compilés sur un PC Windows : ils permettent de fabriquer Calque depuis Linux, avec `GPUI_SHADERS_DIR`.

Quand `gpui-kit` change de version, les refaire : compiler Calque une fois sous Windows, puis recopier les `.cso` du dossier `native/target/…/build/gpui-pre-d3d11-…/out/`.

# Umber

A free, open-source 3D texturing application: layer-based PBR materials,
masks and painting on your meshes, with built-in access to CC0 material
libraries such as Poly Haven and ambientCG.

> Early development. Working: the PBR viewport, importing texture sets and
> meshes, a GPU layer stack with blend modes, masks (noise, grunge, edges,
> cavity, gradient), mask painting, saving/opening projects, HDRI
> lighting and texture export. Not built yet: AO baking.

## Start screen

At launch a start screen shows over the app:

- **New:** an empty project or the demo project.
- **Open:** a project, a mesh, or a material folder to import.
- **Recent projects:** the last projects you saved or opened. A project that
  has moved shows as *missing*; right-click it to remove it from the list.
  The same list is in **File → Open Recent**.

Click outside it or press Esc to close it. Untick *Show on startup* to stop it
appearing; **Help → Start Screen** brings it back. It is skipped when
command-line arguments are given. The header image is in
`apps/umber/assets/splash.jpg`, cropped from
`design/brand/splash-source.jpg`.

## Importing materials

**Library → Imported → Import Folder…** (or *File → Import Material Folder…*)
adds a folder to the library. It is scanned recursively for texture sets,
including `.zip` downloads, which are read in place without extracting.
Maps are recognised by common naming conventions (Poly Haven `_diff`,
`_rough`, `_nor_gl`, `_arm`…, ambientCG `_Color`, `_NormalGL`…), in PNG, JPG,
TGA, BMP and EXR. Double-click a material to add it as a texture fill layer.
Folders are remembered between runs; thumbnails are cached in the per-user
cache folder (`%LOCALAPPDATA%\Umber` on Windows).

For testing from the command line:

```bash
cargo run -p umber --release -- --library "path/to/materials" --apply "roof tiles"
```

To list what the scanner finds in a folder (and time decoding):

```bash
cargo run -p umber-assets --example scan --release -- "path/to/materials" --load
```

## Opening meshes

**File → Open Mesh…** (or the *Open Mesh…* button in the viewport, or drag a
file onto the window) loads glTF (`.gltf`/`.glb`), FBX, OBJ, or a `.zip`
containing one of those, such as a Poly Haven `.gltf.zip`. Meshes are converted
to Y-up metres, triangulated, welded, and framed in the viewport. Authored
normals are kept. Tangents are generated with MikkTSpace, so baked normal maps
line up. The *Sphere* button in the viewport goes back to the preview sphere.
Dropping a folder adds it to the material library.

Each texture layer has a **UV | Triplanar** projection setting.
*Triplanar* projects each map along the world X, Y and Z axes and blends the
three by surface direction, so it has no seams. The Tiling slider sets repeats
per unit of the fitted mesh. A mesh without UVs gets a simplified triplanar
preview of the selected material instead of the full layer stack, because
masks and painting are stored in UV space.

```bash
cargo run -p umber --release -- --mesh "path/to/model.fbx" --library "path/to/materials" --apply "roof tiles"
cargo run -p umber-mesh --example info --release -- "path/to/model.glb"
```

## Layers and masks

The layer stack is composited per texel on the GPU into base colour, height,
AO/roughness/metallic and normal maps. Those maps are what the viewport shows.
Layers are applied bottom to top. Each layer has:

- **Blend mode** (Normal, Multiply, Screen, Overlay, Add) and opacity.
- **Channels** it writes: base colour, roughness, metallic, height, normal, AO.
  Height stacks additively in Add mode. Normals are blended and renormalised.
- **Order**: the ▲ / ▼ buttons in the Layers panel.

A layer's **mask** (Properties → Mask) is a list of up to six components,
combined top to bottom with an operation (Replace, Multiply, Add, Subtract,
Max, Min), an opacity and an Invert toggle:

| Component | What it does |
|---|---|
| Paint | Brush strokes painted in the viewport |
| Noise | fBm gradient noise. Scale, detail, level, contrast |
| Grunge | Domain-warped noise with speckles, for dirt and rust |
| Edges | Convex edges from mesh curvature, with noise breakup |
| Cavity | Concave creases and crevices |
| Gradient | Bottom-to-top fade in the mesh's height |

Generators are 3D, so they have no seams. Each has a seed; the *New* button
rolls a fresh one. To see a selected layer's mask, use the viewport's **Mask** view.

Mesh maps (position, normal, tangent, curvature) are baked automatically when a
mesh loads. *Bake Mesh Maps* rebakes them.

### Painting

Select a layer, press **B** (paint) or **E** (erase), and drag on the mesh.
Strokes go into the layer's Paint mask component, which is added on the first
stroke if there isn't one. Erasing always hides the layer, even where a
generator shows it. The brush is a sphere in 3D space, so strokes continue
across UV seams and don't bleed onto back faces.

- `[` / `]`: brush size. Size, hardness and strength are also in the toolbar.
- **Ctrl+Z**: undo paint stroke (last 16).
- **Alt+drag**: orbit while a brush tool is active.

Painting needs a mesh with UVs.

## Lighting (HDRI)

The **Lighting** menu (top right of the viewport) switches between the built-in
studio lights and HDR environments. Any `.hdr` file in a library folder shows
up there, and so does an `.exr` in a folder or file named "hdri". **Open HDRI…**
loads a file from anywhere. Poly Haven HDRIs work as downloaded.

- **Rotation** turns the environment (also **Shift + right-drag** in the viewport).
- **Exposure** brightens or darkens it in stops.
- **Background** shows it behind the mesh, with adjustable **Blur**.

The environment lights the mesh with image-based lighting:

- Reflections come from a GGX-prefiltered map, with one blur level per roughness.
- Diffuse light comes from spherical harmonics.
- AO dims both.

The chosen environment and its settings are remembered between runs. They
belong to the app, not the project.

## Exporting textures

**Export → Export Textures…** (Ctrl+E, or the *Export Textures* button in the
toolbar) writes the composited texture set as PNG files. Pick a target, a size
(the texture-set size, half or quarter), a name prefix (default: the project
name) and a folder. The window lists the files before writing them, and asks
before replacing existing ones.

| Target | Files | Normal |
|---|---|---|
| Unreal Engine | `T_<name>_BC`, `_N`, `_ORM` (R = AO, G = roughness, B = metallic), `_H` | DirectX |
| Unity (URP / Built-in) | `<name>_Albedo`, `_Normal`, `_MetallicSmoothness` (smoothness in alpha), `_Occlusion`, `_Height` | OpenGL |
| glTF / Blender / Godot | `<name>_baseColor`, `_normal`, `_occlusionRoughnessMetallic` | OpenGL |
| Separate maps | `<name>_BaseColor`, `_Normal`, `_Roughness`, `_Metallic`, `_AO`, `_Height` | OpenGL |

Base colour is sRGB; every other map is linear data, so turn sRGB off for
those when importing into an engine. Height is a 16-bit greyscale PNG with
mid grey as flat (black −1, white +1). UV islands are padded outwards, so
mipmaps don't bleed at seams.

```bash
cargo run -p umber --release -- --project "my.umber" --export "out/folder" --export-preset unreal
```

## Projects

**File → Save Project** (Ctrl+S), **Save Project As…** (Ctrl+Shift+S),
**Open Project…** (Ctrl+O) and **New Project** (Ctrl+N). You can also drop a
`.umber` file on the window. A `*` after the project name means unsaved
changes. New, Open and closing the window ask before discarding them.

A `.umber` file is a zip holding:

- `project.json`: the layer stack, masks and settings, as readable JSON.
- `paint/layer_<id>.png`: the paint of each painted layer (red = painted,
  green = erased).

Meshes and materials are **referenced, not copied**. The mesh is stored by path,
both absolute and relative to the project file, so a folder holding the
project and its mesh can be moved as a whole. Texture layers store their
library id, and the project lists the library folders they came from, which
are added to the library when the project opens. If a mesh or material has
moved, the status bar says which.

## Building

Requires a recent stable Rust toolchain (Rust 2024 edition).

```bash
cargo run -p umber --release
```

Viewport controls: left-drag to orbit, right/middle-drag to pan, scroll to
zoom, double-click to reset.

Command-line flags for testing: `--library <folder>`, `--apply <material>`,
`--mesh <file>`, `--select <layer name>`, `--view <lit|albedo|normal|roughness|metallic|height|ao|mask>`,
`--tool <key>` (for example `B` for the brush), `--env <name|file.hdr>`
(lighting: a library HDRI whose name contains `name`, or a file), `--project <file.umber>` (opens
it, or if it doesn't exist yet, starts the demo project with that file as the
Ctrl+S target), `--export <folder>` (export textures once everything has
loaded) with `--export-preset <unreal|unity|gltf|separate>`. A plain file
path opens a `.umber` project or a mesh.

## Windows installer

```bash
powershell -ExecutionPolicy Bypass -File installer/build.ps1
```

This builds Umber in release mode and writes `dist/Umber-Setup-<version>.exe`
(about 8.5 MB). It needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`); `-SkipBuild` reuses an existing
`target/release/umber.exe`.

The installer:

- Installs for the current user, with no admin rights needed. It can install
  for all users instead.
- Adds a Start menu shortcut, and optionally a desktop shortcut.
- Opens `.umber` files with Umber, and lists Umber under *Open with* for meshes.
- Adds an uninstaller in *Settings → Apps*.

Settings and the library list live in `%APPDATA%\Umber` and are kept on
uninstall, so upgrades keep them. Running a newer installer over an older
one upgrades it in place.

`umber.exe` links the C runtime statically (`.cargo/config.toml`), so it needs
no Visual C++ Redistributable. Release builds have no console window. The
icon is embedded from `apps/umber/assets/icon.ico` by `apps/umber/build.rs`.

## Layout

| Path | Purpose |
|---|---|
| `apps/umber` | Desktop app (eframe window, viewport panel, wiring) |
| `apps/umber/src/project_file.rs` | The `.umber` project format; `document.rs` has New/Open/Save |
| `apps/umber/src/start.rs` | Start screen and the recent-projects list |
| `apps/umber/src/export.rs` | Texture export: engine presets, channel packing, PNG writing, Export window |
| `installer/` | Windows installer: Inno Setup script (`umber.iss`) and `build.ps1` |
| `crates/umber-core` | Document model: project, layers, blend modes, masks, material params |
| `crates/umber-render` | wgpu renderer: viewport, PBR shader, camera, meshes, picking |
| `crates/umber-render/src/environment.rs` | HDRI lighting: mip chain + SH irradiance (CPU), GGX prefilter (`env.wgsl`) |
| `crates/umber-render/src/compositor.rs` | GPU layer compositor: mesh-map bake, layer/mask shader (`layer.wgsl`), brush dabs (`dab.wgsl`) |
| `crates/umber-ui` | egui theme and panels (toolbar, library, layers, properties) |
| `crates/umber-assets` | Material library sources (starter set; Poly Haven / ambientCG next) |
| `crates/umber-mesh` | Mesh import: glTF/GLB, FBX and OBJ (via ufbx), zip, normals, MikkTSpace tangents |
| `design/` | Brand assets (logo, icon, splash image) and the FigCraft UI mockup generator (`generate-ui.js`) |

The theme colours in `crates/umber-ui/src/theme.rs` mirror the *Design Tokens*
frame of the UI mockup (`design/generate-ui.js`).

## Tech

Rust · [wgpu](https://wgpu.rs) (Vulkan / DX12 / Metal) · [egui](https://github.com/emilk/egui) / eframe.

## License

Licensed under the GNU General Public License v3.0 or later; see [LICENSE](LICENSE).
Bundled material assets will be CC0 only.

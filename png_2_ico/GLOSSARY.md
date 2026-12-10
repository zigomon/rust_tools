# png_2_ico

A command-line tool that converts raster image files into Windows `.ico` icon files with ergonomic defaults.

## Language

**Source Image**:
A raster image file (PNG, JPEG, WebP, BMP, GIF, or TIFF) provided as input for icon conversion.
_Avoid_: Input PNG, target file

**Single Layout**:
An output mode where all generated icon sizes are bundled into a single `.ico` file alongside the source image.
_Avoid_: Combined mode, bundle mode

**Per-Size Layout**:
An output mode where each generated icon size is written to its own separate `<stem>_<size>.ico` file.
_Avoid_: Split mode, multi-file mode

**Size Preset**:
A named collection of standard icon pixel dimensions (`windows`, `all`, or `favicon`).
_Avoid_: Size profile, template

**Fit Mode**:
The geometric strategy (`contain`, `cover`, or `stretch`) used to place a non-square Source Image into a square icon canvas.
_Avoid_: Resize mode, scaling mode

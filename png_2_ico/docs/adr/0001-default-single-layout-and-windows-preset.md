# Default to Single Layout and Windows Size Preset

The `png2ico` crate defaults to `Layout::PerSize` (`<stem>_<size>.ico`) and `SIZES_ALL` (11 sizes). For `png_2_ico`, we intentionally override both defaults to `Layout::Single` (`<stem>.ico` alongside the input image) and `SIZES_WINDOWS` (`16, 24, 32, 48, 64, 128, 256`), because the primary use case is producing a single drop-in `.ico` file with standard Windows dimensions rather than 11 separate files. Users who need per-size files or all 11 sizes can opt in via `--per-size` or `--preset all`.

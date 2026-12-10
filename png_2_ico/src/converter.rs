use crate::cli::Cli;
use std::io::Write;
use std::process::ExitCode;

/// Build [`png2ico::Options`] from parsed CLI arguments.
pub fn build_options(cli: &Cli) -> png2ico::Options {
    let sizes = if cli.sizes.is_empty() {
        cli.preset.sizes().to_vec()
    } else {
        cli.sizes.clone()
    };

    png2ico::Options {
        sizes,
        fit: cli.fit.into(),
        padding: cli.padding,
        background: cli.background,
        encoding: png2ico::Encoding::Auto,
        allow_upscale: true,
    }
}

/// Build [`png2ico::Plan`] from parsed CLI arguments.
pub fn build_plan(cli: &Cli) -> png2ico::Plan {
    let layout = if cli.per_size {
        png2ico::Layout::PerSize
    } else {
        png2ico::Layout::Single
    };

    png2ico::Plan {
        layout,
        out_dir: None,
        output: cli.output.clone(),
        force: cli.force,
        dry_run: false,
    }
}

/// Format a [`png2ico::Written`] summary line for stdout.
fn format_written(written: &png2ico::Written) -> String {
    let sizes_str = written
        .sizes
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "wrote {} ({sizes_str} px, {} bytes)",
        written.path.display(),
        written.bytes
    )
}

/// Validate CLI arguments and convert all input images to `.ico` files.
pub fn run(cli: Cli, stdout: &mut impl Write, stderr: &mut impl Write) -> ExitCode {
    if let Err(msg) = cli.validate() {
        let _ = writeln!(stderr, "error: {msg}");
        return ExitCode::from(2);
    }

    let options = build_options(&cli);
    let plan = build_plan(&cli);
    let mut has_failure = false;

    for input in &cli.inputs {
        match png2ico::convert_file(input, &options, &plan) {
            Ok(written_list) => {
                for written in &written_list {
                    let _ = writeln!(stdout, "{}", format_written(written));
                }
            }
            Err(err) => {
                has_failure = true;
                let _ = writeln!(stderr, "error: {}: {err}", input.display());
            }
        }
    }

    if has_failure {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{FitArg, PresetArg};
    use clap::Parser;
    use png2ico::{Color, Encoding, Layout, SIZES_WINDOWS};
    use std::path::Path;

    fn parse_cli(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("png_2_ico").chain(args.iter().copied()))
            .expect("CLI args should parse")
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn adler32(data: &[u8]) -> u32 {
        const MOD: u32 = 65521;
        let mut s1: u32 = 1;
        let mut s2: u32 = 0;
        for &b in data {
            s1 = (s1 + u32::from(b)) % MOD;
            s2 = (s2 + s1) % MOD;
        }
        (s2 << 16) | s1
    }

    fn push_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(chunk_type);
        out.extend_from_slice(payload);
        let mut crc_input = Vec::with_capacity(4 + payload.len());
        crc_input.extend_from_slice(chunk_type);
        crc_input.extend_from_slice(payload);
        out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    }

    /// Generate a valid uncompressed RGBA PNG of the given dimensions.
    fn write_test_png(path: &Path, width: u32, height: u32) {
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.push(8); // bit depth
        ihdr.push(6); // RGBA
        ihdr.push(0); // compression
        ihdr.push(0); // filter
        ihdr.push(0); // interlace
        push_chunk(&mut png, b"IHDR", &ihdr);

        let row_bytes = 1 + (width as usize) * 4;
        let mut raw = vec![0u8; row_bytes * (height as usize)];
        for y in 0..(height as usize) {
            let row_start = y * row_bytes;
            raw[row_start] = 0; // filter type 0
            for x in 0..(width as usize) {
                let px = row_start + 1 + x * 4;
                raw[px] = 0x20;
                raw[px + 1] = 0x80;
                raw[px + 2] = 0xE0;
                raw[px + 3] = 0xFF;
            }
        }

        // Zlib stream using uncompressed DEFLATE blocks (max 65535 bytes per block).
        let mut zlib = Vec::new();
        zlib.extend_from_slice(&[0x78, 0x01]);
        let chunks: Vec<&[u8]> = raw.chunks(65535).collect();
        for (idx, chunk) in chunks.iter().enumerate() {
            let is_final = if idx + 1 == chunks.len() { 1u8 } else { 0u8 };
            let len = chunk.len() as u16;
            let nlen = !len;
            zlib.push(is_final);
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&nlen.to_le_bytes());
            zlib.extend_from_slice(chunk);
        }
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        push_chunk(&mut png, b"IDAT", &zlib);

        push_chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png).expect("write test PNG");
    }

    #[test]
    fn build_options_uses_preset_when_sizes_empty() {
        let cli = parse_cli(&["logo.png", "-p", "favicon"]);
        let opts = build_options(&cli);
        assert_eq!(opts.sizes, PresetArg::Favicon.sizes());
        assert_eq!(opts.encoding, Encoding::Auto);
        assert!(opts.allow_upscale);
    }

    #[test]
    fn build_options_uses_explicit_sizes_and_flags() {
        let cli = parse_cli(&[
            "logo.png",
            "-s",
            "16,32,256",
            "--fit",
            "cover",
            "--background",
            "#ff0000",
            "--padding",
            "12.5",
        ]);
        let opts = build_options(&cli);
        assert_eq!(opts.sizes, vec![16, 32, 256]);
        assert_eq!(opts.fit, FitArg::Cover.into());
        assert_eq!(opts.padding, 12.5);
        assert_eq!(opts.background, Some("#ff0000".parse::<Color>().unwrap()));
        assert_eq!(opts.encoding, Encoding::Auto);
        assert!(opts.allow_upscale);
    }

    #[test]
    fn build_plan_defaults_to_single_and_switches_to_per_size() {
        let single_cli = parse_cli(&["logo.png"]);
        let single_plan = build_plan(&single_cli);
        assert_eq!(single_plan.layout, Layout::Single);
        assert!(single_plan.out_dir.is_none());
        assert!(single_plan.output.is_none());
        assert!(!single_plan.force);
        assert!(!single_plan.dry_run);

        let per_size_cli = parse_cli(&["logo.png", "--per-size", "-f"]);
        let per_size_plan = build_plan(&per_size_cli);
        assert_eq!(per_size_plan.layout, Layout::PerSize);
        assert!(per_size_plan.force);
    }

    #[test]
    fn run_creates_windows_preset_ico_in_same_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("logo.png");
        write_test_png(&input, 32, 32);

        let cli = parse_cli(&[input.to_str().unwrap()]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(cli, &mut stdout, &mut stderr);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty(), "unexpected stderr: {}", String::from_utf8_lossy(&stderr));

        let out_path = dir.path().join("logo.ico");
        assert!(out_path.exists());
        let ico_bytes = std::fs::read(&out_path).expect("read ico");
        let entries = png2ico::read_directory(&ico_bytes).expect("read_directory");
        let mut actual_sizes: Vec<u32> = entries.iter().map(|e| e.width).collect();
        actual_sizes.sort_unstable();
        assert_eq!(actual_sizes, SIZES_WINDOWS);
    }

    #[test]
    fn run_per_size_creates_one_ico_per_size() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("icon.png");
        write_test_png(&input, 32, 32);

        let cli = parse_cli(&[input.to_str().unwrap(), "-s", "16,32,48", "--per-size"]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(cli, &mut stdout, &mut stderr);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());

        for size in [16u32, 32, 48] {
            let out_path = dir.path().join(format!("icon_{size}.ico"));
            assert!(out_path.exists(), "missing {}", out_path.display());
            let ico_bytes = std::fs::read(&out_path).expect("read ico");
            let entries = png2ico::read_directory(&ico_bytes).expect("read_directory");
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].width, size);
        }
    }

    #[test]
    fn run_non_square_with_cover_background_and_padding() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("wide.png");
        write_test_png(&input, 100, 50);
        let out_path = dir.path().join("nested").join("app.ico");

        let cli = parse_cli(&[
            input.to_str().unwrap(),
            "-o",
            out_path.to_str().unwrap(),
            "-s",
            "32,64",
            "--fit",
            "cover",
            "--background",
            "white",
            "--padding",
            "10",
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(cli, &mut stdout, &mut stderr);

        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());
        assert!(out_path.exists());

        let ico_bytes = std::fs::read(&out_path).expect("read ico");
        let entries = png2ico::read_directory(&ico_bytes).expect("read_directory");
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn run_respects_force_flag_on_existing_output() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("logo.png");
        write_test_png(&input, 16, 16);
        let out_path = dir.path().join("logo.ico");
        std::fs::write(&out_path, b"existing").expect("seed existing output");

        // Without --force: fails and preserves existing file.
        let cli_no_force = parse_cli(&[input.to_str().unwrap()]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(cli_no_force, &mut stdout, &mut stderr);
        assert_eq!(code, ExitCode::FAILURE);
        assert!(String::from_utf8_lossy(&stderr).contains("already exists"));
        assert_eq!(std::fs::read(&out_path).unwrap(), b"existing");

        // With --force: succeeds and overwrites.
        let cli_force = parse_cli(&[input.to_str().unwrap(), "-f"]);
        stdout.clear();
        stderr.clear();
        let code = run(cli_force, &mut stdout, &mut stderr);
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(stderr.is_empty());
        let ico_bytes = std::fs::read(&out_path).expect("read ico");
        let entries = png2ico::read_directory(&ico_bytes).expect("read_directory");
        assert_eq!(entries.len(), SIZES_WINDOWS.len());
    }

    #[test]
    fn run_batch_continues_on_error_and_returns_failure() {
        let dir = tempfile::tempdir().expect("tempdir");
        let valid1 = dir.path().join("valid1.png");
        let missing = dir.path().join("missing.png");
        let valid2 = dir.path().join("valid2.png");
        write_test_png(&valid1, 16, 16);
        write_test_png(&valid2, 16, 16);

        let cli = parse_cli(&[
            valid1.to_str().unwrap(),
            missing.to_str().unwrap(),
            valid2.to_str().unwrap(),
        ]);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(cli, &mut stdout, &mut stderr);

        assert_eq!(code, ExitCode::FAILURE);
        assert!(dir.path().join("valid1.ico").exists());
        assert!(dir.path().join("valid2.ico").exists());
        let err_out = String::from_utf8_lossy(&stderr);
        assert!(err_out.contains("missing.png"), "stderr was: {err_out}");
    }
}

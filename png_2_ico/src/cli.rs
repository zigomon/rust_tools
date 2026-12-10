use clap::{Parser, ValueEnum};
use png2ico::{Color, Fit, SIZES_ALL, SIZES_FAVICON, SIZES_WINDOWS};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "png_2_ico",
    version,
    about = "Convert image files (PNG, JPEG, WebP, BMP, GIF, TIFF) into .ico files.",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Input image file path(s)
    #[arg(required = true, value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,

    /// Output file path (only valid with a single input and without --per-size)
    #[arg(short = 'o', long = "output", value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Icon sizes in pixels, comma-separated or repeated (1..=256)
    #[arg(
        short = 's',
        long = "sizes",
        value_delimiter = ',',
        num_args = 1..,
        value_parser = parse_size,
        conflicts_with = "preset"
    )]
    pub sizes: Vec<u32>,

    /// Size preset (conflicts with --sizes)
    #[arg(short = 'p', long = "preset", value_enum, default_value_t = PresetArg::Windows)]
    pub preset: PresetArg,

    /// How to fit non-square images into a square canvas
    #[arg(long = "fit", value_enum, default_value_t = FitArg::Contain)]
    pub fit: FitArg,

    /// Background color (#RGB, #RGBA, #RRGGBB, #RRGGBBAA, transparent, white, black)
    #[arg(long = "background", value_name = "COLOR")]
    pub background: Option<Color>,

    /// Margin per side in percent of icon size (0..=45)
    #[arg(long = "padding", default_value_t = 0.0, value_parser = parse_padding)]
    pub padding: f32,

    /// Overwrite existing output files
    #[arg(short = 'f', long = "force")]
    pub force: bool,

    /// Write one <stem>_<size>.ico file per size instead of a single .ico
    #[arg(long = "per-size")]
    pub per_size: bool,
}

impl Cli {
    /// Validates cross-field CLI constraints that cannot be expressed in clap attributes alone.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.output.is_some() && self.inputs.len() > 1 {
            return Err("--output cannot be used with multiple input files");
        }
        if self.output.is_some() && self.per_size {
            return Err("--output cannot be used with --per-size");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresetArg {
    /// 16, 24, 32, 48, 64, 128, 256
    Windows,
    /// 16, 20, 24, 32, 40, 48, 64, 72, 96, 128, 256
    All,
    /// 16, 32, 48
    Favicon,
}

impl PresetArg {
    /// Returns the list of icon sizes corresponding to this preset.
    pub fn sizes(self) -> &'static [u32] {
        match self {
            Self::Windows => SIZES_WINDOWS,
            Self::All => SIZES_ALL,
            Self::Favicon => SIZES_FAVICON,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FitArg {
    Contain,
    Cover,
    Stretch,
}

impl From<FitArg> for Fit {
    fn from(arg: FitArg) -> Self {
        match arg {
            FitArg::Contain => Fit::Contain,
            FitArg::Cover => Fit::Cover,
            FitArg::Stretch => Fit::Stretch,
        }
    }
}

/// Parses a single icon size in pixels (`1..=256`).
pub fn parse_size(s: &str) -> Result<u32, String> {
    let v = s
        .trim()
        .parse::<u32>()
        .map_err(|_| "invalid size: must be an integer between 1 and 256".to_string())?;
    if !(1..=256).contains(&v) {
        return Err(format!("invalid size {v}: must be between 1 and 256"));
    }
    Ok(v)
}

/// Parses padding percentage (`0.0..=45.0`).
pub fn parse_padding(s: &str) -> Result<f32, String> {
    let v = s
        .trim()
        .parse::<f32>()
        .map_err(|_| "invalid padding: must be a number between 0 and 45".to_string())?;
    if !v.is_finite() || !(0.0..=45.0).contains(&v) {
        return Err(format!("invalid padding {v}: must be between 0 and 45"));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn parse_minimal_args() {
        let cli = Cli::try_parse_from(["png_2_ico", "logo.png"]).expect("should parse");
        assert_eq!(cli.inputs, vec![PathBuf::from("logo.png")]);
        assert!(cli.output.is_none());
        assert!(cli.sizes.is_empty());
        assert_eq!(cli.preset, PresetArg::Windows);
        assert_eq!(cli.fit, FitArg::Contain);
        assert!(cli.background.is_none());
        assert_eq!(cli.padding, 0.0);
        assert!(!cli.force);
        assert!(!cli.per_size);
        assert!(cli.validate().is_ok());
    }

    #[test]
    fn parse_full_options() {
        let cli = Cli::try_parse_from([
            "png_2_ico",
            "logo.png",
            "-s",
            "16,32,256",
            "--fit",
            "cover",
            "--background",
            "#ff0000",
            "--padding",
            "12.5",
            "-f",
            "--per-size",
        ])
        .expect("should parse");
        assert_eq!(cli.sizes, vec![16, 32, 256]);
        assert_eq!(cli.fit, FitArg::Cover);
        assert_eq!(cli.background, Some(Color::from_str("#ff0000").unwrap()));
        assert_eq!(cli.padding, 12.5);
        assert!(cli.force);
        assert!(cli.per_size);
        assert!(cli.validate().is_ok());
    }

    #[test]
    fn parse_preset_all() {
        let cli = Cli::try_parse_from(["png_2_ico", "logo.png", "-p", "all"])
            .expect("should parse");
        assert_eq!(cli.preset, PresetArg::All);
        assert_eq!(cli.preset.sizes(), SIZES_ALL);
    }

    #[test]
    fn parse_size_boundaries() {
        assert_eq!(parse_size("1"), Ok(1));
        assert_eq!(parse_size("256"), Ok(256));
        assert!(parse_size("0").is_err());
        assert!(parse_size("257").is_err());
        assert!(parse_size("abc").is_err());
    }

    #[test]
    fn parse_padding_boundaries() {
        assert_eq!(parse_padding("0"), Ok(0.0));
        assert_eq!(parse_padding("45"), Ok(45.0));
        assert!(parse_padding("-0.1").is_err());
        assert!(parse_padding("45.1").is_err());
        assert!(parse_padding("NaN").is_err());
        assert!(parse_padding("inf").is_err());
        assert!(parse_padding("abc").is_err());
    }

    #[test]
    fn sizes_conflicts_with_preset() {
        let res = Cli::try_parse_from(["png_2_ico", "logo.png", "-s", "16", "-p", "windows"]);
        assert!(res.is_err());
    }

    #[test]
    fn validate_rejects_output_with_multiple_inputs() {
        let cli = Cli::try_parse_from(["png_2_ico", "a.png", "b.png", "-o", "out.ico"])
            .expect("clap parse succeeds");
        assert!(cli.validate().is_err());
    }

    #[test]
    fn validate_rejects_output_with_per_size() {
        let cli = Cli::try_parse_from(["png_2_ico", "a.png", "--per-size", "-o", "out.ico"])
            .expect("clap parse succeeds");
        assert!(cli.validate().is_err());
    }
}

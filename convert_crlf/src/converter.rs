use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

/// Conversion statistics capturing the count of standalone LFs converted and change status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversionStats {
    /// Number of standalone LF characters converted to CRLF.
    pub lines_converted: usize,
    /// Whether any conversion occurred (i.e. lines_converted > 0).
    pub changed: bool,
}

/// Deep module responsible for line ending conversion.
pub struct LineConverter;

impl LineConverter {
    /// Reads from `reader`, converts all standalone LF (`\n`) to CRLF (`\r\n`),
    /// and writes the resulting bytes to `writer`.
    pub fn convert<R: Read, W: Write>(mut reader: R, mut writer: W) -> io::Result<ConversionStats> {
        let mut buffer = [0u8; 8192];
        let mut prev_byte: Option<u8> = None;
        let mut lines_converted = 0;

        loop {
            let bytes_read = reader.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }

            let chunk = &buffer[..bytes_read];
            let mut chunk_out = Vec::with_capacity(bytes_read + 128);

            for (idx, &b) in chunk.iter().enumerate() {
                if b == b'\n' {
                    let is_standalone = if idx == 0 {
                        prev_byte != Some(b'\r')
                    } else {
                        chunk[idx - 1] != b'\r'
                    };

                    if is_standalone {
                        chunk_out.push(b'\r');
                        lines_converted += 1;
                    }
                }
                chunk_out.push(b);
            }

            prev_byte = Some(chunk[bytes_read - 1]);
            writer.write_all(&chunk_out)?;
        }

        Ok(ConversionStats {
            lines_converted,
            changed: lines_converted > 0,
        })
    }

    /// Converts standalone LF in a byte slice to CRLF, returning converted bytes and statistics.
    pub fn convert_bytes(data: &[u8]) -> (Vec<u8>, ConversionStats) {
        let mut out = Vec::with_capacity(data.len() + 128);
        let mut lines_converted = 0;

        for i in 0..data.len() {
            if data[i] == b'\n' && (i == 0 || data[i - 1] != b'\r') {
                out.push(b'\r');
                lines_converted += 1;
            }
            out.push(data[i]);
        }

        let stats = ConversionStats {
            lines_converted,
            changed: lines_converted > 0,
        };

        (out, stats)
    }

    /// Converts standalone LF in a file in-place if modifications are needed.
    pub fn convert_file(path: &Path) -> io::Result<ConversionStats> {
        let content = fs::read(path)?;
        let (converted, stats) = Self::convert_bytes(&content);

        if stats.changed {
            fs::write(path, converted)?;
        }

        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_convert_empty() {
        let input: &[u8] = b"";
        let mut output = Vec::new();
        let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

        assert_eq!(output, b"");
        assert_eq!(stats.lines_converted, 0);
        assert!(!stats.changed);
    }

    #[test]
    fn test_convert_single_lf() {
        let input = b"hello\nworld\n";
        let mut output = Vec::new();
        let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

        assert_eq!(output, b"hello\r\nworld\r\n");
        assert_eq!(stats.lines_converted, 2);
        assert!(stats.changed);
    }

    #[test]
    fn test_convert_mixed_crlf_and_lf() {
        let input = b"line1\r\nline2\nline3\r\n";
        let mut output = Vec::new();
        let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

        assert_eq!(output, b"line1\r\nline2\r\nline3\r\n");
        assert_eq!(stats.lines_converted, 1);
        assert!(stats.changed);
    }

    #[test]
    fn test_convert_already_crlf() {
        let input = b"line1\r\nline2\r\n";
        let mut output = Vec::new();
        let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

        assert_eq!(output, b"line1\r\nline2\r\n");
        assert_eq!(stats.lines_converted, 0);
        assert!(!stats.changed);
    }

    #[test]
    fn test_convert_consecutive_lfs() {
        let input = b"line1\n\nline2\n";
        let mut output = Vec::new();
        let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

        assert_eq!(output, b"line1\r\n\r\nline2\r\n");
        assert_eq!(stats.lines_converted, 3);
        assert!(stats.changed);
    }

    #[test]
    fn test_convert_bytes_method() {
        let input = b"a\nb\r\nc\n";
        let (output, stats) = LineConverter::convert_bytes(input);
        assert_eq!(output, b"a\r\nb\r\nc\r\n");
        assert_eq!(stats.lines_converted, 2);
        assert!(stats.changed);
    }
}

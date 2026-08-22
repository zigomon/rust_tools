# convert_crlf Domain Context

Tool for scanning files and directories to convert standalone LF line endings to CRLF deterministically.

## Language

**Standalone LF**:
A line feed byte (`0x0A` / `\n`) that is not preceded by a carriage return byte (`0x0D` / `\r`).
_Avoid_: Unix line ending, bare newline

**CRLF**:
A carriage return followed immediately by a line feed (`\r\n` / `0x0D 0x0A`).
_Avoid_: Windows line ending, DOS newline

**Line Converter**:
The core module that scans input byte streams or files, converts standalone LF to CRLF, and tracks conversion statistics.
_Avoid_: CRLF formatter, text converter

**Conversion Stats**:
The result metrics of a conversion operation, capturing the number of standalone LFs converted and whether content was modified.
_Avoid_: Result summary, conversion output

**File Scanner**:
The module responsible for discovering target files from path inputs, managing extension whitelists, and traversing directory trees in deterministic order.
_Avoid_: File collector, path walker, extension filter

**File Result**:
The structured outcome of converting an individual file, recording its path and whether it was converted, unchanged, or failed.
_Avoid_: Status string, log entry

**Reporter**:
The module responsible for formatting structured file results into human-readable messages and writing them to the console and optional log files.
_Avoid_: Logger, printer, output handler

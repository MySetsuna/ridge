//! Small pure helpers shared by the integration tests (CHG-171): the
//! ANSI-stripped whole-line marker probe used across the PTY stories.

/// ANSI/OSC-stripped bytes with bare `\n` line ends and BEL dropped.
fn strip_ansi(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            0x1b => {
                i += 1;
                if i < input.len() && input[i] == b'[' {
                    i += 1;
                    while i < input.len() && !matches!(input[i], 0x40..=0x7e) {
                        i += 1;
                    }
                    i += 1;
                } else if i < input.len() && input[i] == b']' {
                    while i < input.len() && input[i] != 0x07 {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'\r' | 0x07 => i += 1,
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}

/// True when `digits` appears as a whole result line in the cleaned
/// stream (the echoed arithmetic input never contains its own result).
pub fn has_marker(output: &[u8], digits: &str) -> bool {
    let clean = strip_ansi(output);
    let mut needle = vec![b'\n'];
    needle.extend_from_slice(digits.as_bytes());
    needle.push(b'\n');
    clean.windows(needle.len()).any(|window| window == needle)
}

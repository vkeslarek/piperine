//! `TableText` and `HexText`: the text `parse_table` and `parse_hex` read at elaboration (§22.6.4).
//! A text that fits the format and not the type it is read at is `E0614` (§22.6.4 rule 5), naming the source and the
//! row; a text that is not in the format at all is `E0706` naming the source, the row and the token.

use piperine_numbers::decimal::DecimalText;
use piperine_numbers::format::{BinaryFormat, FloatClass};

/// Why a text is not the array its `const` asks for: the code and the message that names the source, the
/// row and, for `E0706`, the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableFault {
    /// `E0614` (the text does not fit the type) or `E0706` (the text is not in the format).
    pub code: &'static str,
    /// What the diagnostic says.
    pub message: String,
}

impl TableFault {
    /// `E0614`: the text does not fit the type it is read at (§22.6.4 rule 5).
    pub(super) fn misfit(source: &str, row: usize, why: String) -> TableFault {
        TableFault { code: "E0614", message: format!("the text of {source} does not fit the type it is read at, row {row}: {why}") }
    }

    /// `E0706`: a token that is not in the format of §22.6.4 (rule 6).
    pub(super) fn format(source: &str, row: usize, token: &str, why: &str) -> TableFault {
        TableFault { code: "E0706", message: format!("the text of {source} is not in the format of §22.6.4 at row {row}: `{token}` {why}") }
    }
}

/// The text of a `parse_table`: one row per line, columns separated by whitespace, blank lines skipped, `#`
/// starting a comment that runs to the end of the line, each column a real literal with its SI suffix.
pub struct TableText<'a> {
    /// How the diagnostics name the text: a resolved path, or the text itself.
    source: &'a str,
    /// The text.
    text: &'a str,
}

impl<'a> TableText<'a> {
    /// The table `text`, known in diagnostics as `source`.
    pub fn new(source: &'a str, text: &'a str) -> TableText<'a> {
        TableText { source, text }
    }

    /// The rows of the table, each of `columns` numbers: `count` rows are wanted, no more and no fewer
    /// (`E0614`); a token that is no real literal, or one whose nearest `f64` is infinite, is `E0706`.
    pub fn rows(&self, columns: usize, count: usize) -> Result<Vec<Vec<f64>>, TableFault> {
        let mut rows = Vec::new();
        for (number, tokens) in self.cells(columns)? {
            let mut row = Vec::with_capacity(tokens.len());
            for token in &tokens {
                row.push(TableTokenCell::new(self.source, number, token).real()?);
            }
            rows.push(row);
        }
        self.ensure_count(rows.len(), count)?;
        Ok(rows)
    }

    /// The rows of the table as the tokens of their cells, each with its line number: every row has `columns` tokens
    /// (`E0614` otherwise). What a token means is the type of its cell ([`TableTokenCell`]); the number of rows is
    /// [`TableText::ensure_count`], asked once the cells are read.
    pub fn cells(&self, columns: usize) -> Result<Vec<(usize, Vec<&'a str>)>, TableFault> {
        let mut rows = Vec::new();
        for (index, line) in self.text.lines().enumerate() {
            let number = index + 1;
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() != columns {
                return Err(TableFault::misfit(self.source, number, format!("it has {} columns, the type wants {columns}", tokens.len())));
            }
            rows.push((number, tokens));
        }
        Ok(rows)
    }

    /// The text has `count` rows, no more and no fewer (`E0614`).
    pub fn ensure_count(&self, found: usize, count: usize) -> Result<(), TableFault> {
        if found == count {
            return Ok(());
        }
        Err(TableFault::misfit(self.source, self.text.lines().count().max(1), format!("the text has {found} rows, the type wants {count}")))
    }
}

/// One cell of a table row: its token, read at the type of the cell (§22.6.4 rule 3).
pub struct TableTokenCell<'a> {
    /// How the diagnostics name the text.
    source: &'a str,
    /// The line of the cell.
    row: usize,
    /// The token.
    token: &'a str,
}

impl<'a> TableTokenCell<'a> {
    /// The tokens of a `bool` cell that is true.
    const HIGH: [&'static str; 2] = ["true", "1"];

    /// The tokens of a `bool` cell that is false.
    const LOW: [&'static str; 2] = ["false", "0"];

    /// The token of an `Option` cell that is absent.
    const ABSENT: [&'static str; 1] = ["none"];

    /// The cell `token` of line `row` of the text known as `source`.
    pub fn new(source: &'a str, row: usize, token: &'a str) -> TableTokenCell<'a> {
        TableTokenCell { source, row, token }
    }

    /// Whether the cell is the token `none`: an absent `Option` cell.
    pub fn is_absent(&self) -> bool {
        Self::ABSENT.contains(&self.token)
    }

    /// A `bool` cell: `true`, `false`, `1` or `0`.
    pub fn boolean(&self) -> Result<bool, TableFault> {
        if Self::HIGH.contains(&self.token) {
            Ok(true)
        } else if Self::LOW.contains(&self.token) {
            Ok(false)
        } else {
            Err(TableFault::format(self.source, self.row, self.token, "is not a `bool` (`true`, `false`, `1` or `0`)"))
        }
    }

    /// An integer cell of `bits` bits (`signed` or not): a number whose exact decimal value is an integer, read from its
    /// digits at any width, as the two's complement limbs of the type; one with a fraction is `E0706`, as is one outside the type.
    pub fn integer(&self, bits: u32, signed: bool) -> Result<Vec<u64>, TableFault> {
        let (digits, exponent) = self.shaped()?;
        let text = self.integral_text(&digits, exponent)?;
        DecimalText::integer(&text, bits, signed).ok_or_else(|| TableFault::format(self.source, self.row, self.token, &format!("does not fit {}{bits}", if signed { "i" } else { "u" })))
    }

    /// The decimal integer a token stands for, `digits` (sign, mantissa, optional exponent) shifted by `suffix` powers of ten:
    /// `E0706` when a nonzero digit is left after the point.
    fn integral_text(&self, digits: &str, suffix: i32) -> Result<String, TableFault> {
        let refuse = |why: &str| TableFault::format(self.source, self.row, self.token, why);
        let negative = digits.starts_with('-');
        let unsigned = digits.strip_prefix(['+', '-']).unwrap_or(digits);
        let (mantissa, written) = match unsigned.split_once(['e', 'E']) {
            Some((mantissa, power)) => (mantissa, power.parse::<i64>().map_err(|_| refuse("has an exponent that is not an integer"))?),
            None => (unsigned, 0),
        };
        if !Self::holds_real_digits(mantissa) {
            return Err(refuse("is not a real literal"));
        }
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let point = whole.len() as i64 + written + i64::from(suffix);
        if point.abs() > 100_000 {
            return Err(refuse("has an exponent too large to read as an integer"));
        }
        let all = format!("{whole}{fraction}");
        let kept = usize::try_from(point.max(0)).unwrap_or(0);
        let integer = if kept >= all.len() { format!("{all}{}", "0".repeat(kept - all.len())) } else { all[..kept].to_string() };
        let left = if kept >= all.len() { "" } else { &all[kept..] };
        if left.chars().any(|c| c != '0') || (point < 0 && all.chars().any(|c| c != '0')) {
            return Err(refuse("is not an integer: its value has a fraction"));
        }
        let trimmed = integer.trim_start_matches('0');
        Ok(match (trimmed.is_empty(), negative) {
            (true, _) => "0".to_string(),
            (false, true) => format!("-{trimmed}"),
            (false, false) => trimmed.to_string(),
        })
    }

    /// A float cell of `format` (not `f64`), rounded once from its decimal text; one that overflows is `E0706`.
    pub fn float_pattern(&self, format: BinaryFormat) -> Result<u128, TableFault> {
        let (digits, exponent) = self.shaped()?;
        let digits = self.with_digit_beside_point(&digits)?;
        let text = if exponent == 0 { digits } else { format!("{digits}e{exponent}") };
        let pattern = DecimalText::nearest(&text, format).ok_or_else(|| TableFault::format(self.source, self.row, self.token, "is not a real literal"))?;
        match format.classify(pattern) {
            FloatClass::Infinite | FloatClass::NotANumber => Err(TableFault::format(self.source, self.row, self.token, "is infinite: its nearest value of the type is not a number")),
            _ => Ok(pattern),
        }
    }

    /// `digits` with a `0` before a leading point and after a trailing one (`.5` is `0.5`, `1.` is `1.0`), after any sign:
    /// the decimal reader of `piperine-numbers` wants a digit on each side. A mantissa with no digit (`.`, `-.`, `.e5`) is
    /// `E0706`: it is no real literal, and no digit is added to make it one.
    fn with_digit_beside_point(&self, digits: &str) -> Result<String, TableFault> {
        let (sign, unsigned) = digits.split_at(digits.len() - digits.strip_prefix(['+', '-']).unwrap_or(digits).len());
        let (mantissa, power) = unsigned.split_at(unsigned.find(['e', 'E']).unwrap_or(unsigned.len()));
        if !Self::holds_real_digits(mantissa) {
            return Err(TableFault::format(self.source, self.row, self.token, "is not a real literal"));
        }
        let leading = if mantissa.starts_with('.') { "0" } else { "" };
        let trailing = if mantissa.ends_with('.') { "0" } else { "" };
        Ok(format!("{sign}{leading}{mantissa}{trailing}{power}"))
    }

    /// Whether `mantissa` (no sign, no exponent) is the mantissa of a real literal: decimal digits with at most one point,
    /// and at least one digit.
    fn holds_real_digits(mantissa: &str) -> bool {
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let decimal = |part: &str| part.chars().all(|c| c.is_ascii_digit());
        decimal(whole) && decimal(fraction) && !(whole.is_empty() && fraction.is_empty())
    }

    /// An `f64` cell: the real literal with its SI suffix.
    pub fn real(&self) -> Result<f64, TableFault> {
        let (digits, exponent) = self.shaped()?;
        let text = if exponent == 0 { digits } else { format!("{digits}e{exponent}") };
        let scaled = text.parse::<f64>().map_err(|_| TableFault::format(self.source, self.row, self.token, "is not a real literal"))?;
        if scaled.is_finite() { Ok(scaled) } else { Err(TableFault::format(self.source, self.row, self.token, "is infinite: its nearest `f64` is not a number")) }
    }

    /// The digits of the token without `_` and without its SI suffix, and the power of ten the suffix stands for.
    fn shaped(&self) -> Result<(String, i32), TableFault> {
        let token = self.token;
        let (digits, exponent) = match token.chars().last() {
            Some(suffix) if Self::exponent(suffix).is_some() && token.len() > 1 => (&token[..token.len() - suffix.len_utf8()], Self::exponent(suffix).unwrap_or(0)),
            _ => (token, 0),
        };
        if exponent != 0 && digits.contains(['e', 'E']) {
            return Err(TableFault::format(self.source, self.row, token, "has an exponent and an SI suffix: Appendix A.2 rule 4 allows one or the other"));
        }
        let literal = digits.strip_prefix(['+', '-']).unwrap_or(digits);
        let shaped = literal.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '.') && literal.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-' | '_'));
        if !shaped {
            return Err(TableFault::format(self.source, self.row, token, "is not a real literal"));
        }
        Ok((digits.replace('_', ""), exponent))
    }

    /// The power of ten of an SI suffix.
    fn exponent(suffix: char) -> Option<i32> {
        Some(match suffix {
            'T' => 12,
            'G' => 9,
            'M' => 6,
            'k' => 3,
            'm' => -3,
            'u' => -6,
            'n' => -9,
            'p' => -12,
            'f' => -15,
            'a' => -18,
            _ => return None,
        })
    }
}

/// The text of a `parse_hex`: the `$readmemh` format, hexadecimal words separated by whitespace, `_` inside a
/// word, `//` and `/* */` comments and `@address` records that move where the next word goes.
pub struct HexText<'a> {
    /// How the diagnostics name the text.
    source: &'a str,
    /// The text.
    text: &'a str,
}

impl<'a> HexText<'a> {
    /// The hex image `text`, known in diagnostics as `source`.
    pub fn new(source: &'a str, text: &'a str) -> HexText<'a> {
        HexText { source, text }
    }

    /// The `count` words of the image as integers of `bits` bits (`signed` or not): a word that is not
    /// hexadecimal, holds an `x` or `z` digit (integers hold no unknown, §22.6.4) or does not fit is `E0706`;
    /// an address past the array, or an index the text never writes, is `E0614`.
    pub fn words(&self, count: usize, bits: u32, signed: bool) -> Result<Vec<i128>, TableFault> {
        let mut words: Vec<Option<i128>> = vec![None; count];
        let mut at = 0usize;
        let mut row = 1usize;
        for token in self.tokens(&mut row) {
            let (number, token) = token;
            if let Some(address) = token.strip_prefix('@') {
                at = usize::from_str_radix(&address.replace('_', ""), 16).map_err(|_| TableFault::format(self.source, number, &token, "is not a hexadecimal address"))?;
                continue;
            }
            let digits = token.replace('_', "");
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                let why = if digits.chars().any(|c| matches!(c, 'x' | 'X' | 'z' | 'Z')) { "holds an unknown digit, which an integer cannot hold" } else { "is not a hexadecimal word" };
                return Err(TableFault::format(self.source, number, &token, why));
            }
            let value = u128::from_str_radix(&digits, 16).ok().filter(|v| bits >= 128 || *v < (1u128 << bits)).ok_or_else(|| TableFault::format(self.source, number, &token, &format!("does not fit {bits} bits")))?;
            let value = if signed && bits < 128 && value >= (1u128 << (bits - 1)) { value as i128 - (1i128 << bits) } else { value as i128 };
            let Some(slot) = words.get_mut(at) else {
                return Err(TableFault::misfit(self.source, number, format!("the word is at address {at}, past the {count} elements of the type")));
            };
            *slot = Some(value);
            at += 1;
        }
        words.into_iter().enumerate().map(|(address, word)| word.ok_or_else(|| TableFault::misfit(self.source, row, format!("the text never writes address {address}")))).collect()
    }

    /// The `count` words of the image as bit patterns of `bits` bits, low limb first, for an integer type wider than 64 bits:
    /// the same errors as [`HexText::words`], a word of any length held as limbs.
    pub fn wide_words(&self, count: usize, bits: u32) -> Result<Vec<Vec<u64>>, TableFault> {
        let mut words: Vec<Option<Vec<u64>>> = vec![None; count];
        let mut at = 0usize;
        let mut row = 1usize;
        for (number, token) in self.tokens(&mut row) {
            if let Some(address) = token.strip_prefix('@') {
                at = usize::from_str_radix(&address.replace('_', ""), 16).map_err(|_| TableFault::format(self.source, number, &token, "is not a hexadecimal address"))?;
                continue;
            }
            let digits = token.replace('_', "");
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                let why = if digits.chars().any(|c| matches!(c, 'x' | 'X' | 'z' | 'Z')) { "holds an unknown digit, which an integer cannot hold" } else { "is not a hexadecimal word" };
                return Err(TableFault::format(self.source, number, &token, why));
            }
            let limbs = Self::limbs_of(&digits);
            if Self::bit_length(&limbs) > bits {
                return Err(TableFault::format(self.source, number, &token, &format!("does not fit {bits} bits")));
            }
            let Some(slot) = words.get_mut(at) else {
                return Err(TableFault::misfit(self.source, number, format!("the word is at address {at}, past the {count} elements of the type")));
            };
            *slot = Some(limbs);
            at += 1;
        }
        words.into_iter().enumerate().map(|(address, word)| word.ok_or_else(|| TableFault::misfit(self.source, row, format!("the text never writes address {address}")))).collect()
    }

    /// The limbs of the hexadecimal `digits`, low limb first.
    fn limbs_of(digits: &str) -> Vec<u64> {
        let bytes = digits.as_bytes();
        let mut limbs = Vec::new();
        let mut end = bytes.len();
        while end > 0 {
            let start = end.saturating_sub(16);
            limbs.push(u64::from_str_radix(&digits[start..end], 16).unwrap_or(0));
            end = start;
        }
        limbs
    }

    /// The number of bits `limbs` needs: the position of its highest set bit.
    fn bit_length(limbs: &[u64]) -> u32 {
        limbs.iter().enumerate().rev().find(|(_, limb)| **limb != 0).map_or(0, |(at, limb)| at as u32 * 64 + (64 - limb.leading_zeros()))
    }

    /// The tokens of the text, comments removed, each with its line; `last` ends as the last line.
    fn tokens(&self, last: &mut usize) -> Vec<(usize, String)> {
        let (mut tokens, mut line, mut current) = (Vec::new(), 1usize, String::new());
        let (mut in_block, mut chars) = (false, self.text.chars().peekable());
        let flush = |current: &mut String, line: usize, tokens: &mut Vec<(usize, String)>| {
            if !current.is_empty() {
                tokens.push((line, std::mem::take(current)));
            }
        };
        while let Some(c) = chars.next() {
            if c == '\n' {
                flush(&mut current, line, &mut tokens);
                line += 1;
            } else if in_block {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    in_block = false;
                }
            } else if c == '/' && chars.peek() == Some(&'/') {
                flush(&mut current, line, &mut tokens);
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                        break;
                    }
                }
            } else if c == '/' && chars.peek() == Some(&'*') {
                flush(&mut current, line, &mut tokens);
                chars.next();
                in_block = true;
            } else if c.is_whitespace() {
                flush(&mut current, line, &mut tokens);
            } else {
                current.push(c);
            }
        }
        flush(&mut current, line, &mut tokens);
        *last = line;
        tokens
    }
}

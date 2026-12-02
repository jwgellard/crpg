//! C6 author-unit decimals (B-U1): one hand-written decimal conversion that
//! never goes through a float, with the exact `bad_unit` neighbour hint.

use crpg_core::Fx16_16;
use std::fmt;

use crate::intent::{OpCode, OpError};
use crpg_data::JsonValue;

/// Why an author decimal was refused, in B-U1's order.
pub(crate) enum DecimalError {
    /// The value is not an author decimal (a boolean, null, list or map).
    NotANumber,
    /// The text is not a decimal, or has more than 30 fraction digits.
    NotDecimal,
    /// The decimal is within range but not exact in 16 fractional bits.
    Inexact {
        /// Floor of `value * 65536`, as a raw fixed-point integer.
        low: i64,
        /// `low + 1`.
        high: i64,
    },
    /// The decimal is outside `[-32768, 32767.9999847412109375]`.
    OutOfRange,
}

impl DecimalError {
    /// The lowercase `message` for this refusal, using `text` as written.
    pub(crate) fn message(&self, text: &str) -> String {
        match self {
            DecimalError::NotANumber => "expected a decimal number".to_owned(),
            DecimalError::NotDecimal => format!("{text} is not a decimal number"),
            DecimalError::Inexact { .. } => format!("{text} is not exact in 16 fractional bits"),
            DecimalError::OutOfRange => {
                format!("{text} is outside -32768 to 32767.9999847412109375")
            }
        }
    }

    /// The hint naming the two neighbours, for `bad_unit`; `None` otherwise.
    pub(crate) fn hint(&self) -> Option<String> {
        match self {
            DecimalError::Inexact { low, high } => {
                let low = Fx16_16::from_raw(*low as i32).to_string();
                let high = Fx16_16::from_raw(*high as i32).to_string();
                Some(format!("{low} or {high}"))
            }
            _ => None,
        }
    }
}

/// Whether `text` is a well-formed decimal with at most 30 fraction digits.
fn is_decimal(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (unsigned, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if !fraction.is_empty() && !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    fraction.len() <= 30
}

/// Whether `text` (a well-formed decimal with at most 30 fraction digits) lies
/// in `[-32768, 32767.9999847412109375]`, computed entirely in integers and
/// without parsing the whole part (so a 39+-digit whole part is out of range,
/// never an overflow).
fn in_range(text: &str) -> bool {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (unsigned, ""),
    };
    if negative {
        // value = -(whole + fraction/10^f) >= -32768  <=>  whole + fraction <= 32768
        match cmp_whole(whole, 32768) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => fraction.bytes().all(|b| b == b'0'),
        }
    } else {
        // value = whole + fraction/10^f <= 32767 + 65535/65536
        match cmp_whole(whole, 32767) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => {
                // fraction * 65536 <= 65535 * 10^f
                let f = fraction.len() as u32;
                let ten: i128 = 10_i128.pow(f);
                let frac: i128 = if fraction.is_empty() {
                    0
                } else {
                    fraction.parse().expect("checked digits")
                };
                frac * 65_536 <= 65_535 * ten
            }
        }
    }
}

/// Compares a non-empty digit string (which may carry leading zeros) against a
/// small bound, without parsing it into an integer.
fn cmp_whole(whole: &str, bound: u32) -> std::cmp::Ordering {
    let trimmed = whole.trim_start_matches('0');
    let trimmed = if trimmed.is_empty() { "0" } else { trimmed };
    let bound = bound.to_string();
    if trimmed.len() != bound.len() {
        return trimmed.len().cmp(&bound.len());
    }
    trimmed.cmp(&bound)
}

/// Floor of `value * 65536` and that plus one, for `text` in range but inexact.
fn neighbours(text: &str) -> (i64, i64) {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (unsigned, ""),
    };
    let whole: i128 = whole.parse().expect("checked digits");
    let f = fraction.len() as u32;
    let frac: i128 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().expect("checked digits")
    };
    let ten: i128 = 10_i128.pow(f);
    let scaled = frac * 65_536;
    let q = scaled / ten;
    let r = scaled % ten;
    let base = whole * 65_536 + q;
    let low = if negative && r > 0 {
        -base - 1
    } else if negative {
        -base
    } else {
        base
    };
    let low: i64 = low as i64;
    (low, low + 1)
}

/// Converts one author decimal (B-U1) to its raw fixed-point value, or the
/// exact refusal. The value may be an `Integer`, `Unsigned`, `Decimal` or
/// `Text`; anything else is `NotANumber`. Never converts through a float.
pub(crate) fn decimal_raw(value: &JsonValue) -> Result<Fx16_16, DecimalError> {
    let text = match value {
        JsonValue::Integer(v) => v.to_string(),
        JsonValue::Unsigned(v) => v.to_string(),
        JsonValue::Decimal(text) | JsonValue::Text(text) => text.clone(),
        _ => return Err(DecimalError::NotANumber),
    };
    let mut t = text;
    // B-U1: drop zeros past the 16th fraction digit, since `from_str` refuses a
    // 17th digit even when the value is exact.
    if let Some(dot) = t.find('.') {
        let frac = &t[dot + 1..];
        if (17..=30).contains(&frac.len()) && frac[16..].bytes().all(|b| b == b'0') {
            t.truncate(dot + 1 + 16);
        }
    }
    match t.parse::<Fx16_16>() {
        Ok(value) => Ok(value),
        Err(_) => {
            if !is_decimal(&t) {
                return Err(DecimalError::NotDecimal);
            }
            if !in_range(&t) {
                return Err(DecimalError::OutOfRange);
            }
            let (low, high) = neighbours(&t);
            Err(DecimalError::Inexact { low, high })
        }
    }
}

/// Builds the `OpError` for a refused author decimal at `pointer`.
pub(crate) fn decimal_error(op: usize, pointer: &str, value: &JsonValue, op_name: &str) -> OpError {
    let error = match decimal_raw(value) {
        Err(error) => error,
        Ok(_) => unreachable!("an accepted decimal is not a refusal"),
    };
    let text = match value {
        JsonValue::Integer(v) => v.to_string(),
        JsonValue::Unsigned(v) => v.to_string(),
        JsonValue::Decimal(t) | JsonValue::Text(t) => t.clone(),
        _ => String::new(),
    };
    let message = error.message(&text);
    match error {
        DecimalError::Inexact { .. } => {
            let hint = format!("{op_name} with {} instead", error.hint().expect("inexact"));
            OpError::new(op, OpCode::BadUnit, pointer, message, hint)
        }
        _ => {
            let expected = match &error {
                DecimalError::NotANumber => "a decimal number",
                DecimalError::NotDecimal => "a decimal number",
                DecimalError::OutOfRange => "a number inside -32768 to 32767.9999847412109375",
                DecimalError::Inexact { .. } => unreachable!(),
            };
            OpError::new(
                op,
                OpCode::BadValue,
                pointer,
                message,
                format!("{op_name} with {expected}"),
            )
        }
    }
}

impl fmt::Debug for DecimalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecimalError::NotANumber => f.write_str("NotANumber"),
            DecimalError::NotDecimal => f.write_str("NotDecimal"),
            DecimalError::Inexact { low, high } => write!(f, "Inexact({low}, {high})"),
            DecimalError::OutOfRange => f.write_str("OutOfRange"),
        }
    }
}

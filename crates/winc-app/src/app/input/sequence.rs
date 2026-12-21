//! 多光标插入序列：解析 InsertNums 风格的格式串，为每个选区取一个值。
//!
//! 格式为 `[start][:step][~format][!]`：`start` 与 `step` 省略时默认 `1`；`start` 是纯小写或纯
//! 大写字母串时进入字母模式，按 26 进制取值（`a` 为 1、`z` 为 26、`aa` 为 27）。`format` 支持
//! `#`（进制前缀）、`+`（显式正号）、`0`（前导零）、宽度（数字）和类型 `x`、`X`、`b`、`o`、
//! `d`（进制类型要求起点与步长都是整数），字母模式下只支持宽度与 `w`（到 `z` 后回绕）。尾缀
//! `!` 倒序填充。解析不了的输入返回 `None`，不执行。

/// 宽度上限，防止生成超长的填充。
const MAX_WIDTH: usize = 64;

/// 解析好的序列。
pub(in crate::app) struct Sequence {
    spec: Spec,
    /// 是否倒序填充选区（尾缀 `!`）。
    reverse: bool,
}

/// 序列的取值方式。
enum Spec {
    /// 整数：起点、步长与格式。
    Int {
        start: i64,
        step: i64,
        format: Format,
    },
    /// 小数：起点、步长与格式（宽度与正号；进制、前缀和前导零不适用）。
    Float {
        start: f64,
        step: f64,
        format: Format,
    },
    /// 字母：26 进制的起点、整数步长、是否回绕（`w`）、是否大写与宽度。
    Alpha {
        start: i64,
        step: i64,
        wrap: bool,
        upper: bool,
        width: usize,
    },
}

/// `~` 之后的格式说明。
struct Format {
    /// `#`：进制前缀（`0x` 等），仅配合进制类型使用。
    alternate: bool,
    /// `+`：非负数也带正号。
    plus: bool,
    /// `0`：前导零补齐到宽度，仅整数使用。
    zero: bool,
    /// 宽度：不足时补空格。
    width: usize,
    /// 进制类型。
    kind: Kind,
    /// `w`：字母模式到 `z` 后回绕。
    wrap: bool,
}

/// 进制类型。
enum Kind {
    Decimal,
    LowerHex,
    UpperHex,
    Binary,
    Octal,
}

impl Format {
    fn new() -> Self {
        Format {
            alternate: false,
            plus: false,
            zero: false,
            width: 0,
            kind: Kind::Decimal,
            wrap: false,
        }
    }
}

/// 解析格式串；解析不了时返回 `None`。
pub(in crate::app) fn parse(input: &str) -> Option<Sequence> {
    let input = input.trim();
    let reverse = input.ends_with('!');
    let input = input.strip_suffix('!').unwrap_or(input);

    let (main, format) = match input.split_once('~') {
        Some((main, format)) => (main, parse_format(format)?),
        None => (input, Format::new()),
    };
    let (start, step) = match main.split_once(':') {
        Some((start, step)) => (start, step),
        None => (main, ""),
    };

    // 字母模式：起点是纯小写或纯大写的字母串。
    let lower = !start.is_empty() && start.chars().all(|c| c.is_ascii_lowercase());
    let upper = !start.is_empty() && start.chars().all(|c| c.is_ascii_uppercase());
    if lower || upper {
        if format.alternate || format.plus || format.zero || !matches!(format.kind, Kind::Decimal) {
            // 字母模式的格式段只有宽度与 `w`。
            return None;
        }
        let start = start
            .bytes()
            .map(|b| i64::from(b.to_ascii_lowercase() - b'a' + 1))
            .try_fold(0i64, |v, d| v.checked_mul(26)?.checked_add(d))?;
        let step = if step.is_empty() { 1 } else { parse_int(step)? };
        return Some(Sequence {
            spec: Spec::Alpha {
                start,
                step,
                wrap: format.wrap,
                upper,
                width: format.width,
            },
            reverse,
        });
    }

    // 数字模式：起点与步长任一是小数时整个按小数取值。
    let start = if start.is_empty() {
        Number::Int(1)
    } else {
        parse_number(start)?
    };
    let step = if step.is_empty() {
        Number::Int(1)
    } else {
        parse_number(step)?
    };
    if format.wrap {
        // `w` 只对字母模式有意义。
        return None;
    }
    let spec = match (start, step) {
        (Number::Int(start), Number::Int(step)) => {
            if format.alternate && matches!(format.kind, Kind::Decimal) {
                // 十进制没有进制前缀。
                return None;
            }
            Spec::Int { start, step, format }
        }
        (start, step) => {
            if !matches!(format.kind, Kind::Decimal) || format.alternate || format.zero {
                // 进制、进制前缀和前导零只对整数有意义。
                return None;
            }
            Spec::Float {
                start: start.as_f64(),
                step: step.as_f64(),
                format,
            }
        }
    };
    Some(Sequence { spec, reverse })
}

/// 解析 `~` 之后的格式段。
fn parse_format(text: &str) -> Option<Format> {
    let mut format = Format::new();
    // `#` 与 `+` 各至多一次，先后不限；重复出现时落在后面的解析里失败。
    let mut rest = text;
    let mut symbols = String::new();
    for _ in 0..2 {
        match rest.chars().next() {
            Some(c @ ('#' | '+')) if !symbols.contains(c) => {
                symbols.push(c);
                rest = &rest[1..];
            }
            _ => break,
        }
    }
    format.alternate = symbols.contains('#');
    format.plus = symbols.contains('+');
    if let Some(tail) = rest.strip_prefix('0') {
        format.zero = true;
        rest = tail;
    }
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        if digits.len() > 2 {
            return None;
        }
        format.width = digits.parse().ok()?;
        if format.width > MAX_WIDTH {
            return None;
        }
    }
    rest = &rest[digits.len()..];
    match rest {
        "" => {}
        "x" => format.kind = Kind::LowerHex,
        "X" => format.kind = Kind::UpperHex,
        "b" => format.kind = Kind::Binary,
        "o" => format.kind = Kind::Octal,
        "d" => {}
        "w" => format.wrap = true,
        _ => return None,
    }
    Some(format)
}

/// 解析后的数字。
enum Number {
    Int(i64),
    Float(f64),
}

impl Number {
    fn as_f64(&self) -> f64 {
        match self {
            Number::Int(v) => *v as f64,
            Number::Float(v) => *v,
        }
    }
}

/// 解析整数或小数；纯整数形态超出的数不退化成小数，小数不允许无穷与 NaN。
fn parse_number(text: &str) -> Option<Number> {
    let integer = !text.is_empty()
        && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'-' | b'+'));
    if integer {
        return parse_int(text).map(Number::Int);
    }
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(Number::Float)
}

/// 解析整数。
fn parse_int(text: &str) -> Option<i64> {
    if text.is_empty() {
        return None;
    }
    text.parse().ok()
}

impl Sequence {
    /// 为 `count` 个选区取值；`reverse` 时倒序。
    pub(in crate::app) fn generate(&self, count: usize) -> Vec<String> {
        let mut values = (0..count).map(|i| self.value(i as i64)).collect::<Vec<_>>();
        if self.reverse {
            values.reverse();
        }
        values
    }

    fn value(&self, index: i64) -> String {
        match &self.spec {
            Spec::Int { start, step, format } => {
                let value = start.saturating_add(step.saturating_mul(index));
                format_int(value, format)
            }
            Spec::Float { start, step, format } => {
                format_float(start + index as f64 * step, format)
            }
            Spec::Alpha { start, step, wrap, upper, width } => {
                let value = start.saturating_add(step.saturating_mul(index));
                if *wrap {
                    // 回绕：只取 `a` 到 `z` 中的一个字符。
                    let digit = value.wrapping_sub(1).rem_euclid(26) as u8;
                    char_of(digit, *upper).to_string()
                } else {
                    format_alpha(value, *upper, *width)
                }
            }
        }
    }
}

/// 26 进制数字对应的字母。
fn char_of(digit: u8, upper: bool) -> char {
    let c = char::from(b'a' + digit);
    if upper {
        c.to_ascii_uppercase()
    } else {
        c
    }
}

/// 整数按格式取文本：符号、进制前缀、前导零与宽度。
fn format_int(value: i64, format: &Format) -> String {
    let body = match format.kind {
        Kind::Decimal => value.unsigned_abs().to_string(),
        Kind::LowerHex => format!("{:x}", value.unsigned_abs()),
        Kind::UpperHex => format!("{:X}", value.unsigned_abs()),
        Kind::Binary => format!("{:b}", value.unsigned_abs()),
        Kind::Octal => format!("{:o}", value.unsigned_abs()),
    };
    let sign = if value < 0 {
        "-"
    } else if format.plus {
        "+"
    } else {
        ""
    };
    let prefix = if format.alternate {
        match format.kind {
            Kind::Decimal => "",
            Kind::LowerHex => "0x",
            Kind::UpperHex => "0X",
            Kind::Binary => "0b",
            Kind::Octal => "0o",
        }
    } else {
        ""
    };
    let mut body = body;
    if format.zero {
        let target = format.width.saturating_sub(sign.len() + prefix.len());
        while body.len() < target {
            body.insert(0, '0');
        }
    }
    let mut out = format!("{sign}{prefix}{body}");
    if !format.zero {
        while out.chars().count() < format.width {
            out.insert(0, ' ');
        }
    }
    out
}

/// 小数按格式取文本：正号与宽度；整数结果不带尾随的 `.0`。
fn format_float(value: f64, format: &Format) -> String {
    let mut out = if format.plus && !value.is_sign_negative() {
        format!("+{value}")
    } else {
        format!("{value}")
    };
    while out.chars().count() < format.width {
        out.insert(0, ' ');
    }
    out
}

/// 26 进制取值按字母串表示（`1` 为 `a`、`27` 为 `aa`）；不足宽度时补空格。`value` 不大于 0
/// 时没有多位的表示，回绕成 `a` 到 `z` 中的一个字符。
fn format_alpha(value: i64, upper: bool, width: usize) -> String {
    let mut rest = value;
    if rest < 1 {
        rest = value.wrapping_sub(1).rem_euclid(26) + 1;
    }
    let mut chars = Vec::new();
    while rest > 0 {
        rest -= 1;
        chars.push(char_of((rest % 26) as u8, upper));
        rest /= 26;
    }
    chars.reverse();
    let mut out: String = chars.into_iter().collect();
    while out.chars().count() < width {
        out.insert(0, ' ');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 解析后取 `count` 个值。
    fn values(input: &str, count: usize) -> Vec<String> {
        parse(input)
            .unwrap_or_else(|| panic!("解析失败: {input}"))
            .generate(count)
    }

    #[test]
    fn parses_numbers_with_start_and_step() {
        assert_eq!(values("1", 4), ["1", "2", "3", "4"]);
        assert_eq!(values("0:2", 4), ["0", "2", "4", "6"]);
        assert_eq!(values("-10:2", 4), ["-10", "-8", "-6", "-4"]);
        assert_eq!(values("1.5:.5", 3), ["1.5", "2", "2.5"]);
        assert_eq!(values(".5:.5", 3), ["0.5", "1", "1.5"]);
        assert_eq!(values("1", 1), ["1"]);
        assert_eq!(values("1", 0), Vec::<String>::new());
        assert_eq!(values("", 2), ["1", "2"]);
        assert_eq!(values(":5", 2), ["1", "6"]);
    }

    #[test]
    fn parses_formats() {
        assert_eq!(values("8:8~#010x", 2), ["0x00000008", "0x00000010"]);
        assert_eq!(values("255~X", 1), ["FF"]);
        assert_eq!(values("1:1~03", 3), ["001", "002", "003"]);
        assert_eq!(values("11:11~+4", 2), [" +11", " +22"]);
        assert_eq!(values("-10:2~5", 2), ["  -10", "   -8"]);
        assert_eq!(values("5:5~b", 2), ["101", "1010"]);
        assert_eq!(values("9~o", 1), ["11"]);
        assert_eq!(values("8:8~#010X", 1), ["0X00000008"]);
    }

    #[test]
    fn parses_alphabets() {
        assert_eq!(values("a", 3), ["a", "b", "c"]);
        assert_eq!(values("z:-1", 3), ["z", "y", "x"]);
        assert_eq!(values("A", 2), ["A", "B"]);
        assert_eq!(values("aa:10000", 3), ["aa", "nuq", "acpg"]);
        assert_eq!(values("a:12345~w", 3), ["a", "v", "q"]);
        assert_eq!(values("z:25~w", 3), ["z", "y", "x"]);
        assert_eq!(values("a:1~5", 2), ["    a", "    b"]);
    }

    #[test]
    fn reverses_with_the_bang_suffix() {
        assert_eq!(values("1:1!", 3), ["3", "2", "1"]);
        assert_eq!(values("a:1!", 3), ["c", "b", "a"]);
        assert_eq!(values("8:8~#010x!", 2), ["0x00000010", "0x00000008"]);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("aA").is_none());
        assert!(parse("a:1.5").is_none());
        assert!(parse("1.5:x").is_none());
        assert!(parse("a:x").is_none());
        assert!(parse("1:1~w").is_none());
        assert!(parse("1.5~#03").is_none());
        assert!(parse("1:1~#03").is_none());
        assert!(parse("1:1~q").is_none());
        assert!(parse("99999999999999999999").is_none());
        assert!(parse("1:1~065").is_none());
        assert!(parse("1:1~-").is_none());
        assert!(parse("1:1~##3").is_none());
        assert!(parse("a~+2").is_none());
        assert!(parse("a~#2").is_none());
    }

    #[test]
    fn zero_pads_after_the_prefix() {
        assert_eq!(values("255~#06x", 1), ["0x00ff"]);
        assert_eq!(values("-8~03", 1), ["-08"]);
        assert_eq!(values("8~+04", 1), ["+008"]);
    }
}

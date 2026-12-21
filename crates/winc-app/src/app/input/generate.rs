//! 生成命令产生的文本：密码、十六进制串、Base64 串和用户名。
//!
//! 生成结果替换每个选区（没有选区时插入到光标处），多个选区使用同一份文本。

use rand::seq::SliceRandom;
use rand::{Rng, RngCore};

/// 密码的长度。
const PASSWORD_LENGTH: usize = 16;
/// 十六进制串的字符数，等于 `openssl rand -hex 16` 的输出长度。
const HEX_LENGTH: usize = 32;
/// Base64 串的随机字节数，等于 `openssl rand -base64 32` 的输入字节数。
const BASE64_BYTES: usize = 32;
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
/// 安全密码在字母和数字之外追加的符号。
const SYMBOLS: &str = "!@#$%^&*_-+=|/?:;<>~";
const HEX_DIGITS: &str = "0123456789abcdef";

/// 常见的英语名，用户名取其中的名和姓。
const FIRST_NAMES: &[&str] = &[
    "John", "Sarah", "Mark", "Mary", "Mike", "Jessica", "David", "Laura", "Robert", "Ashley",
    "James", "Michelle", "Michael", "Elizabeth", "William", "Jennifer", "Richard", "Rebecca",
    "Joseph", "Amanda", "Thomas", "Barbara", "Charles", "Melissa", "Christopher", "Deborah",
    "Daniel", "Stephanie", "Matthew", "Kimberly", "Anthony", "Amy", "Donald", "Sharon", "Steven",
    "Cynthia", "Paul", "Ruth", "Andrew", "Brenda", "Joshua", "Pamela", "Kenneth", "Nicole",
    "Kevin", "Helen", "Brian", "Sandra",
];

/// 常见的英语姓氏。
const LAST_NAMES: &[&str] = &[
    "Smith", "Johnson", "Williams", "Brown", "Jones", "Garcia", "Miller", "Davis", "Rodriguez",
    "Martinez", "Hernandez", "Lopez", "Gonzalez", "Wilson", "Anderson", "Thomas", "Taylor",
    "Moore", "Jackson", "Martin", "Lee", "Perez", "Thompson", "White", "Harris", "Sanchez",
    "Clark", "Ramirez", "Lewis", "Robinson", "Walker", "Young", "Allen", "King", "Wright",
    "Scott", "Torres", "Nguyen", "Hill", "Flores", "Green", "Adams", "Nelson", "Baker", "Hall",
    "Rivera", "Campbell", "Mitchell", "Carter", "Roberts",
];

/// 生成 16 位的密码，字符取自字母和数字。
pub(in crate::app) fn password() -> String {
    sample_chars(&format!("{LETTERS}{DIGITS}"), PASSWORD_LENGTH)
}

/// 生成 16 位的安全密码，在字母和数字之外再加符号。
pub(in crate::app) fn secure_password() -> String {
    sample_chars(&format!("{LETTERS}{DIGITS}{SYMBOLS}"), PASSWORD_LENGTH)
}

/// 生成 32 个十六进制字符。
pub(in crate::app) fn hex() -> String {
    let bytes = HEX_DIGITS.as_bytes();
    let mut rng = rand::thread_rng();
    (0..HEX_LENGTH)
        .map(|_| bytes[rng.gen_range(0..bytes.len())] as char)
        .collect()
}

/// 生成 32 个随机字节的标准 Base64 串，等价于 `openssl rand -base64 32`。
pub(in crate::app) fn base64() -> String {
    let mut bytes = [0u8; BASE64_BYTES];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64_encode(&bytes)
}

/// 返回 `bytes` 的标准 Base64 编码：字母表 `A-Z a-z 0-9 + /`，补齐 `=`。
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, &b)| acc | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                char::from(ALPHABET[(group >> (18 - 6 * i) & 0x3f) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// 生成用户名：名的首字母、姓，再加三位数字，如 `MJohnson327`。
pub(in crate::app) fn username() -> String {
    let mut rng = rand::thread_rng();
    let first = FIRST_NAMES[rng.gen_range(0..FIRST_NAMES.len())];
    let last = LAST_NAMES[rng.gen_range(0..LAST_NAMES.len())];
    format!("{}{}{}", &first[..1], last, rng.gen_range(100..1000))
}

/// 从 `population` 中无放回地抽出 `n` 个字符，同 Python 的 `random.sample`。
fn sample_chars(population: &str, n: usize) -> String {
    let chars: Vec<char> = population.chars().collect();
    let mut rng = rand::thread_rng();
    chars.choose_multiple(&mut rng, n).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encodes_standard_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0xfb, 0xff]), "+/8=");
        assert_eq!(base64_encode(&[0xff]), "/w==");
        assert_eq!(
            base64_encode(&[0; BASE64_BYTES]),
            format!("{}=", "A".repeat(43))
        );
    }

    #[test]
    fn base64_output_is_32_random_bytes() {
        let encoded = base64();
        assert_eq!(encoded.len(), 44);
        assert!(encoded.ends_with('='));
        assert_eq!(encoded.chars().filter(|&c| c == '=').count(), 1);
        let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        assert!(encoded[..43].chars().all(|c| alphabet.contains(c)));
        assert!(encoded.chars().all(|c| !c.is_whitespace()));
    }
}

//! 日期、时刻和日期时间共用的 ISO 8601 扩展格式实现。
//!
//! [`Date`](super::date::Date)、[`Time`](super::time::Time) 与
//! [`DateTime`](super::datetime::DateTime) 的 `parse_iso`、`format_iso` 都委托给
//! 本模块的字段解析与格式化函数，以保证三种类型的格式和错误语义一致：
//!
//! - 日期为 `YYYY-MM-DD`，年份 `0001`–`9999` 使用四位数字；其他合法年份使用
//!   带符号的 ISO 8601 扩展年份（`±` 后至少四位数字），例如 `-0001`、`+10000`；
//! - 时刻为 `HH:MM:SS` 或固定宽度的 `HH:MM:SS.mmm`（毫秒恒为三位，允许 `.000`），
//!   省略毫秒时按 0 处理；
//! - 日期时间为 `<日期>T<时刻>`，只接受大写 `T`，不包含时区偏移或 `Z`；
//!   [`DateTime`](super::datetime::DateTime) 另实现
//!   [`FromStr`](std::str::FromStr) 实用解析（`parse_iso` 的超集，额外接受单个
//!   半角空格分隔，不接受小写 `t`）；
//! - 格式化只接受合法值，非法值返回 [`CalendarError`](super::CalendarError)；
//!   解析成功时返回合法值。

use std::error::Error;
use std::fmt::{Display, Formatter};

/// 解析 ISO 8601 扩展格式时可能出现的错误。
///
/// 三种类型的 `parse_iso` 共用本错误类型，均实现了 `Display` 和
/// `std::error::Error`。语法正确但日期不合法的输入返回
/// [`IsoError::InvalidDate`]，时刻字段越界的输入返回 [`IsoError::InvalidTime`]；
/// 不满足对应方法要求的固定格式则返回 [`IsoError::InvalidFormat`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum IsoError {
    /// 输入的字符形状不符合该方法要求的 ISO 8601 扩展格式。
    InvalidFormat,
    /// 字符形状正确，但年月日不构成合法日期（年份 0、月日越界、不存在的闰日或
    /// 1582-10-05 至 1582-10-14 的改历空档）。
    InvalidDate,
    /// 字符形状正确，但时刻字段越界（含 `24:00:00.000` 和闰秒 `60`）。
    InvalidTime,
}

impl Display for IsoError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidFormat => formatter.write_str("invalid ISO 8601 format"),
            Self::InvalidDate => formatter.write_str("invalid date"),
            Self::InvalidTime => formatter.write_str("invalid time"),
        }
    }
}

impl Error for IsoError {}

/// 解析 ISO 8601 扩展格式的日期部分，返回 `(年, 月, 日)`，不校验日期语义。
pub(crate) fn parse_date(input: &str) -> Result<(i32, u8, u8), IsoError> {
    let bytes = input.as_bytes();
    // 最短的普通日期为 "YYYY-MM-DD"，共 10 字节；末尾 "-MM-DD" 固定为 6 字节。
    if bytes.len() < 10 {
        return Err(IsoError::InvalidFormat);
    }

    let separator = bytes.len() - 6;
    if bytes[separator] != b'-' || bytes[separator + 3] != b'-' {
        return Err(IsoError::InvalidFormat);
    }

    let year_part = &bytes[..separator];
    let signed = matches!(year_part[0], b'+' | b'-');
    let year_digits = if signed { &year_part[1..] } else { year_part };
    if year_digits.len() < 4
        || (!signed && year_digits.len() != 4)
        || !year_digits.iter().all(u8::is_ascii_digit)
    {
        return Err(IsoError::InvalidFormat);
    }

    let year = std::str::from_utf8(year_part)
        .ok()
        .and_then(|text| text.parse::<i32>().ok())
        .ok_or(IsoError::InvalidFormat)?;
    let month =
        parse_two_digits(&bytes[separator + 1..separator + 3]).ok_or(IsoError::InvalidFormat)?;
    let day =
        parse_two_digits(&bytes[separator + 4..separator + 6]).ok_or(IsoError::InvalidFormat)?;
    Ok((year, month, day))
}

/// 解析 ISO 8601 扩展格式的时刻部分，返回 `(时, 分, 秒, 毫秒)`，不校验范围。
///
/// 接受 `HH:MM:SS`（毫秒按 0 处理）与 `HH:MM:SS.mmm`（毫秒恰好三位）两种形状。
pub(crate) fn parse_time(input: &str) -> Result<(u8, u8, u8, u16), IsoError> {
    let bytes = input.as_bytes();
    let millisecond = match bytes.len() {
        8 => 0,
        12 if bytes[8] == b'.' => {
            parse_three_digits(&bytes[9..12]).ok_or(IsoError::InvalidFormat)?
        }
        _ => return Err(IsoError::InvalidFormat),
    };
    if bytes[2] != b':' || bytes[5] != b':' {
        return Err(IsoError::InvalidFormat);
    }

    let hour = parse_two_digits(&bytes[0..2]).ok_or(IsoError::InvalidFormat)?;
    let minute = parse_two_digits(&bytes[3..5]).ok_or(IsoError::InvalidFormat)?;
    let second = parse_two_digits(&bytes[6..8]).ok_or(IsoError::InvalidFormat)?;
    Ok((hour, minute, second, millisecond))
}

/// 格式化日期字段。调用方负责先校验日期合法。
pub(crate) fn format_date(year: i32, month: u8, day: u8) -> String {
    if (1..=9_999).contains(&year) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:+05}-{month:02}-{day:02}")
    }
}

/// 格式化时刻字段。调用方负责先校验时刻合法。
pub(crate) fn format_time(hour: u8, minute: u8, second: u8, millisecond: u16) -> String {
    format!("{hour:02}:{minute:02}:{second:02}.{millisecond:03}")
}

fn parse_two_digits(bytes: &[u8]) -> Option<u8> {
    if bytes.len() != 2 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some((bytes[0] - b'0') * 10 + (bytes[1] - b'0'))
}

fn parse_three_digits(bytes: &[u8]) -> Option<u16> {
    if bytes.len() != 3 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(
        u16::from(bytes[0] - b'0') * 100
            + u16::from(bytes[1] - b'0') * 10
            + u16::from(bytes[2] - b'0'),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `IsoError` 实现 `Display + std::error::Error + Send + Sync + 'static`，
    /// 三个变体有清晰的文案，并可通过 `?` 转成 `Box<dyn Error>`。
    #[test]
    fn test_iso_error_traits_and_display() {
        fn assert_std_error<E: Error + Send + Sync + 'static>() {}
        assert_std_error::<IsoError>();

        assert_eq!(
            IsoError::InvalidFormat.to_string(),
            "invalid ISO 8601 format"
        );
        assert_eq!(IsoError::InvalidDate.to_string(), "invalid date");
        assert_eq!(IsoError::InvalidTime.to_string(), "invalid time");

        fn fail() -> Result<(), Box<dyn Error>> {
            Err(IsoError::InvalidDate)?
        }
        assert_eq!(fail().unwrap_err().to_string(), "invalid date");
    }

    /// 日期字段解析接受无符号四位年份和带符号的扩展年份，并保留带符号数值；
    /// 月份、日期按两位数返回，但合法性由调用方判断。
    #[test]
    fn test_parse_date() {
        assert_eq!(parse_date("2024-02-29"), Ok((2024, 2, 29)));
        assert_eq!(parse_date("0000-01-01"), Ok((0, 1, 1)));
        assert_eq!(parse_date("-0001-12-31"), Ok((-1, 12, 31)));
        assert_eq!(parse_date("+10000-01-02"), Ok((10_000, 1, 2)));
        assert_eq!(parse_date("+2024-02-29"), Ok((2024, 2, 29)));
        assert_eq!(parse_date("+2147483647-12-31"), Ok((i32::MAX, 12, 31)));
        assert_eq!(parse_date("-2147483648-01-01"), Ok((i32::MIN, 1, 1)));
    }

    /// 日期字段解析拒绝错误长度、无符号年份不是四位、缺少符号位数和溢出的年份。
    #[test]
    fn test_parse_date_invalid_format() {
        for input in [
            "",
            "2024-02-29T",
            "2024-2-29",
            "2024-02-9",
            "2024/02/29",
            "2024-02-29-",
            " 2024-02-29",
            "10000-01-01",
            "+024-02-29",
            "-001-01-01",
            "++2024-01-01",
            "+-2024-01-01",
            "2024-0a-01",
            "2024-02-2a",
            "+2147483648-01-01",
            "-2147483649-01-01",
        ] {
            assert_eq!(
                parse_date(input),
                Err(IsoError::InvalidFormat),
                "input: {input:?}"
            );
        }
    }

    /// 时刻字段解析接受 `HH:MM:SS` 与 `HH:MM:SS.mmm` 两种形状并正确返回四组
    /// 字段（省略毫秒按 0 处理）；字段越界是语义错误，由调用方校验。
    #[test]
    fn test_parse_time() {
        assert_eq!(parse_time("00:00:00.000"), Ok((0, 0, 0, 0)));
        assert_eq!(parse_time("23:59:59.999"), Ok((23, 59, 59, 999)));
        assert_eq!(parse_time("99:99:99.999"), Ok((99, 99, 99, 999)));
        assert_eq!(parse_time("00:00:00"), Ok((0, 0, 0, 0)));
        assert_eq!(parse_time("09:05:07"), Ok((9, 5, 7, 0)));
        assert_eq!(parse_time("23:59:59"), Ok((23, 59, 59, 0)));
    }

    /// 时刻字段解析拒绝错误长度、分隔符、非 ASCII 数字和额外后缀。
    #[test]
    fn test_parse_time_invalid_format() {
        for input in [
            "",
            "9:05:07.008",
            "09:5:07.008",
            "09:05:7.008",
            "09:05:07.8",
            "09:05:07.0000",
            "09-05-07.000",
            "09-05-07",
            "09:05:0",
            "09:05:07,000",
            "09:05:07.00a",
            "09:05:07.008Z",
            " 09:05:07.008",
        ] {
            assert_eq!(
                parse_time(input),
                Err(IsoError::InvalidFormat),
                "input: {input:?}"
            );
        }
    }

    /// 日期与时刻格式化共用同一套字段宽度规则：普通四位年份不加号，四位范围外
    /// 使用带符号扩展年份，时刻保持 `HH:MM:SS.mmm`。
    #[test]
    fn test_format_fields() {
        assert_eq!(format_date(1, 1, 1), "0001-01-01");
        assert_eq!(format_date(9_999, 12, 31), "9999-12-31");
        assert_eq!(format_date(-1, 12, 31), "-0001-12-31");
        assert_eq!(format_date(10_000, 1, 2), "+10000-01-02");
        assert_eq!(format_time(9, 5, 7, 8), "09:05:07.008");
        assert_eq!(format_time(23, 59, 59, 0), "23:59:59.000");
    }
}

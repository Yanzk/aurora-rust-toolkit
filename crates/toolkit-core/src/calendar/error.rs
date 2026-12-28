//! 日历计算统一错误类型。
//!
//! [`CalendarError`] 汇总公历日期、时刻、农历日期、节气与干支查询中可能出现的
//! 全部失败原因，并通过 [`CalendarResult`] 统一返回。`parse_iso` 系列解析函数
//! 仍使用输入格式专用的 [`IsoError`](super::IsoError)，可通过
//! `From<IsoError>` 转换为 `CalendarError`。

use std::error::Error;
use std::fmt::{Display, Formatter};

use super::IsoError;

/// 日历计算失败的统一错误类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CalendarError {
    /// 公历日期的月、日组合不合法，或落在 1582-10-05 至 1582-10-14 的改历空档。
    InvalidDate {
        /// 年份
        year: i32,
        /// 月份
        month: u8,
        /// 日号
        day: u8,
    },
    /// 年份 0 不合法。
    InvalidYear {
        /// 非法年份
        year: i64,
    },
    /// 时刻字段越界（小时 0–23、分钟 0–59、秒 0–59、毫秒 0–999）。
    InvalidTime {
        /// 小时
        hour: u8,
        /// 分钟
        minute: u8,
        /// 秒
        second: u8,
        /// 毫秒
        millisecond: u16,
    },
    /// 农历日期不存在，例如月份不在 1–12、日号超出当月天数，或闰月标记错误。
    InvalidLunarDate {
        /// 农历年份
        year: i32,
        /// 农历月份（闰月时为被闰的月份）
        month: u8,
        /// 农历日号
        day: u8,
        /// 是否闰月
        is_leap_month: bool,
    },
    /// 公历日期超出了农历或节气数据表支持的范围。
    DateOutOfRange {
        /// 年份
        year: i32,
        /// 月份
        month: u8,
        /// 日号
        day: u8,
    },
    /// 年份超出了数据表支持的范围。
    YearOutOfRange {
        /// 请求的年份
        year: i64,
        /// 支持的最小年份
        min: i64,
        /// 支持的最大年份
        max: i64,
    },
    /// 索引越界。
    IndexOutOfRange {
        /// 请求的索引
        index: i64,
        /// 最小合法索引
        min: i64,
        /// 最大合法索引
        max: i64,
    },
    /// 一般数值越界。
    ValueOutOfRange {
        /// 数值名称
        name: &'static str,
        /// 请求的数值
        value: i64,
        /// 最小值（含）
        min: i64,
        /// 最大值（含）
        max: i64,
    },
    /// 日期或时间运算溢出，或结果落入无法表示的日期范围。
    Overflow {
        /// 发生溢出的操作，例如 `Date::add_days`
        operation: &'static str,
    },
    /// 内部数据表格式异常。
    DataError {
        /// 数据表或计算阶段
        context: &'static str,
    },
    /// ISO 8601 输入解析失败。
    Iso(IsoError),
}

impl Display for CalendarError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDate { year, month, day } => {
                write!(formatter, "invalid date {year:04}-{month:02}-{day:02}")
            }
            Self::InvalidYear { year } => write!(formatter, "invalid year {year}"),
            Self::InvalidTime {
                hour,
                minute,
                second,
                millisecond,
            } => write!(
                formatter,
                "invalid time {hour:02}:{minute:02}:{second:02}.{millisecond:03}"
            ),
            Self::InvalidLunarDate {
                year,
                month,
                day,
                is_leap_month,
            } => {
                write!(
                    formatter,
                    "invalid lunar date {year:04}-{month:02}-{day:02}"
                )?;
                if *is_leap_month {
                    formatter.write_str(" (leap month)")?;
                }
                Ok(())
            }
            Self::DateOutOfRange { year, month, day } => {
                write!(
                    formatter,
                    "date {year:04}-{month:02}-{day:02} is out of range"
                )
            }
            Self::YearOutOfRange { year, min, max } => {
                write!(formatter, "year {year} out of range {min}..={max}")
            }
            Self::IndexOutOfRange { index, min, max } => {
                write!(formatter, "index {index} out of range {min}..={max}")
            }
            Self::ValueOutOfRange {
                name,
                value,
                min,
                max,
            } => write!(formatter, "{name} {value} out of range {min}..={max}"),
            Self::Overflow { operation } => {
                write!(formatter, "arithmetic overflow in {operation}")
            }
            Self::DataError { context } => {
                write!(formatter, "invalid calendar data: {context}")
            }
            Self::Iso(error) => write!(formatter, "ISO 8601 parse error: {error}"),
        }
    }
}

impl Error for CalendarError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Iso(error) => Some(error),
            _ => None,
        }
    }
}

impl From<IsoError> for CalendarError {
    fn from(error: IsoError) -> Self {
        Self::Iso(error)
    }
}

/// 日历计算统一使用的 [`Result`] 别名。
pub type CalendarResult<T> = Result<T, CalendarError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iso_error_conversion() {
        let error = CalendarError::from(IsoError::InvalidDate);
        assert_eq!(error, CalendarError::Iso(IsoError::InvalidDate));
        assert_eq!(error.to_string(), "ISO 8601 parse error: invalid date");
        assert!(error.source().is_some());
        assert!(CalendarError::InvalidYear { year: 0 }.source().is_none());
    }
}

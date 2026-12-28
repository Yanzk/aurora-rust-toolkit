//! 一天内时刻模块。
//!
//! [`Time`] 表示不带日期和时区的民用时刻，由时、分、秒和毫秒四个字段组成。
//! 字段公开，可以直接构造；与 [`Date`](super::date::Date) 一样，非法状态可以
//! 表示，需要时使用 [`Time::is_valid`] 校验，或者通过 [`Time::from_hms`]、
//! [`Time::from_hms_millis`] 与 [`Time::from_millis_of_day`] 构造合法值。
//!
//! 本类型只表示一天内的位置，不处理闰秒、时区、夏令时或跨午夜的时间差。
//! [`Time::parse_iso`] 与 [`Time::format_iso`] 使用统一的 ISO 8601 扩展格式
//! `HH:MM:SS.mmm`，解析错误为 [`IsoError`]，其余可能失败的构造、格式化与
//! 换算返回 [`CalendarError`]。

use super::error::{CalendarError, CalendarResult};
use crate::calendar::iso::{self, IsoError};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

const MILLIS_PER_SECOND: u32 = 1_000;
const MILLIS_PER_MINUTE: u32 = 60 * MILLIS_PER_SECOND;
const MILLIS_PER_HOUR: u32 = 60 * MILLIS_PER_MINUTE;
const MILLIS_PER_DAY: u32 = 24 * MILLIS_PER_HOUR;

/// 一天内的民用时刻（24 小时制）。
///
/// `hour`、`minute`、`second`、`millisecond` 分别取值范围 0–23、0–59、0–59、
/// 0–999。字段均为 `pub`，可以自由构造；合法性由 [`Time::is_valid`] 判断，
/// 需要保证构造出的值合法时使用 [`Time::from_hms`]、[`Time::from_hms_millis`] 或
/// [`Time::from_millis_of_day`]。
///
/// 对合法时刻，派生的 `Ord` 按 `hour`、`minute`、`second`、`millisecond` 的
/// 顺序比较，结果与时间先后一致；非法值的比较结果没有实际意义。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::time::Time;
///
/// let time = Time { hour: 9, minute: 30, second: 15, millisecond: 250 };
/// assert!(time.is_valid());
/// assert_eq!(time.millis_of_day().unwrap(), 34_215_250);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time {
    /// 小时，取值 0–23
    pub hour: u8,
    /// 分钟，取值 0–59
    pub minute: u8,
    /// 秒，取值 0–59（不表示闰秒的 60 秒）
    pub second: u8,
    /// 毫秒，取值 0–999
    pub millisecond: u16,
}

impl Time {
    /// 判断当前时刻是否合法。
    ///
    /// 合法条件为 `hour < 24`、`minute < 60`、`second < 60`、
    /// `millisecond < 1000`；`24:00:00.000` 和闰秒 `60` 不合法。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert!(Time {
    ///     hour: 23,
    ///     minute: 59,
    ///     second: 59,
    ///     millisecond: 999,
    /// }
    /// .is_valid());
    /// assert!(!Time {
    ///     hour: 24,
    ///     minute: 0,
    ///     second: 0,
    ///     millisecond: 0,
    /// }
    /// .is_valid());
    /// ```
    pub const fn is_valid(self) -> bool {
        self.hour < 24 && self.minute < 60 && self.second < 60 && self.millisecond < 1_000
    }

    /// 用当前字段构造 [`CalendarError::InvalidTime`]。
    fn invalid_time_error(self) -> CalendarError {
        CalendarError::InvalidTime {
            hour: self.hour,
            minute: self.minute,
            second: self.second,
            millisecond: self.millisecond,
        }
    }

    /// 解析 ISO 8601 扩展格式的时刻字符串 `HH:MM:SS` 或 `HH:MM:SS.mmm`。
    ///
    /// 输入必须由 8 个或 12 个 ASCII 字节组成：2 位小时、冒号、2 位分钟、
    /// 冒号、2 位秒，可选地接小数点与 3 位毫秒；省略毫秒时按 0 处理。格式不
    /// 符合这两种形式时返回 [`IsoError::InvalidFormat`]；形式正确但小时、
    /// 分钟、秒或毫秒越界时返回 [`IsoError::InvalidTime`]，例如
    /// `24:00:00.000` 和闰秒 `60` 都不合法。
    ///
    /// 毫秒只接受省略或恰好三位（`.1`、`.1234` 等变长小数不接受）；本方法不
    /// 接受时区偏移或 `Z` 后缀。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::{time::Time, IsoError};
    ///
    /// let time = Time::parse_iso("09:05:07.008").unwrap();
    /// assert_eq!(time, Time::from_hms_millis(9, 5, 7, 8).unwrap());
    /// assert_eq!(Time::parse_iso("09:05:07").unwrap(), Time::from_hms(9, 5, 7).unwrap());
    /// assert!(matches!(
    ///     Time::parse_iso("09:05"),
    ///     Err(IsoError::InvalidFormat)
    /// ));
    /// assert!(matches!(
    ///     Time::parse_iso("09:05:07.12"),
    ///     Err(IsoError::InvalidFormat)
    /// ));
    /// assert!(matches!(
    ///     Time::parse_iso("24:00:00.000"),
    ///     Err(IsoError::InvalidTime)
    /// ));
    /// ```
    pub fn parse_iso(input: &str) -> Result<Self, IsoError> {
        let (hour, minute, second, millisecond) = iso::parse_time(input)?;
        let time = Self {
            hour,
            minute,
            second,
            millisecond,
        };
        if time.is_valid() {
            Ok(time)
        } else {
            Err(IsoError::InvalidTime)
        }
    }

    /// 将合法时刻格式化为 ISO 8601 扩展格式 `HH:MM:SS.mmm`。
    ///
    /// 小时、分钟、秒固定两位，毫秒固定三位并以 `.` 分隔；毫秒为 0 时也保留
    /// `.000`，因此输出长度恒为 12 个 ASCII 字符。结果只表示一天内的民用时刻，
    /// 不包含日期、时区偏移或 `Z` 后缀，不表示绝对时刻。字段非法时返回
    /// [`CalendarError::InvalidTime`]，错误中携带当前时刻的四个字段。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::{time::Time, CalendarError};
    ///
    /// let time = Time::from_hms_millis(9, 5, 7, 8).unwrap();
    /// assert_eq!(time.format_iso().unwrap(), "09:05:07.008");
    /// assert_eq!(
    ///     Time::from_hms(23, 59, 59).unwrap().format_iso().unwrap(),
    ///     "23:59:59.000"
    /// );
    /// let invalid = Time { hour: 24, minute: 0, second: 0, millisecond: 0 };
    /// assert!(matches!(
    ///     invalid.format_iso(),
    ///     Err(CalendarError::InvalidTime { hour: 24, .. })
    /// ));
    /// ```
    pub fn format_iso(self) -> CalendarResult<String> {
        if !self.is_valid() {
            return Err(self.invalid_time_error());
        }
        Ok(iso::format_time(
            self.hour,
            self.minute,
            self.second,
            self.millisecond,
        ))
    }

    /// 用给定的时、分、秒、毫秒构造时刻；任一字段越界时返回
    /// [`CalendarError::InvalidTime`]，错误中携带传入的四个字段。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_hms_millis(23, 59, 59, 999).unwrap(),
    ///     Time {
    ///         hour: 23,
    ///         minute: 59,
    ///         second: 59,
    ///         millisecond: 999,
    ///     }
    /// );
    /// assert!(Time::from_hms_millis(24, 0, 0, 0).is_err());
    /// ```
    pub fn from_hms_millis(
        hour: u8,
        minute: u8,
        second: u8,
        millisecond: u16,
    ) -> CalendarResult<Self> {
        let time = Self {
            hour,
            minute,
            second,
            millisecond,
        };
        if time.is_valid() {
            Ok(time)
        } else {
            Err(time.invalid_time_error())
        }
    }

    /// 用给定的时、分、秒构造时刻，毫秒固定为 0；任一字段越界时返回
    /// [`CalendarError::InvalidTime`]，错误中携带传入的字段与 0 毫秒。
    ///
    /// 等价于 `Self::from_hms_millis(hour, minute, second, 0)`。需要毫秒时请使用
    /// [`Time::from_hms_millis`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_hms(9, 30, 0).unwrap(),
    ///     Time {
    ///         hour: 9,
    ///         minute: 30,
    ///         second: 0,
    ///         millisecond: 0,
    ///     }
    /// );
    /// assert!(Time::from_hms(24, 0, 0).is_err());
    /// ```
    pub fn from_hms(hour: u8, minute: u8, second: u8) -> CalendarResult<Self> {
        Self::from_hms_millis(hour, minute, second, 0)
    }

    /// 用从 `00:00:00.000` 起经过的毫秒数构造时刻。
    ///
    /// `millis` 的合法范围是 `0..86_400_000`。越界时返回
    /// [`CalendarError::ValueOutOfRange`]，错误名称固定为 `"millis of day"`，
    /// 范围记为 `0..=86_399_999`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_millis_of_day(3_600_000).unwrap(),
    ///     Time {
    ///         hour: 1,
    ///         minute: 0,
    ///         second: 0,
    ///         millisecond: 0,
    ///     }
    /// );
    /// assert!(Time::from_millis_of_day(86_400_000).is_err());
    /// ```
    pub fn from_millis_of_day(millis: u32) -> CalendarResult<Self> {
        if millis >= MILLIS_PER_DAY {
            return Err(CalendarError::ValueOutOfRange {
                name: "millis of day",
                value: i64::from(millis),
                min: 0,
                max: i64::from(MILLIS_PER_DAY - 1),
            });
        }
        Ok(Self::from_millis_unchecked(millis))
    }

    /// 将 `0..MILLIS_PER_DAY` 内的毫秒数拆分为时、分、秒、毫秒字段。
    ///
    /// 调用方保证 `millis` 在一天范围内；本方法不做范围检查，也不产生错误。
    fn from_millis_unchecked(millis: u32) -> Self {
        let hour = (millis / MILLIS_PER_HOUR) as u8;
        let remainder = millis % MILLIS_PER_HOUR;
        let minute = (remainder / MILLIS_PER_MINUTE) as u8;
        let remainder = remainder % MILLIS_PER_MINUTE;
        let second = (remainder / MILLIS_PER_SECOND) as u8;
        let millisecond = (remainder % MILLIS_PER_SECOND) as u16;
        Self {
            hour,
            minute,
            second,
            millisecond,
        }
    }

    /// 返回从 `00:00:00.000` 到当前时刻经过的毫秒数，范围为
    /// `0..86_400_000`。
    ///
    /// 当前时刻非法时返回 [`CalendarError::InvalidTime`]，错误中携带当前时刻的
    /// 四个字段。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms_millis(1, 2, 3, 4).unwrap();
    /// assert_eq!(time.millis_of_day().unwrap(), 3_723_004);
    ///
    /// let invalid = Time { hour: 24, minute: 0, second: 0, millisecond: 0 };
    /// assert!(invalid.millis_of_day().is_err());
    /// ```
    pub fn millis_of_day(self) -> CalendarResult<u32> {
        if !self.is_valid() {
            return Err(self.invalid_time_error());
        }
        let seconds =
            u32::from(self.hour) * 3_600 + u32::from(self.minute) * 60 + u32::from(self.second);
        Ok(seconds * MILLIS_PER_SECOND + u32::from(self.millisecond))
    }

    /// 计算从当前时刻到 `other` 的毫秒差，即 `other - self`。
    ///
    /// 两者均合法时，正数表示 `other` 在当前时刻之后，负数表示在之前，0 表示
    /// 两者相同；返回值范围为 `-86_399_999..=86_399_999`。本方法只表示同一天
    /// 内的差，不处理跨午夜，例如 `23:59:59.999` 到 `00:00:00.000` 的差是
    /// 负数。返回值类型为 `i128`，与 [`DateTime::millis_until`] 保持一致。
    /// 任一时刻非法时返回 [`CalendarError::InvalidTime`]，错误中携带该非法时刻
    /// 的字段；先校验当前时刻，再校验 `other`。
    ///
    /// [`DateTime::millis_until`]: crate::calendar::datetime::DateTime::millis_until
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let start = Time::from_hms_millis(9, 30, 0, 0).unwrap();
    /// let end = Time::from_hms_millis(10, 0, 0, 250).unwrap();
    /// assert_eq!(start.millis_until(end).unwrap(), 1_800_250);
    /// assert_eq!(end.millis_until(start).unwrap(), -1_800_250);
    ///
    /// let last = Time::from_hms_millis(23, 59, 59, 999).unwrap();
    /// let midnight = Time::from_millis_of_day(0).unwrap();
    /// assert_eq!(last.millis_until(midnight).unwrap(), -86_399_999);
    /// ```
    pub fn millis_until(self, other: Self) -> CalendarResult<i128> {
        let current = i128::from(self.millis_of_day()?);
        let others = i128::from(other.millis_of_day()?);
        Ok(others - current)
    }

    /// 计算从当前时刻到 `other` 的完整秒差，即 `other - self` 的毫秒差除以
    /// 1,000 后向零截断。
    ///
    /// 正数表示 `other` 更晚，负数表示更早；不足一秒的余数被丢弃。例如
    /// `1,999` 毫秒的正差返回 `1`，反向的 `-1,999` 毫秒返回 `-1`。任一时刻
    /// 非法时返回 [`CalendarError::InvalidTime`]。本方法只表示同一天内的差，
    /// 不处理跨午夜。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let start = Time::from_hms_millis(9, 30, 0, 0).unwrap();
    /// let end = Time::from_hms_millis(10, 0, 1, 999).unwrap();
    /// assert_eq!(start.seconds_until(end).unwrap(), 1_801);
    /// assert_eq!(end.seconds_until(start).unwrap(), -1_801);
    /// ```
    pub fn seconds_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / i128::from(MILLIS_PER_SECOND))
    }

    /// 计算从当前时刻到 `other` 的完整分钟差，即 `other - self` 的毫秒差除以
    /// 60,000 后向零截断。
    ///
    /// 不足一分钟的余数被丢弃，正负号规则与 [`Time::millis_until`] 相同。任一
    /// 时刻非法时返回 [`CalendarError::InvalidTime`]。本方法只表示同一天内的
    /// 差，不处理跨午夜。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let start = Time::from_hms(9, 30, 0).unwrap();
    /// let end = Time::from_hms(10, 30, 59).unwrap();
    /// assert_eq!(start.minutes_until(end).unwrap(), 60);
    /// assert_eq!(end.minutes_until(start).unwrap(), -60);
    /// ```
    pub fn minutes_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / i128::from(MILLIS_PER_MINUTE))
    }

    /// 计算从当前时刻到 `other` 的完整小时差，即 `other - self` 的毫秒差除以
    /// 3,600,000 后向零截断。
    ///
    /// 不足一小时的余数被丢弃，正负号规则与 [`Time::millis_until`] 相同。任一
    /// 时刻非法时返回 [`CalendarError::InvalidTime`]。本方法只表示同一天内的
    /// 差，不处理跨午夜。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let start = Time::from_hms(9, 30, 0).unwrap();
    /// let end = Time::from_hms(12, 29, 59).unwrap();
    /// assert_eq!(start.hours_until(end).unwrap(), 2);
    /// assert_eq!(end.hours_until(start).unwrap(), -2);
    /// ```
    pub fn hours_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / i128::from(MILLIS_PER_HOUR))
    }

    /// 在当前时刻上增加 `hours` 小时，超过 24 小时按一天回绕。
    ///
    /// 相当于把当前时刻换算为日内总毫秒数，加上对应时长后对一天取模；跨过的
    /// 日期不会保留。例如 `23:30:00.000` 增加 1 小时得到 `00:30:00.000`。
    /// 本方法不检查 [`Time::is_valid`]，非法字段也按数值参与计算。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms(23, 30, 0).unwrap();
    /// assert_eq!(time.add_hours(1), Time::from_hms(0, 30, 0).unwrap());
    /// ```
    pub fn add_hours(self, hours: u8) -> Self {
        self.add_millis_within_day(u64::from(hours) * u64::from(MILLIS_PER_HOUR))
    }

    /// 在当前时刻上增加 `minutes` 分钟，进位到小时后按 24 小时回绕。
    ///
    /// 秒和毫秒保持不变，跨过的日期不会保留。例如 `23:59:30.123` 增加
    /// 1 分钟得到 `00:00:30.123`。本方法不检查 [`Time::is_valid`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms_millis(23, 59, 30, 123).unwrap();
    /// assert_eq!(
    ///     time.add_minutes(1),
    ///     Time::from_hms_millis(0, 0, 30, 123).unwrap()
    /// );
    /// ```
    pub fn add_minutes(self, minutes: u8) -> Self {
        self.add_millis_within_day(u64::from(minutes) * u64::from(MILLIS_PER_MINUTE))
    }

    /// 在当前时刻上增加 `seconds` 秒，进位到分、时后按 24 小时回绕。
    ///
    /// 毫秒保持不变，跨过的日期不会保留。例如 `23:59:59.999` 增加 1 秒得到
    /// `00:00:00.999`。本方法不检查 [`Time::is_valid`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms_millis(23, 59, 59, 999).unwrap();
    /// assert_eq!(
    ///     time.add_seconds(1),
    ///     Time::from_hms_millis(0, 0, 0, 999).unwrap()
    /// );
    /// ```
    pub fn add_seconds(self, seconds: u8) -> Self {
        self.add_millis_within_day(u64::from(seconds) * u64::from(MILLIS_PER_SECOND))
    }

    /// 在当前时刻上增加 `millis` 毫秒，进位到秒、分、时后按 24 小时回绕。
    ///
    /// 跨过的日期不会保留。例如 `23:59:59.999` 增加 1 毫秒得到
    /// `00:00:00.000`。本方法不检查 [`Time::is_valid`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms_millis(23, 59, 59, 999).unwrap();
    /// assert_eq!(
    ///     time.add_millis(1),
    ///     Time::from_hms_millis(0, 0, 0, 0).unwrap()
    /// );
    /// ```
    pub fn add_millis(self, millis: u16) -> Self {
        self.add_millis_within_day(u64::from(millis))
    }

    /// 把当前字段按数值换算为日内总毫秒数，加上 `delta_millis` 后对一天取模。
    ///
    /// 取模结果必然落在 `0..MILLIS_PER_DAY` 内，因此直接拆分字段，
    /// 不经过可能失败的构造路径。
    fn add_millis_within_day(self, delta_millis: u64) -> Self {
        let current = u64::from(self.hour) * u64::from(MILLIS_PER_HOUR)
            + u64::from(self.minute) * u64::from(MILLIS_PER_MINUTE)
            + u64::from(self.second) * u64::from(MILLIS_PER_SECOND)
            + u64::from(self.millisecond);
        let wrapped = (current + delta_millis) % u64::from(MILLIS_PER_DAY);
        Self::from_millis_unchecked(wrapped as u32)
    }
}

/// 以 ISO 8601 扩展格式输出时刻（`HH:MM:SS.mmm`，与 [`Time::format_iso`] 一致）。
///
/// 合法值的输出与 [`Time::format_iso`] 一致；非法值不校验，按字段原样输出。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::time::Time;
///
/// let time = Time::from_hms_millis(9, 5, 7, 8).unwrap();
/// assert_eq!(time.to_string(), "09:05:07.008");
/// ```
impl Display for Time {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}",
            iso::format_time(self.hour, self.minute, self.second, self.millisecond)
        )
    }
}

/// 以 ISO 8601 扩展格式解析时刻字符串，规则与 [`Time::parse_iso`] 完全相同
/// （`HH:MM:SS` 或 `HH:MM:SS.mmm`，毫秒可省略）。
///
/// 本实现与 [`Time::parse_iso`] 等价，提供标准的 [`FromStr`](std::str::FromStr)
/// 入口：既支持 `"...".parse::<Time>()` 的惯用写法，也便于 `T: FromStr`
/// 泛型约束（如 clap 的 `value_parser!`）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::time::Time;
///
/// let time = "09:05:07".parse::<Time>().unwrap();
/// assert_eq!(time, Time::from_hms(9, 5, 7).unwrap());
/// assert!("09:05".parse::<Time>().is_err());
/// ```
impl FromStr for Time {
    type Err = IsoError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse_iso(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Display 输出与 format_iso 一致；非法时刻按字段原样输出。
    #[test]
    fn test_display() {
        let time = Time::from_hms_millis(9, 5, 7, 8).unwrap();
        assert_eq!(time.to_string(), "09:05:07.008");
        assert_eq!(time.to_string(), time.format_iso().unwrap());
        let midnight = Time::from_hms(23, 59, 59).unwrap();
        assert_eq!(midnight.to_string(), "23:59:59.000");
        // 非法时刻不校验，按字段原样输出
        assert_eq!(
            Time {
                hour: 99,
                minute: 0,
                second: 0,
                millisecond: 0
            }
            .to_string(),
            "99:00:00.000"
        );
    }

    fn time(hour: u8, minute: u8, second: u8, millisecond: u16) -> Time {
        Time {
            hour,
            minute,
            second,
            millisecond,
        }
    }

    fn invalid_time(hour: u8, minute: u8, second: u8, millisecond: u16) -> CalendarError {
        CalendarError::InvalidTime {
            hour,
            minute,
            second,
            millisecond,
        }
    }

    fn millis_out_of_range(value: u32) -> CalendarError {
        CalendarError::ValueOutOfRange {
            name: "millis of day",
            value: i64::from(value),
            min: 0,
            max: 86_399_999,
        }
    }

    /// `parse_iso` 解析 `HH:MM:SS.mmm` 与省略毫秒的 `HH:MM:SS`：覆盖零点、
    /// 各字段补零、普通毫秒和日末边界，并与按字段构造的时刻相等。
    #[test]
    fn test_parse_iso() {
        for (input, expected) in [
            ("00:00:00.000", time(0, 0, 0, 0)),
            ("01:02:03.004", time(1, 2, 3, 4)),
            ("09:05:07.008", time(9, 5, 7, 8)),
            ("12:34:56.789", time(12, 34, 56, 789)),
            ("23:59:59.000", time(23, 59, 59, 0)),
            ("23:59:59.999", time(23, 59, 59, 999)),
            ("00:00:00", time(0, 0, 0, 0)),
            ("09:05:07", time(9, 5, 7, 0)),
            ("23:59:59", time(23, 59, 59, 0)),
        ] {
            assert_eq!(Time::parse_iso(input).unwrap(), expected);
        }
    }

    /// `FromStr` 与 `parse_iso` 规则相同：`HH:MM:SS` 与 `HH:MM:SS.mmm` 成功，
    /// 宽度不符或缺秒的写法拒绝。
    #[test]
    fn test_from_str() {
        assert_eq!("09:05:07".parse::<Time>(), Ok(time(9, 5, 7, 0)));
        assert_eq!("09:05:07.008".parse::<Time>(), Ok(time(9, 5, 7, 8)));
        for input in ["", "09:05", "9:05:07", "09:05:07.12"] {
            assert!(
                matches!(input.parse::<Time>(), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
        assert!(matches!(
            "24:00:00.000".parse::<Time>(),
            Err(IsoError::InvalidTime)
        ));
    }

    /// `parse_iso` 的格式错误：长度不符、分隔符错误、数字字段宽度不足或不是
    /// 纯 ASCII 数字（含正负号、空格和带时区后缀）都返回 `IsoError::InvalidFormat`。
    #[test]
    fn test_parse_iso_invalid_format() {
        for input in [
            "",
            "09:05",
            "9:05:07.008",
            "09:5:07.008",
            "09:05:7.008",
            "09:05:07.8",
            "09:05:07.0080",
            "09-05-07.008",
            "09-05-07",
            "09:05:0",
            "09:05:07,008",
            "09:05:07.008Z",
            "+9:05:07.008",
            " 9:05:07.008",
            "09:05:07.é08",
        ] {
            assert!(
                matches!(Time::parse_iso(input), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
    }

    /// `parse_iso` 的形式正确但字段越界时返回 `IsoError::InvalidTime`：覆盖
    /// 小时 24、分钟或秒 60（含闰秒）及全部字段取最大值。
    #[test]
    fn test_parse_iso_invalid_time() {
        for input in [
            "24:00:00.000",
            "00:60:00.000",
            "00:00:60.000",
            "99:99:99.999",
        ] {
            assert!(
                matches!(Time::parse_iso(input), Err(IsoError::InvalidTime)),
                "input: {input:?}"
            );
        }
    }

    /// 时刻合法性：覆盖零点和日末边界，并验证小时 24、分钟 60、秒 60、
    /// 毫秒 1000 以及全部字段取最大值时均非法。
    #[test]
    fn test_is_valid() {
        assert!(time(0, 0, 0, 0).is_valid());
        assert!(time(23, 59, 59, 999).is_valid());
        assert!(!time(24, 0, 0, 0).is_valid());
        assert!(!time(0, 60, 0, 0).is_valid());
        assert!(!time(0, 0, 60, 0).is_valid());
        assert!(!time(0, 0, 0, 1_000).is_valid());
        assert!(!time(u8::MAX, u8::MAX, u8::MAX, u16::MAX).is_valid());
    }

    /// `format_iso` 对合法时刻输出固定宽度 ISO 8601 扩展格式 `HH:MM:SS.mmm`：
    /// 覆盖零点、各字段补零、普通毫秒和日末边界，并确认毫秒为 0 时保留 `.000`；
    /// 输出可被 `parse_iso` 无损解析。
    #[test]
    fn test_format_iso() {
        let cases = [
            (time(0, 0, 0, 0), "00:00:00.000"),
            (time(1, 2, 3, 4), "01:02:03.004"),
            (time(9, 5, 7, 8), "09:05:07.008"),
            (time(12, 34, 56, 789), "12:34:56.789"),
            (time(23, 59, 59, 0), "23:59:59.000"),
            (time(23, 59, 59, 999), "23:59:59.999"),
        ];
        for (input, expected) in cases {
            let formatted = input.format_iso().unwrap();
            assert_eq!(formatted, expected);
            assert_eq!(formatted.len(), 12);
            assert_eq!(Time::parse_iso(&formatted), Ok(input));
        }
    }

    /// `format_iso` 对非法时刻返回携带该时刻字段的 `InvalidTime`：覆盖小时、
    /// 分钟、秒、毫秒各自越界以及全部字段取最大值的情况，不输出不符合 ISO 格式
    /// 的字符串。
    #[test]
    fn test_format_iso_invalid() {
        let invalid = [
            time(24, 0, 0, 0),
            time(23, 60, 0, 0),
            time(23, 59, 60, 0),
            time(23, 59, 59, 1_000),
            time(u8::MAX, u8::MAX, u8::MAX, u16::MAX),
        ];
        for value in invalid {
            assert_eq!(
                value.format_iso(),
                Err(invalid_time(
                    value.hour,
                    value.minute,
                    value.second,
                    value.millisecond,
                ))
            );
        }
    }

    /// 派生的 `Ord` 按 hour、minute、second、millisecond 的字典序比较；
    /// 每个较小单位的最大值都小于下一单位的最小值，相同字段值的时刻相等。
    #[test]
    fn test_time_ordering() {
        let ordered = [
            time(0, 0, 0, 0),
            time(0, 0, 0, 1),
            time(0, 0, 0, 999),
            time(0, 0, 1, 0),
            time(0, 1, 0, 0),
            time(1, 0, 0, 0),
            time(23, 59, 59, 999),
        ];
        assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(time(12, 30, 45, 500), time(12, 30, 45, 500));
    }

    /// `from_hms_millis` 保留四个字段，并在边界值合法时构造成功；小时、
    /// 分钟、秒或毫秒任一越界时返回携带传入字段的 `InvalidTime`。
    #[test]
    fn test_from_hms_millis() {
        assert_eq!(Time::from_hms_millis(0, 0, 0, 0), Ok(time(0, 0, 0, 0)));
        assert_eq!(
            Time::from_hms_millis(23, 59, 59, 999),
            Ok(time(23, 59, 59, 999))
        );
        assert_eq!(
            Time::from_hms_millis(24, 0, 0, 0),
            Err(invalid_time(24, 0, 0, 0))
        );
        assert_eq!(
            Time::from_hms_millis(0, 60, 0, 0),
            Err(invalid_time(0, 60, 0, 0))
        );
        assert_eq!(
            Time::from_hms_millis(0, 0, 60, 0),
            Err(invalid_time(0, 0, 60, 0))
        );
        assert_eq!(
            Time::from_hms_millis(0, 0, 0, 1_000),
            Err(invalid_time(0, 0, 0, 1_000))
        );
        assert_eq!(
            Time::from_hms_millis(u8::MAX, u8::MAX, u8::MAX, u16::MAX),
            Err(invalid_time(u8::MAX, u8::MAX, u8::MAX, u16::MAX))
        );
    }

    /// 整秒构造：覆盖零点、日末和毫秒固定为 0，并验证小时、分钟、秒越界时
    /// 返回携带 0 毫秒的 `InvalidTime`。
    #[test]
    fn test_from_hms() {
        assert_eq!(Time::from_hms(0, 0, 0), Ok(time(0, 0, 0, 0)));
        assert_eq!(Time::from_hms(23, 59, 59), Ok(time(23, 59, 59, 0)));
        assert_eq!(
            Time::from_hms(12, 34, 56).unwrap().millis_of_day(),
            Ok(45_296_000)
        );
        assert_eq!(Time::from_hms(24, 0, 0), Err(invalid_time(24, 0, 0, 0)));
        assert_eq!(Time::from_hms(0, 60, 0), Err(invalid_time(0, 60, 0, 0)));
        assert_eq!(Time::from_hms(0, 0, 60), Err(invalid_time(0, 0, 60, 0)));
        assert_eq!(
            Time::from_hms(u8::MAX, u8::MAX, u8::MAX),
            Err(invalid_time(u8::MAX, u8::MAX, u8::MAX, 0))
        );
    }

    /// 日内毫秒转时刻：覆盖 0、不足一秒、整秒、整分、整时、日末最大值，
    /// 以及等于一天的毫秒数和 `u32::MAX` 两个越界值；越界时返回
    /// `ValueOutOfRange`。
    #[test]
    fn test_from_millis_of_day() {
        assert_eq!(Time::from_millis_of_day(0), Ok(time(0, 0, 0, 0)));
        assert_eq!(Time::from_millis_of_day(1), Ok(time(0, 0, 0, 1)));
        assert_eq!(Time::from_millis_of_day(999), Ok(time(0, 0, 0, 999)));
        assert_eq!(Time::from_millis_of_day(1_000), Ok(time(0, 0, 1, 0)));
        assert_eq!(Time::from_millis_of_day(60_000), Ok(time(0, 1, 0, 0)));
        assert_eq!(Time::from_millis_of_day(3_600_000), Ok(time(1, 0, 0, 0)));
        assert_eq!(
            Time::from_millis_of_day(86_399_999),
            Ok(time(23, 59, 59, 999))
        );
        assert_eq!(
            Time::from_millis_of_day(86_400_000),
            Err(millis_out_of_range(86_400_000))
        );
        assert_eq!(
            Time::from_millis_of_day(u32::MAX),
            Err(millis_out_of_range(u32::MAX))
        );
    }

    /// 时刻转日内毫秒：`millis_of_day` 按 `((小时 * 60 + 分钟) * 60 + 秒)
    /// * 1000 + 毫秒` 计算，覆盖零点和日末上限；任一字段非法时返回携带该时刻
    /// 字段的 `InvalidTime`。
    #[test]
    fn test_millis_of_day() {
        assert_eq!(time(0, 0, 0, 0).millis_of_day(), Ok(0));
        assert_eq!(time(0, 0, 0, 1).millis_of_day(), Ok(1));
        assert_eq!(time(0, 0, 1, 0).millis_of_day(), Ok(1_000));
        assert_eq!(time(0, 1, 0, 0).millis_of_day(), Ok(60_000));
        assert_eq!(time(1, 0, 0, 0).millis_of_day(), Ok(3_600_000));
        assert_eq!(time(12, 34, 56, 789).millis_of_day(), Ok(45_296_789));
        assert_eq!(time(23, 59, 59, 999).millis_of_day(), Ok(86_399_999));
        assert_eq!(
            time(24, 0, 0, 0).millis_of_day(),
            Err(invalid_time(24, 0, 0, 0))
        );
        assert_eq!(
            time(0, 60, 0, 0).millis_of_day(),
            Err(invalid_time(0, 60, 0, 0))
        );
        assert_eq!(
            time(0, 0, 60, 0).millis_of_day(),
            Err(invalid_time(0, 0, 60, 0))
        );
        assert_eq!(
            time(0, 0, 0, 1_000).millis_of_day(),
            Err(invalid_time(0, 0, 0, 1_000))
        );
    }

    /// `from_millis_of_day` 与 `millis_of_day` 在合法范围内互为逆运算；
    /// 对边界时刻和一组普通时刻逐一往返验证。
    #[test]
    fn test_millis_of_day_round_trip() {
        let samples = [
            time(0, 0, 0, 0),
            time(0, 0, 0, 1),
            time(0, 0, 0, 999),
            time(0, 0, 1, 0),
            time(0, 59, 59, 999),
            time(1, 0, 0, 0),
            time(9, 30, 45, 250),
            time(12, 0, 0, 0),
            time(23, 59, 59, 999),
        ];
        for sample in samples {
            let millis = sample.millis_of_day().unwrap();
            assert_eq!(Time::from_millis_of_day(millis), Ok(sample));
        }
    }

    /// `millis_until` 返回 `other - self`：同刻为 0，向较晚时刻为正、较早为负；
    /// 覆盖跨时、跨分、跨秒的计时，以及从日末到零点的负差（不跨午夜）。
    #[test]
    fn test_millis_until() {
        let start = time(9, 30, 0, 0);
        let end = time(10, 0, 0, 250);
        assert_eq!(start.millis_until(end), Ok(1_800_250));
        assert_eq!(end.millis_until(start), Ok(-1_800_250));
        assert_eq!(start.millis_until(start), Ok(0));

        let midnight = time(0, 0, 0, 0);
        let last = time(23, 59, 59, 999);
        assert_eq!(midnight.millis_until(last), Ok(86_399_999));
        assert_eq!(last.millis_until(midnight), Ok(-86_399_999));
    }

    /// 非法时刻参与时间差计算：先校验当前时刻，再校验 `other`，返回携带该非法
    /// 时刻字段的 `InvalidTime`，不返回错误差值。
    #[test]
    fn test_millis_until_invalid_input() {
        let valid = time(12, 0, 0, 0);
        assert_eq!(
            time(24, 0, 0, 0).millis_until(valid),
            Err(invalid_time(24, 0, 0, 0))
        );
        assert_eq!(
            valid.millis_until(time(0, 60, 0, 0)),
            Err(invalid_time(0, 60, 0, 0))
        );
        assert_eq!(
            time(0, 0, 60, 0).millis_until(time(0, 0, 0, 1_000)),
            Err(invalid_time(0, 0, 60, 0))
        );
    }

    /// `seconds_until` 返回向零截断的完整秒差：1,999 毫秒的正反向分别为
    /// 1 与 -1，不足一秒的差为 0；并覆盖日末的最大正差。
    #[test]
    fn test_seconds_until() {
        let start = time(9, 30, 0, 0);
        let end = time(10, 0, 1, 999);
        assert_eq!(start.seconds_until(end), Ok(1_801));
        assert_eq!(end.seconds_until(start), Ok(-1_801));
        assert_eq!(start.seconds_until(start), Ok(0));
        assert_eq!(start.seconds_until(time(9, 30, 0, 999)), Ok(0));
        assert_eq!(time(9, 30, 0, 999).seconds_until(start), Ok(0));
        assert_eq!(start.seconds_until(time(9, 29, 58, 1)), Ok(-1));
        assert_eq!(
            time(0, 0, 0, 0).seconds_until(time(23, 59, 59, 999)),
            Ok(86_399)
        );
    }

    /// `minutes_until` 按 60,000 毫秒换算并向零截断：差 119,999 毫秒只算
    /// 1 分钟，差 -60,999 毫秒为 -1 分钟，不足一分钟的差为 0。
    #[test]
    fn test_minutes_until() {
        let start = time(9, 30, 0, 0);
        assert_eq!(start.minutes_until(time(10, 30, 59, 999)), Ok(60));
        assert_eq!(time(10, 30, 59, 999).minutes_until(start), Ok(-60));
        assert_eq!(start.minutes_until(time(9, 31, 59, 999)), Ok(1));
        assert_eq!(start.minutes_until(time(9, 30, 59, 999)), Ok(0));
        assert_eq!(start.minutes_until(time(9, 28, 59, 1)), Ok(-1));
    }

    /// `hours_until` 按 3,600,000 毫秒换算并向零截断：差 2 小时 59 分
    /// 59 秒 999 毫秒只算 2 小时，反向为 -2 小时；正好 3 小时为 3。
    #[test]
    fn test_hours_until() {
        let start = time(9, 30, 0, 0);
        let end = time(12, 29, 59, 999);
        assert_eq!(start.hours_until(end), Ok(2));
        assert_eq!(end.hours_until(start), Ok(-2));
        assert_eq!(start.hours_until(time(12, 30, 0, 0)), Ok(3));
        assert_eq!(time(12, 30, 0, 0).hours_until(start), Ok(-3));
    }

    /// 新增的三个单位差方法在当前时刻或 `other` 任一非法时都返回 `InvalidTime`，
    /// 不产生截断后的错误结果。
    #[test]
    fn test_unit_until_invalid_input() {
        let methods: [fn(Time, Time) -> CalendarResult<i128>; 3] =
            [Time::seconds_until, Time::minutes_until, Time::hours_until];
        let valid = time(12, 0, 0, 0);
        for until in methods {
            assert_eq!(
                until(time(24, 0, 0, 0), valid),
                Err(invalid_time(24, 0, 0, 0))
            );
            assert_eq!(
                until(valid, time(0, 60, 0, 0)),
                Err(invalid_time(0, 60, 0, 0))
            );
            assert_eq!(
                until(time(0, 0, 60, 0), time(0, 0, 0, 1_000)),
                Err(invalid_time(0, 0, 60, 0))
            );
        }
    }

    /// 增加小时只改变小时字段，分、秒、毫秒保持不变；覆盖 0 和 24 小时的
    /// 恒等结果、跨午夜回绕，以及最大 `u8` 增量不会发生溢出。
    #[test]
    fn test_add_hours() {
        let base = time(10, 20, 30, 400);
        assert_eq!(base.add_hours(0), base);
        assert_eq!(base.add_hours(2), time(12, 20, 30, 400));
        assert_eq!(time(0, 0, 0, 0).add_hours(24), time(0, 0, 0, 0));
        assert_eq!(time(23, 30, 0, 0).add_hours(1), time(0, 30, 0, 0));
        assert_eq!(time(23, 59, 59, 999).add_hours(255), time(14, 59, 59, 999));
        assert_eq!(time(23, 59, 59, 999).add_hours(48), time(23, 59, 59, 999));
    }

    /// 增加分钟把进位带到小时并按 24 小时回绕，秒和毫秒保持不变；覆盖不跨时、
    /// 跨时、跨午夜，以及最大 `u8` 增量跨越多个小时的情况。
    #[test]
    fn test_add_minutes() {
        let base = time(10, 20, 30, 400);
        assert_eq!(base.add_minutes(0), base);
        assert_eq!(base.add_minutes(15), time(10, 35, 30, 400));
        assert_eq!(base.add_minutes(255), time(14, 35, 30, 400));
        assert_eq!(time(23, 59, 30, 400).add_minutes(1), time(0, 0, 30, 400));
        assert_eq!(time(23, 59, 30, 400).add_minutes(61), time(1, 0, 30, 400));
        assert_eq!(time(23, 59, 59, 999).add_minutes(255), time(4, 14, 59, 999));
    }

    /// 增加秒把进位带到分和时并按 24 小时回绕，毫秒保持不变；覆盖跨秒、
    /// 跨分、跨午夜及最大 `u8` 增量。
    #[test]
    fn test_add_seconds() {
        let base = time(12, 34, 56, 789);
        assert_eq!(base.add_seconds(0), base);
        assert_eq!(base.add_seconds(3), time(12, 34, 59, 789));
        assert_eq!(base.add_seconds(4), time(12, 35, 0, 789));
        assert_eq!(base.add_seconds(8), time(12, 35, 4, 789));
        assert_eq!(time(23, 59, 59, 999).add_seconds(1), time(0, 0, 0, 999));
        assert_eq!(time(23, 59, 59, 999).add_seconds(255), time(0, 4, 14, 999));
    }

    /// 增加毫秒把进位逐级带到秒、分、时并按 24 小时回绕；覆盖个位毫秒、
    /// 满一秒、满一分钟、跨午夜和最大 `u16` 增量。
    #[test]
    fn test_add_millis() {
        let base = time(12, 34, 56, 789);
        assert_eq!(base.add_millis(0), base);
        assert_eq!(base.add_millis(1), time(12, 34, 56, 790));
        assert_eq!(base.add_millis(211), time(12, 34, 57, 0));
        assert_eq!(base.add_millis(3_211), time(12, 35, 0, 0));
        assert_eq!(base.add_millis(1_000), time(12, 34, 57, 789));
        assert_eq!(time(0, 0, 0, 0).add_millis(60_000), time(0, 1, 0, 0));
        assert_eq!(time(23, 59, 59, 999).add_millis(1), time(0, 0, 0, 0));
        assert_eq!(
            time(23, 59, 59, 999).add_millis(u16::MAX),
            time(0, 1, 5, 534)
        );
    }
}

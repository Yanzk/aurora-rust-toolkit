//! 混合历日期时间模块。
//!
//! [`DateTime`] 把混合历日期 [`Date`] 和一天内的民用时刻 [`Time`] 组合成不带
//! 时区的日期时间。日期部分沿用 [`Date`] 的规则：1582-10-04 及以前按儒略历，
//! 1582-10-15 及以后按格里高利历；年份 0 与 1582-10-05 至 1582-10-14 不合法。
//! [`DateTime::is_valid`] 会同时校验日期与时刻。
//! [`DateTime::parse_iso`] 与 [`DateTime::format_iso`] 使用统一的 ISO 8601
//! 扩展格式 `YYYY-MM-DDTHH:MM:SS.mmm`，解析错误为 [`IsoError`]。
//!
//! 日期加减只改变日期并保留时刻；时、分、秒、毫秒加减则沿时间线移动，跨过
//! 午夜会自动进退位日期（不同于只在一天内回绕的 [`Time`] 加法），跨过 1582 年
//! 改历空档时会直接到 1582-10-15。所有运算方法都先校验输入，任一字段非法、
//! 结果超出可表示范围或落入年份 0 时返回 [`CalendarError`]。
//!
//! 不处理时区、夏令时或闰秒，一天固定按 24 小时、86,400,000 毫秒计算。
//! `DateTime` 派生出的比较按日期、时刻的字段顺序进行，对合法日期时间等价于
//! 时间先后。
//!
//! Unix 时间戳转换（[`DateTime::from_unix_seconds`]、[`DateTime::from_unix_millis`]、
//! [`DateTime::unix_seconds`]、[`DateTime::unix_millis`]）按 UTC 解释字段：Unix
//! 时间戳表示绝对时刻，同一时刻在所有时区都相同；构造得到的是 UTC 民用时间，
//! 导出时也把 `DateTime` 的字段视为 UTC。`DateTime` 本身仍然不带时区，这些
//! 方法不会读取或换算系统本地时区，也不涉及夏令时。

use super::error::{CalendarError, CalendarResult};
use crate::calendar::civil;
use crate::calendar::date::{Date, Weekday};
use crate::calendar::iso::IsoError;
use crate::calendar::time::Time;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

const MILLIS_PER_SECOND: i128 = 1_000;
const MILLIS_PER_MINUTE: i128 = 60 * MILLIS_PER_SECOND;
const MILLIS_PER_HOUR: i128 = 60 * MILLIS_PER_MINUTE;
const MILLIS_PER_DAY: i128 = 24 * MILLIS_PER_HOUR;

/// 混合历日期时间，由日期 [`Date`] 和时刻 [`Time`] 组成。
///
/// 字段保持私有，可通过 [`DateTime::date`] 和 [`DateTime::time`] 分别取得日期
/// 与时刻。`DateTime` 不带时区，只表示民用钟表时间，本身不指定时区；Unix
/// 时间戳转换方法会把字段按 UTC 解释，详见模块说明。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::datetime::DateTime;
///
/// let date_time = DateTime::from_ymd_hms(2024, 2, 29, 23, 59, 59).unwrap();
/// let next = date_time.add_seconds(1).unwrap();
/// assert_eq!(next, DateTime::from_ymd_hms(2024, 3, 1, 0, 0, 0).unwrap());
///
/// // 1582-10-04 的下一个真实日期是 1582-10-15。
/// let before_reform = DateTime::from_ymd_hms(1582, 10, 4, 23, 59, 59).unwrap();
/// assert_eq!(
///     before_reform.add_seconds(1).unwrap(),
///     DateTime::from_ymd_hms(1582, 10, 15, 0, 0, 0).unwrap()
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    date: Date,
    time: Time,
}

impl DateTime {
    /// 直接用日期和时刻构造 `DateTime`，不校验两个组成部分是否合法。
    ///
    /// 如需校验，可使用 [`DateTime::try_new`]，或在构造后调用
    /// [`DateTime::is_valid`]。所有加减方法和时间差方法（例如
    /// [`DateTime::millis_until`]）都会拒绝非法的日期时间。
    pub fn new(date: Date, time: Time) -> Self {
        Self { date, time }
    }

    /// 校验日期和时刻后构造 `DateTime`。
    ///
    /// 先校验日期、再校验时刻：年份 0 返回 [`CalendarError::InvalidYear`]，
    /// 其他非法日期返回 [`CalendarError::InvalidDate`]，非法时刻返回
    /// [`CalendarError::InvalidTime`]。
    pub fn try_new(date: Date, time: Time) -> CalendarResult<Self> {
        let value = Self::new(date, time);
        value.check()?;
        Ok(value)
    }

    /// 用年月日构造当天 `00:00:00.000` 的 `DateTime`。
    ///
    /// 日期按混合历校验，年份 0 返回 [`CalendarError::InvalidYear`]，
    /// 1582-10-05 至 1582-10-14 等非法日期返回 [`CalendarError::InvalidDate`]。
    pub fn from_ymd(year: i32, month: u8, day: u8) -> CalendarResult<Self> {
        Self::from_ymd_hms(year, month, day, 0, 0, 0)
    }

    /// 用年月日时分秒构造 `DateTime`，毫秒固定为 0。
    ///
    /// 日期或时刻任一字段非法时返回对应的 [`CalendarError`]。
    pub fn from_ymd_hms(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> CalendarResult<Self> {
        Self::from_ymd_hms_millis(year, month, day, hour, minute, second, 0)
    }

    /// 用年月日时分秒毫秒构造 `DateTime`；日期或时刻任一字段非法时返回对应的
    /// [`CalendarError`]。
    ///
    /// 小时范围为 0–23、分钟和秒为 0–59、毫秒为 0–999。
    pub fn from_ymd_hms_millis(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        millisecond: u16,
    ) -> CalendarResult<Self> {
        let date = Date::try_new(year, month, day)?;
        let time = Time::from_hms_millis(hour, minute, second, millisecond)?;
        Self::try_new(date, time)
    }

    /// 返回日期部分。
    pub fn date(self) -> Date {
        self.date
    }

    /// 返回时刻部分。
    pub fn time(self) -> Time {
        self.time
    }

    /// 判断日期和时刻是否都为合法值。
    ///
    /// 时刻按 24 小时制校验，不接受闰秒；日期按混合历校验。
    pub fn is_valid(self) -> bool {
        self.date.is_valid() && self.time.is_valid()
    }

    /// 解析不带时区的 ISO 8601 扩展格式日期时间。
    ///
    /// 输入格式为 `YYYY-MM-DDTHH:MM:SS` 或 `YYYY-MM-DDTHH:MM:SS.mmm`，日期与
    /// 时刻之间必须是一个大写 ASCII `T`。日期部分与时刻部分分别采用
    /// [`Date::parse_iso`] 和 [`Time::parse_iso`] 的格式：年份可为普通的四位
    /// 数字，也可使用带符号的扩展年份（如 `-0001`、`+10000`）；时刻的三位毫秒
    /// 可以省略（按 0 处理）。
    ///
    /// 缺少 `T` 或任一部分形式不合法时返回 [`IsoError::InvalidFormat`]；
    /// 日期不存在（含年份 0 和 1582 年改历空档）时返回
    /// [`IsoError::InvalidDate`]；时刻字段越界时返回 [`IsoError::InvalidTime`]。
    /// 本方法不接受时区偏移、`Z` 后缀、小写 `t` 或空格分隔；需要空格分隔的
    /// 实用写法时请用 [`FromStr`](std::str::FromStr)（`"…".parse::<DateTime>()`）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::{datetime::DateTime, IsoError};
    ///
    /// let date_time = DateTime::parse_iso("2024-02-29T09:05:07.008").unwrap();
    /// assert_eq!(
    ///     date_time,
    ///     DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 8).unwrap()
    /// );
    /// assert_eq!(
    ///     DateTime::parse_iso("2024-02-29T09:05:07").unwrap(),
    ///     DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 0).unwrap()
    /// );
    /// assert!(matches!(
    ///     DateTime::parse_iso("2024-02-29 09:05:07.008"),
    ///     Err(IsoError::InvalidFormat)
    /// ));
    /// assert!(matches!(
    ///     DateTime::parse_iso("1582-10-10T00:00:00.000"),
    ///     Err(IsoError::InvalidDate)
    /// ));
    /// assert!(matches!(
    ///     DateTime::parse_iso("2024-02-29T24:00:00.000"),
    ///     Err(IsoError::InvalidTime)
    /// ));
    /// ```
    pub fn parse_iso(input: &str) -> Result<Self, IsoError> {
        let (date_part, time_part) = input.split_once('T').ok_or(IsoError::InvalidFormat)?;
        let date = Date::parse_iso(date_part)?;
        let time = Time::parse_iso(time_part)?;
        Ok(Self::new(date, time))
    }

    /// 将合法日期时间格式化为不带时区的 ISO 8601 扩展格式。
    ///
    /// 格式为 `YYYY-MM-DDTHH:MM:SS.mmm`：日期与时刻之间使用大写 `T`，时刻固定
    /// 两位并保留三位毫秒。输出不包含时区偏移或 `Z` 后缀，不表示 UTC 或本地
    /// 时区中的绝对时刻。
    ///
    /// 常规年份按四位零填充（`0001`–`9999`）；超出四位范围的合法年份使用
    /// ISO 8601 的带符号扩展年份：负数至少四位，正数至少五位，例如 `-0001`、
    /// `+10000`。[`DateTime::parse_iso`] 可以无损解析这些输出。日期或时刻任一
    /// 字段非法（含年份 0 和 1582-10-05 至 1582-10-14）时返回对应的
    /// [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let date_time = DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 8).unwrap();
    /// assert_eq!(
    ///     date_time.format_iso().unwrap(),
    ///     "2024-02-29T09:05:07.008"
    /// );
    /// assert_eq!(
    ///     DateTime::from_ymd_hms(1582, 10, 4, 23, 59, 59)
    ///         .unwrap()
    ///         .format_iso()
    ///         .unwrap(),
    ///     "1582-10-04T23:59:59.000"
    /// );
    /// ```
    pub fn format_iso(self) -> CalendarResult<String> {
        self.check()?;
        let date = self.date.format_iso()?;
        let time = self.time.format_iso()?;
        Ok(format!("{date}T{time}"))
    }

    /// 返回日期部分的星期，规则与 [`Date::weekday`] 相同；日期或时刻非法时返回
    /// 对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// let date_time = DateTime::from_ymd_hms(2024, 1, 1, 9, 5, 7).unwrap();
    /// assert_eq!(date_time.weekday().unwrap(), Weekday::Monday);
    /// ```
    pub fn weekday(self) -> CalendarResult<Weekday> {
        self.check()?;
        self.date.weekday()
    }

    /// 返回日期部分的年内序数，规则与 [`Date::day_of_year`] 相同。
    /// 日期或时刻非法时返回对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let date_time = DateTime::from_ymd_hms(2024, 12, 31, 0, 0, 0).unwrap();
    /// assert_eq!(date_time.day_of_year().unwrap(), 366);
    /// ```
    pub fn day_of_year(self) -> CalendarResult<u16> {
        self.check()?;
        self.date.day_of_year()
    }

    /// 返回日期部分所在的 ISO 周序数，规则与 [`Date::week_of_year`] 相同。
    /// 日期或时刻非法时返回对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let date_time = DateTime::from_ymd_hms(2021, 1, 1, 0, 0, 0).unwrap();
    /// assert_eq!(date_time.week_of_year().unwrap(), 53);
    /// ```
    pub fn week_of_year(self) -> CalendarResult<u8> {
        self.check()?;
        self.date.week_of_year()
    }

    /// 给日期部分加上 `days` 个真实日历日，时刻保持不变；负数表示向前减。
    ///
    /// 日期严格按历史上施行的儒略历/格里高利历换算，因此 1582-10-04 加 1 天
    /// 是 1582-10-15，钟表读数仍为原来的时刻。输入非法、结果落入年份 0 或超出
    /// 日期可表示范围时返回对应的 [`CalendarError`]。更详细的日期规则见
    /// [`Date::add_days`]。
    pub fn add_days(self, days: i64) -> CalendarResult<Self> {
        self.map_date(|date| date.add_days(days))
    }

    /// 给日期部分加上 `weeks` 周（7 个真实日历日），时刻保持不变；负数表示
    /// 向前减。日期规则与 [`Date::add_weeks`] 相同。
    pub fn add_weeks(self, weeks: i64) -> CalendarResult<Self> {
        self.map_date(|date| date.add_weeks(weeks))
    }

    /// 给日期部分加上 `months` 个月，时刻保持不变；负数表示向前减。
    ///
    /// 按年月字段滚动，目标月没有当前日号时取目标月最后一个合法日期（1582 年
    /// 10 月的被跳过日号回退到 31 日）。规则与 [`Date::add_months`] 相同。
    pub fn add_months(self, months: i32) -> CalendarResult<Self> {
        self.map_date(|date| date.add_months(months))
    }

    /// 给日期部分加上 `years` 年，时刻保持不变；负数表示向前减。
    ///
    /// 目标年份没有对应日期时取该月最后一天（例如闰年 2 月 29 日加到平年变为
    /// 2 月 28 日）。规则与 [`Date::add_years`] 相同。
    pub fn add_years(self, years: i32) -> CalendarResult<Self> {
        self.map_date(|date| date.add_years(years))
    }

    /// 沿时间线加上 `hours` 小时，负数表示向前减。
    ///
    /// 跨过午夜会自动进退位日期，日期按混合历的真实连续日数移动；跨过 1582 年
    /// 改历空档时会直接到 1582-10-15。输入非法、结果超出范围或落入年份 0 时
    /// 返回对应的 [`CalendarError`]。
    pub fn add_hours(self, hours: i64) -> CalendarResult<Self> {
        self.add_millis_i128(i128::from(hours) * MILLIS_PER_HOUR, "DateTime::add_hours")
    }

    /// 沿时间线加上 `minutes` 分钟，负数表示向前减；跨过午夜时自动进退位日期。
    ///
    /// 其余约定与 [`DateTime::add_hours`] 相同。
    pub fn add_minutes(self, minutes: i64) -> CalendarResult<Self> {
        self.add_millis_i128(
            i128::from(minutes) * MILLIS_PER_MINUTE,
            "DateTime::add_minutes",
        )
    }

    /// 沿时间线加上 `seconds` 秒，负数表示向前减；跨过午夜时自动进退位日期。
    ///
    /// 其余约定与 [`DateTime::add_hours`] 相同。
    pub fn add_seconds(self, seconds: i64) -> CalendarResult<Self> {
        self.add_millis_i128(
            i128::from(seconds) * MILLIS_PER_SECOND,
            "DateTime::add_seconds",
        )
    }

    /// 沿时间线加上 `millis` 毫秒，负数表示向前减；跨过午夜时自动进退位日期。
    ///
    /// 其余约定与 [`DateTime::add_hours`] 相同。
    pub fn add_millis(self, millis: i64) -> CalendarResult<Self> {
        self.add_millis_i128(i128::from(millis), "DateTime::add_millis")
    }

    /// 计算从当前日期时间到 `other` 的精确毫秒差，即 `other - self`。
    ///
    /// 返回正数表示 `other` 更晚，负数表示更早，同一日期时间返回 `0`。差值
    /// 同时考虑日期按混合历的真实连续天数和时钟时间，不受改历空档影响；任一
    /// 日期时间非法时返回对应的 [`CalendarError`]。
    ///
    /// 整个 `i32` 年份范围内可跨越约 1.3 × 10²⁰ 毫秒，超过 `i64` 的上限，
    /// 因此返回 [`i128`]。如果只需要完整秒、分钟、小时或整天，可使用
    /// [`DateTime::seconds_until`] 等单位方法。
    pub fn millis_until(self, other: Self) -> CalendarResult<i128> {
        self.check()?;
        other.check()?;
        let days_millis = i128::from(self.date.days_until(other.date)?)
            .checked_mul(MILLIS_PER_DAY)
            .ok_or(CalendarError::Overflow {
                operation: "DateTime::millis_until",
            })?;
        let time_millis =
            i128::from(other.time.millis_of_day()?) - i128::from(self.time.millis_of_day()?);
        days_millis
            .checked_add(time_millis)
            .ok_or(CalendarError::Overflow {
                operation: "DateTime::millis_until",
            })
    }

    /// 计算从当前日期时间到 `other` 的完整秒差。
    ///
    /// 先按 [`DateTime::millis_until`] 求精确毫秒差，再除以 1,000 并向零截断。
    /// 正数表示 `other` 更晚，负数表示更早；不足一秒的余数被丢弃，例如
    /// `1,999` 毫秒的正差返回 `1`，反向的 `-1,999` 毫秒返回 `-1`。任一日期
    /// 时间非法时返回对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let start = DateTime::from_ymd_hms(2024, 1, 1, 9, 30, 0).unwrap();
    /// let end = DateTime::from_ymd_hms_millis(2024, 1, 1, 10, 0, 1, 999).unwrap();
    /// assert_eq!(start.seconds_until(end), Ok(1_801));
    /// assert_eq!(end.seconds_until(start), Ok(-1_801));
    /// ```
    pub fn seconds_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / MILLIS_PER_SECOND)
    }

    /// 计算从当前日期时间到 `other` 的完整分钟差。
    ///
    /// 先按 [`DateTime::millis_until`] 求精确毫秒差，再除以 60,000 并向零截断。
    /// 正负号规则与 [`DateTime::seconds_until`] 相同，不足一分钟的余数被丢弃。
    /// 任一日期时间非法时返回对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let start = DateTime::from_ymd_hms(2024, 2, 28, 23, 30, 0).unwrap();
    /// let end = DateTime::from_ymd_hms(2024, 2, 29, 0, 30, 59).unwrap();
    /// assert_eq!(start.minutes_until(end), Ok(60));
    /// assert_eq!(end.minutes_until(start), Ok(-60));
    /// ```
    pub fn minutes_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / MILLIS_PER_MINUTE)
    }

    /// 计算从当前日期时间到 `other` 的完整小时差。
    ///
    /// 先按 [`DateTime::millis_until`] 求精确毫秒差，再除以 3,600,000 并向零
    /// 截断。正负号规则与 [`DateTime::seconds_until`] 相同，不足一小时的余数
    /// 被丢弃。任一日期时间非法时返回对应的 [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let start = DateTime::from_ymd_hms(2024, 1, 1, 23, 30, 0).unwrap();
    /// let end = DateTime::from_ymd_hms_millis(2024, 1, 2, 2, 29, 59, 999).unwrap();
    /// assert_eq!(start.hours_until(end), Ok(2));
    /// assert_eq!(end.hours_until(start), Ok(-2));
    /// ```
    pub fn hours_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / MILLIS_PER_HOUR)
    }

    /// 计算从当前日期时间到 `other` 的完整 24 小时天数。
    ///
    /// 先按 [`DateTime::millis_until`] 求精确毫秒差，再除以 86,400,000 并向零
    /// 截断。正负号规则与 [`DateTime::seconds_until`] 相同，不足一天的余数被
    /// 丢弃。这里按实际经过的 24 小时计数，不等同于日期字段差
    /// [`Date::days_until`]；需要两个日期相差的日历日数时请使用
    /// `self.date().days_until(other.date())`（返回 `CalendarResult<i64>`）。任一日期时间非法时返回对应的
    /// [`CalendarError`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let start = DateTime::from_ymd_hms(2024, 1, 1, 12, 0, 0).unwrap();
    /// let almost_two_days =
    ///     DateTime::from_ymd_hms_millis(2024, 1, 3, 11, 59, 59, 999).unwrap();
    /// let exactly_two_days = DateTime::from_ymd_hms(2024, 1, 3, 12, 0, 0).unwrap();
    /// assert_eq!(start.whole_days_until(almost_two_days), Ok(1));
    /// assert_eq!(start.whole_days_until(exactly_two_days), Ok(2));
    /// ```
    pub fn whole_days_until(self, other: Self) -> CalendarResult<i128> {
        Ok(self.millis_until(other)? / MILLIS_PER_DAY)
    }

    /// 从 Unix 时间戳（自 1970-01-01 00:00:00 UTC 起的秒数）构造日期时间。
    ///
    /// 返回值的日期、时刻字段是 **UTC 民用时间**，而非当前系统时区或任何本地
    /// 时区的时间。Unix 时间戳表示绝对时刻，同一时刻在所有时区的 Unix 时间戳
    /// 都相同；本方法不读取系统时区，也不做夏令时换算。
    ///
    /// 日期按 [`Date`] 的混合历规则还原：1582-10-15 及以后使用格里高利历，
    /// 1582-10-04 及以前使用儒略历，改历跳过的日期不会出现。负的 `seconds`
    /// 表示 1970 年之前。时间戳超出可表示年份范围时返回
    /// [`CalendarError::Overflow`]，对应年份 0 时返回 [`CalendarError::InvalidYear`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// assert_eq!(
    ///     DateTime::from_unix_seconds(0),
    ///     Ok(DateTime::from_ymd_hms(1970, 1, 1, 0, 0, 0).unwrap())
    /// );
    /// assert_eq!(
    ///     DateTime::from_unix_seconds(1_767_225_600),
    ///     Ok(DateTime::from_ymd_hms(2026, 1, 1, 0, 0, 0).unwrap())
    /// );
    /// assert_eq!(
    ///     DateTime::from_unix_seconds(-1),
    ///     Ok(DateTime::from_ymd_hms(1969, 12, 31, 23, 59, 59).unwrap())
    /// );
    /// ```
    pub fn from_unix_seconds(seconds: i64) -> CalendarResult<Self> {
        let millis =
            i128::from(seconds)
                .checked_mul(MILLIS_PER_SECOND)
                .ok_or(CalendarError::Overflow {
                    operation: "DateTime::from_unix_seconds",
                })?;
        Self::from_unix_millis_i128(millis, "DateTime::from_unix_seconds")
    }

    /// 从 Unix 时间戳（自 1970-01-01 00:00:00 UTC 起的毫秒数）构造日期时间。
    ///
    /// 字段同样按 UTC 解释；负数表示 1970 年之前，并使用欧几里得除余处理跨日。
    /// 例如 `-1` 对应 1969-12-31 23:59:59.999。日期规则及非法输入返回错误的
    /// 约定与 [`DateTime::from_unix_seconds`] 相同。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// assert_eq!(
    ///     DateTime::from_unix_millis(-1),
    ///     Ok(DateTime::from_ymd_hms_millis(1969, 12, 31, 23, 59, 59, 999).unwrap())
    /// );
    /// assert_eq!(
    ///     DateTime::from_unix_millis(1_767_225_600_000),
    ///     Ok(DateTime::from_ymd_hms(2026, 1, 1, 0, 0, 0).unwrap())
    /// );
    /// ```
    pub fn from_unix_millis(millis: i64) -> CalendarResult<Self> {
        Self::from_unix_millis_i128(i128::from(millis), "DateTime::from_unix_millis")
    }

    /// 把当前日期时间按 UTC 解释，返回自 1970-01-01 00:00:00 UTC 起的整秒数。
    ///
    /// 同一时刻在所有时区的 Unix 时间戳相同；本方法不读取系统本地时区，也不做
    /// 夏令时换算。字段带毫秒时向负无穷方向取整：例如
    /// `1969-12-31 23:59:59.999` 返回 `-1`，`1970-01-01 00:00:00.999` 返回 `0`。
    /// 任一日期或时刻非法（含年份 0）时返回对应的 [`CalendarError`]；合法的
    /// `i32` 年份范围内，秒数总能由 `i64` 容纳。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let epoch = DateTime::from_ymd_hms(1970, 1, 1, 0, 0, 0).unwrap();
    /// assert_eq!(epoch.unix_seconds(), Ok(0));
    /// let before_epoch =
    ///     DateTime::from_ymd_hms_millis(1969, 12, 31, 23, 59, 59, 999).unwrap();
    /// assert_eq!(before_epoch.unix_seconds(), Ok(-1));
    /// ```
    pub fn unix_seconds(self) -> CalendarResult<i64> {
        let millis = self.unix_millis_i128("DateTime::unix_seconds")?;
        i64::try_from(millis.div_euclid(MILLIS_PER_SECOND)).map_err(|_| CalendarError::Overflow {
            operation: "DateTime::unix_seconds",
        })
    }

    /// 把当前日期时间按 UTC 解释，返回自 1970-01-01 00:00:00 UTC 起的毫秒数。
    ///
    /// UTC 解释和时区约定与 [`DateTime::unix_seconds`] 相同。任一日期或时刻
    /// 非法时返回对应的 [`CalendarError`]；合法日期对应的时间戳若超出 `i64`
    /// 范围也返回 [`CalendarError::Overflow`]。
    /// `unix_seconds` 的 `i64` 可覆盖完整 `i32` 年份范围，但 `unix_millis` 的
    /// `i64` 只覆盖该范围的中间部分；需要全范围毫秒差时可使用
    /// [`DateTime::millis_until`]（返回 `i128`）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::datetime::DateTime;
    ///
    /// let epoch = DateTime::from_ymd_hms(1970, 1, 1, 0, 0, 0).unwrap();
    /// assert_eq!(epoch.unix_millis(), Ok(0));
    /// let one_millis_after =
    ///     DateTime::from_ymd_hms_millis(1970, 1, 1, 0, 0, 0, 1).unwrap();
    /// assert_eq!(one_millis_after.unix_millis(), Ok(1));
    /// ```
    pub fn unix_millis(self) -> CalendarResult<i64> {
        let millis = self.unix_millis_i128("DateTime::unix_millis")?;
        i64::try_from(millis).map_err(|_| CalendarError::Overflow {
            operation: "DateTime::unix_millis",
        })
    }

    /// 校验日期和时刻，日期优先：年份 0 返回 [`CalendarError::InvalidYear`]，
    /// 其他非法日期返回 [`CalendarError::InvalidDate`]，非法时刻返回
    /// [`CalendarError::InvalidTime`]。
    fn check(self) -> CalendarResult<()> {
        if self.date.year == 0 {
            return Err(CalendarError::InvalidYear { year: 0 });
        }
        if !self.date.is_valid() {
            return Err(CalendarError::InvalidDate {
                year: self.date.year,
                month: self.date.month,
                day: self.date.day,
            });
        }
        if !self.time.is_valid() {
            return Err(CalendarError::InvalidTime {
                hour: self.time.hour,
                minute: self.time.minute,
                second: self.time.second,
                millisecond: self.time.millisecond,
            });
        }
        Ok(())
    }

    /// 把自 Unix epoch 起的带符号毫秒数还原为按 UTC 解释的日期时间。
    fn from_unix_millis_i128(millis: i128, operation: &'static str) -> CalendarResult<Self> {
        let days = i64::try_from(millis.div_euclid(MILLIS_PER_DAY))
            .map_err(|_| CalendarError::Overflow { operation })?;
        let millis_of_day = millis.rem_euclid(MILLIS_PER_DAY) as u32;
        let (year, month, day) = match civil::civil_from_days(days) {
            Some(value) => value,
            None => {
                if days > civil::days_from_civil(-1, 12, 31)
                    && days < civil::days_from_civil(1, 1, 1)
                {
                    return Err(CalendarError::InvalidYear { year: 0 });
                }
                return Err(CalendarError::Overflow { operation });
            }
        };
        let time = Time::from_millis_of_day(millis_of_day)?;
        Ok(Self::new(Date::new(year, month, day), time))
    }

    /// 把当前日期时间按 UTC 解释，换算成自 Unix epoch 起的带符号毫秒数。
    fn unix_millis_i128(self, operation: &'static str) -> CalendarResult<i128> {
        self.check()?;
        let days = civil::days_from_civil(
            self.date.year,
            u32::from(self.date.month),
            u32::from(self.date.day),
        );
        let days_millis = i128::from(days)
            .checked_mul(MILLIS_PER_DAY)
            .ok_or(CalendarError::Overflow { operation })?;
        days_millis
            .checked_add(i128::from(self.time.millis_of_day()?))
            .ok_or(CalendarError::Overflow { operation })
    }

    /// 校验当前日期时间后，仅替换日期部分并将结果重新包装回 `DateTime`。
    fn map_date(self, change: impl FnOnce(Date) -> CalendarResult<Date>) -> CalendarResult<Self> {
        self.check()?;
        let date = change(self.date)?;
        Ok(Self::new(date, self.time))
    }

    /// 把带符号的毫秒增量加到时间线坐标上，用欧几里得除余求日期进位和时刻。
    fn add_millis_i128(self, delta_millis: i128, operation: &'static str) -> CalendarResult<Self> {
        self.check()?;
        let day_millis = i128::from(self.time.millis_of_day()?);
        let total_millis = day_millis
            .checked_add(delta_millis)
            .ok_or(CalendarError::Overflow { operation })?;
        let day_offset = i64::try_from(total_millis.div_euclid(MILLIS_PER_DAY))
            .map_err(|_| CalendarError::Overflow { operation })?;
        let time_millis = total_millis.rem_euclid(MILLIS_PER_DAY) as u32;
        let date = self.date.add_days(day_offset)?;
        let time = Time::from_millis_of_day(time_millis)?;
        Ok(Self::new(date, time))
    }
}

/// 以 ISO 8601 扩展格式输出日期时间（`YYYY-MM-DDTHH:MM:SS.mmm`，与
/// [`DateTime::format_iso`] 一致）。
///
/// 合法值的输出与 [`DateTime::format_iso`] 一致；非法值不校验，按日期与时刻
/// 字段原样输出。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::datetime::DateTime;
///
/// let date_time = DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 8).unwrap();
/// assert_eq!(date_time.to_string(), "2024-02-29T09:05:07.008");
/// ```
impl Display for DateTime {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}T{}", self.date, self.time)
    }
}

/// 以实用写法解析日期时间字符串：[`DateTime::parse_iso`] 的超集。
///
/// 与 [`DateTime::parse_iso`] 的唯一区别是分隔符：本实现额外接受单个半角
/// 空格（`2024-12-27 10:30:00`），日期与时刻的格式、校验规则和错误语义完全
/// 相同（时刻可省略毫秒）。仍然拒绝小写 `t`、双空格以及时区偏移。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::datetime::DateTime;
///
/// assert_eq!(
///     "2024-02-29 09:05:07".parse::<DateTime>().unwrap(),
///     DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 0).unwrap()
/// );
/// assert_eq!(
///     "2024-02-29 09:05:07.008".parse::<DateTime>().unwrap(),
///     DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 8).unwrap()
/// );
/// assert!("2024-02-29t09:05:07".parse::<DateTime>().is_err());
/// ```
impl FromStr for DateTime {
    type Err = IsoError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let separator = input.find(['T', ' ']).ok_or(IsoError::InvalidFormat)?;
        let (date_part, time_part) = input.split_at(separator);
        let date = Date::parse_iso(date_part)?;
        let time = Time::parse_iso(&time_part[1..])?;
        Ok(Self::new(date, time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 星期、年内序数与 ISO 周序数委托给日期部分；非法日期返回对应错误。
    #[test]
    fn test_date_attribute_delegates() {
        let date_time = DateTime::from_ymd_hms(2024, 1, 1, 9, 5, 7).unwrap();
        assert_eq!(date_time.weekday(), Ok(Weekday::Monday));
        assert_eq!(date_time.day_of_year(), Ok(1));
        assert_eq!(date_time.week_of_year(), Ok(1));

        let new_year = DateTime::from_ymd_hms(2021, 1, 1, 0, 0, 0).unwrap();
        assert_eq!(new_year.weekday(), Ok(Weekday::Friday));
        assert_eq!(new_year.week_of_year(), Ok(53));

        let leap_day = DateTime::from_ymd_hms(2024, 2, 29, 12, 0, 0).unwrap();
        assert_eq!(leap_day.day_of_year(), Ok(60));
        assert_eq!(leap_day.weekday(), Ok(Weekday::Thursday));

        // 非法日期构造出的 DateTime 同样返回错误
        let invalid = DateTime {
            date: Date::new(1582, 10, 10),
            time: Time::from_hms(0, 0, 0).unwrap(),
        };
        let expected = CalendarError::InvalidDate {
            year: 1582,
            month: 10,
            day: 10,
        };
        assert!(matches!(invalid.weekday(), Err(error) if error == expected));
        assert!(matches!(invalid.day_of_year(), Err(error) if error == expected));
        assert!(matches!(invalid.week_of_year(), Err(error) if error == expected));
    }

    /// Display 输出 ISO 8601 日期时间，与 format_iso 一致。
    #[test]
    fn test_display() {
        let date_time = DateTime::from_ymd_hms_millis(2024, 2, 29, 9, 5, 7, 8).unwrap();
        assert_eq!(date_time.to_string(), "2024-02-29T09:05:07.008");
        assert_eq!(date_time.to_string(), date_time.format_iso().unwrap());
        let boundary = DateTime::from_ymd_hms(1582, 10, 4, 23, 59, 59).unwrap();
        assert_eq!(boundary.to_string(), "1582-10-04T23:59:59.000");
    }

    fn at(
        year: i32,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
        millisecond: u16,
    ) -> DateTime {
        DateTime::new(
            Date { year, month, day },
            Time {
                hour,
                minute,
                second,
                millisecond,
            },
        )
    }

    /// `new` 原样保存日期和时刻但不校验；`date`、`time` 访问器返回原始组成
    /// 部分，因此可以通过 `new` 构造出 `is_valid` 为 `false` 的值。
    #[test]
    fn test_new_and_accessors() {
        let date = Date {
            year: 2024,
            month: 2,
            day: 29,
        };
        let time = Time::from_hms_millis(23, 59, 59, 999).unwrap();
        let date_time = DateTime::new(date, time);

        assert_eq!(date_time.date(), date);
        assert_eq!(date_time.time(), time);
        assert!(date_time.is_valid());

        let skipped = DateTime::new(
            Date {
                year: 1582,
                month: 10,
                day: 10,
            },
            time,
        );
        assert_eq!(
            skipped.date(),
            Date {
                year: 1582,
                month: 10,
                day: 10
            }
        );
        assert!(!skipped.is_valid());
    }

    /// `is_valid` 同时校验年月日与时分秒毫秒：覆盖合法闰日和日末边界，以及
    /// 年份 0、改历空档、不存在的 2 月 29 日和各个时刻越界字段。
    #[test]
    fn test_is_valid() {
        assert!(at(2024, 2, 29, 23, 59, 59, 999).is_valid());
        assert!(at(1582, 10, 4, 0, 0, 0, 0).is_valid());
        assert!(at(1582, 10, 15, 0, 0, 0, 0).is_valid());

        assert!(!at(2023, 2, 29, 0, 0, 0, 0).is_valid());
        assert!(!at(1582, 10, 10, 0, 0, 0, 0).is_valid());
        assert!(!at(0, 1, 1, 0, 0, 0, 0).is_valid());
        assert!(!at(2024, 1, 1, 24, 0, 0, 0).is_valid());
        assert!(!at(2024, 1, 1, 0, 60, 0, 0).is_valid());
        assert!(!at(2024, 1, 1, 0, 0, 60, 0).is_valid());
        assert!(!at(2024, 1, 1, 0, 0, 0, 1_000).is_valid());
    }

    /// `parse_iso` 解析 `YYYY-MM-DDTHH:MM:SS.mmm` 与省略毫秒的
    /// `YYYY-MM-DDTHH:MM:SS`：覆盖闰日、改历两侧、年月日及时分秒毫秒补零、
    /// 带符号扩展年份和 `i32` 年份极值；带毫秒的合法输入与 `format_iso` 的
    /// 输出互为往返。
    #[test]
    fn test_parse_iso() {
        for (input, expected) in [
            ("2024-02-29T09:05:07.008", at(2024, 2, 29, 9, 5, 7, 8)),
            ("1582-10-04T23:59:59.999", at(1582, 10, 4, 23, 59, 59, 999)),
            ("1582-10-15T00:00:00.000", at(1582, 10, 15, 0, 0, 0, 0)),
            ("0001-01-01T00:00:00.000", at(1, 1, 1, 0, 0, 0, 0)),
            ("+10000-01-02T03:04:05.006", at(10_000, 1, 2, 3, 4, 5, 6)),
            ("-0001-12-31T23:59:59.000", at(-1, 12, 31, 23, 59, 59, 0)),
            (
                "+2147483647-12-31T23:59:59.999",
                at(i32::MAX, 12, 31, 23, 59, 59, 999),
            ),
            (
                "-2147483648-01-01T00:00:00.000",
                at(i32::MIN, 1, 1, 0, 0, 0, 0),
            ),
        ] {
            assert_eq!(DateTime::parse_iso(input).unwrap(), expected);
            assert_eq!(expected.format_iso().unwrap(), input);
        }

        // 省略毫秒的 T 分隔写法可以解析；format_iso 输出恒带 `.000`，不参与往返
        assert_eq!(
            DateTime::parse_iso("2024-02-29T09:05:07").unwrap(),
            at(2024, 2, 29, 9, 5, 7, 0)
        );
    }

    /// `parse_iso` 的格式错误：缺少大写 `T`、分隔符错误、日期或时刻不是
    /// 固定宽度 ASCII 数字、毫秒不是恰好三位、带时区后缀、含空白或小写 `t`，
    /// 都返回 `IsoError::InvalidFormat`。
    #[test]
    fn test_parse_iso_invalid_format() {
        for input in [
            "",
            "2024-02-29",
            "T09:05:07.008",
            "2024-02-29T",
            "2024-02-29t09:05:07.008",
            "2024-02-29 09:05:07.008",
            "2024-2-29T09:05:07.008",
            "2024-02-29T9:05:07.008",
            "2024-02-29T09:05:07.12",
            "2024-02-29T09:05:07.",
            "2024-02-29T09:05:07.008Z",
            "2024-02-29T09:05:07.008+08:00",
            "2024-02-29T09:05:07.008T00:00:00.000",
            "2024-02-29T09:05:07.008 ",
            " 2024-02-29T09:05:07.008",
            "+10000-01-02T03:04:05.00",
            "10000-01-02T03:04:05.006",
        ] {
            assert!(
                matches!(DateTime::parse_iso(input), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
    }

    /// `FromStr` 是 `parse_iso` 的超集：另接受单个半角空格分隔，仍拒绝小写
    /// `t`、双空格和时区后缀；日期、时刻校验与错误语义与 `parse_iso` 一致。
    #[test]
    fn test_from_str() {
        assert_eq!(
            "2024-02-29 09:05:07.008".parse::<DateTime>(),
            Ok(at(2024, 2, 29, 9, 5, 7, 8))
        );
        assert_eq!(
            "2024-02-29T09:05:07.008".parse::<DateTime>(),
            Ok(at(2024, 2, 29, 9, 5, 7, 8))
        );
        assert_eq!(
            "2024-02-29 09:05:07".parse::<DateTime>(),
            Ok(at(2024, 2, 29, 9, 5, 7, 0))
        );
        assert_eq!(
            "2024-02-29T09:05:07".parse::<DateTime>(),
            Ok(at(2024, 2, 29, 9, 5, 7, 0))
        );
        for input in [
            "2024-02-29t09:05:07.008",
            "2024-02-29  09:05:07.008",
            "2024-02-29 09:05",
            "2024-02-29 09:05:07.008Z",
            "2024-02-2909:05:07.008",
        ] {
            assert!(
                matches!(input.parse::<DateTime>(), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
        assert!(matches!(
            "1582-10-10 00:00:00.000".parse::<DateTime>(),
            Err(IsoError::InvalidDate)
        ));
        assert!(matches!(
            "2024-02-29 24:00:00.000".parse::<DateTime>(),
            Err(IsoError::InvalidTime)
        ));
    }

    /// `parse_iso` 的日期错误：形式正确但年份 0、改历空档、不存在的闰日或
    /// 月日越界时返回 `IsoError::InvalidDate`，即使时刻部分合法。
    #[test]
    fn test_parse_iso_invalid_date() {
        for input in [
            "0000-01-01T00:00:00.000",
            "-0000-01-01T00:00:00.000",
            "1582-10-05T00:00:00.000",
            "1582-10-14T23:59:59.999",
            "2023-02-29T00:00:00.000",
            "2024-04-31T00:00:00.000",
            "-0001-02-29T00:00:00.000",
        ] {
            assert!(
                matches!(DateTime::parse_iso(input), Err(IsoError::InvalidDate)),
                "input: {input:?}"
            );
        }
    }

    /// `parse_iso` 的时刻错误：日期和日期时间格式都正确，但小时 24、分钟或秒
    /// 60（闰秒）以及各字段取最大值时返回 `IsoError::InvalidTime`。
    #[test]
    fn test_parse_iso_invalid_time() {
        for input in [
            "2024-02-29T24:00:00.000",
            "2024-02-29T00:60:00.000",
            "2024-02-29T00:00:60.000",
            "2024-02-29T99:99:99.999",
        ] {
            assert!(
                matches!(DateTime::parse_iso(input), Err(IsoError::InvalidTime)),
                "input: {input:?}"
            );
        }
    }

    /// `format_iso` 输出 `YYYY-MM-DDTHH:MM:SS.mmm`：覆盖闰日、时分秒毫秒补零、
    /// 改历两侧、日末边界以及四位范围外的扩展年份；毫秒为 0 时保留 `.000`，
    /// 输出可被 `parse_iso` 无损解析。
    #[test]
    fn test_format_iso() {
        assert_eq!(
            at(2024, 2, 29, 9, 5, 7, 8).format_iso().unwrap(),
            "2024-02-29T09:05:07.008"
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 999).format_iso().unwrap(),
            "1582-10-04T23:59:59.999"
        );
        assert_eq!(
            at(1582, 10, 15, 0, 0, 0, 0).format_iso().unwrap(),
            "1582-10-15T00:00:00.000"
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).format_iso().unwrap(),
            "2024-01-01T00:00:00.000"
        );
        assert_eq!(
            at(10_000, 1, 2, 3, 4, 5, 6).format_iso().unwrap(),
            "+10000-01-02T03:04:05.006"
        );
        assert_eq!(
            at(-1, 12, 31, 23, 59, 59, 0).format_iso().unwrap(),
            "-0001-12-31T23:59:59.000"
        );
        assert_eq!(
            at(i32::MAX, 12, 31, 23, 59, 59, 999).format_iso().unwrap(),
            "+2147483647-12-31T23:59:59.999"
        );
        assert_eq!(
            at(i32::MIN, 1, 1, 0, 0, 0, 0).format_iso().unwrap(),
            "-2147483648-01-01T00:00:00.000"
        );
    }

    /// `format_iso` 仅在日期和时刻都合法时返回字符串：改历空档、年份 0、
    /// 非法日期和任一非法时刻都返回对应错误。
    #[test]
    fn test_format_iso_invalid() {
        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).format_iso(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(0, 1, 1, 0, 0, 0, 0).format_iso(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            at(2023, 2, 29, 0, 0, 0, 0).format_iso(),
            Err(CalendarError::InvalidDate {
                year: 2023,
                month: 2,
                day: 29
            })
        );
        assert_eq!(
            at(2024, 1, 1, 24, 0, 0, 0).format_iso(),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert_eq!(
            at(2024, 1, 1, 0, 60, 0, 0).format_iso(),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 60,
                second: 0,
                millisecond: 0
            })
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 60, 0).format_iso(),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 60,
                millisecond: 0
            })
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 1_000).format_iso(),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 1_000
            })
        );
    }

    /// `try_new` 仅在日期和时刻都合法时成功；日期非法或时刻非法都返回对应错误。
    #[test]
    fn test_try_new() {
        let date = Date {
            year: 2024,
            month: 1,
            day: 1,
        };
        let time = Time::from_hms_millis(12, 30, 45, 500).unwrap();
        assert_eq!(
            DateTime::try_new(date, time),
            Ok(at(2024, 1, 1, 12, 30, 45, 500))
        );
        assert_eq!(
            DateTime::try_new(
                Date {
                    year: 1582,
                    month: 10,
                    day: 10
                },
                time
            ),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            DateTime::try_new(
                date,
                Time {
                    hour: 24,
                    minute: 0,
                    second: 0,
                    millisecond: 0
                }
            ),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
    }

    /// 派生排序先比较日期再比较时刻：依次覆盖日末到次日元日、毫秒与秒/分/时
    /// 的进位边界、闰日到 3 月 1 日，以及改历前后的合法日期。
    #[test]
    fn test_datetime_ordering() {
        let ordered = [
            at(1582, 10, 4, 23, 59, 59, 999),
            at(1582, 10, 15, 0, 0, 0, 0),
            at(2023, 12, 31, 23, 59, 59, 999),
            at(2024, 1, 1, 0, 0, 0, 0),
            at(2024, 1, 1, 0, 0, 0, 1),
            at(2024, 1, 1, 0, 0, 1, 0),
            at(2024, 1, 1, 0, 1, 0, 0),
            at(2024, 1, 1, 1, 0, 0, 0),
            at(2024, 2, 29, 23, 59, 59, 999),
            at(2024, 3, 1, 0, 0, 0, 0),
        ];
        assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(at(2024, 1, 1, 12, 30, 0, 0), at(2024, 1, 1, 12, 30, 0, 0));
        assert_ne!(at(2024, 1, 1, 12, 30, 0, 0), at(2024, 1, 1, 12, 30, 0, 1));
    }

    /// `from_ymd` 生成当天零点；合法历日（含闰日）成功，不存在的日期、改历
    /// 空档返回 `InvalidDate`，年份 0 返回 `InvalidYear`。
    #[test]
    fn test_from_ymd() {
        assert_eq!(
            DateTime::from_ymd(2024, 2, 29),
            Ok(at(2024, 2, 29, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_ymd(1582, 10, 4),
            Ok(at(1582, 10, 4, 0, 0, 0, 0))
        );
        assert_eq!(DateTime::from_ymd(1, 1, 1), Ok(at(1, 1, 1, 0, 0, 0, 0)));
        assert_eq!(
            DateTime::from_ymd(2023, 2, 29),
            Err(CalendarError::InvalidDate {
                year: 2023,
                month: 2,
                day: 29
            })
        );
        assert_eq!(
            DateTime::from_ymd(1582, 10, 5),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 5
            })
        );
        assert_eq!(
            DateTime::from_ymd(1582, 10, 14),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 14
            })
        );
        assert_eq!(
            DateTime::from_ymd(2024, 13, 1),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 13,
                day: 1
            })
        );
        assert_eq!(
            DateTime::from_ymd(0, 1, 1),
            Err(CalendarError::InvalidYear { year: 0 })
        );
    }

    /// `from_ymd_hms` 把毫秒固定为 0，并同时拒绝非法日期与越界的时、分、秒。
    #[test]
    fn test_from_ymd_hms() {
        assert_eq!(
            DateTime::from_ymd_hms(2024, 2, 29, 12, 34, 56),
            Ok(at(2024, 2, 29, 12, 34, 56, 0))
        );
        assert_eq!(
            DateTime::from_ymd_hms(1582, 10, 10, 0, 0, 0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            DateTime::from_ymd_hms(2024, 1, 1, 24, 0, 0),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert_eq!(
            DateTime::from_ymd_hms(2024, 1, 1, 0, 60, 0),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 60,
                second: 0,
                millisecond: 0
            })
        );
        assert_eq!(
            DateTime::from_ymd_hms(2024, 1, 1, 0, 0, 60),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 60,
                millisecond: 0
            })
        );
    }

    /// `from_ymd_hms_millis` 完整保留毫秒并覆盖日末边界；日期非法或毫秒越界时
    /// 返回对应错误。
    #[test]
    fn test_from_ymd_hms_millis() {
        assert_eq!(
            DateTime::from_ymd_hms_millis(1582, 10, 15, 23, 59, 59, 999),
            Ok(at(1582, 10, 15, 23, 59, 59, 999))
        );
        assert_eq!(
            DateTime::from_ymd_hms_millis(1582, 10, 4, 0, 0, 0, 0),
            Ok(at(1582, 10, 4, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_ymd_hms_millis(2024, 1, 1, 0, 0, 0, 1_000),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 1_000
            })
        );
        assert_eq!(
            DateTime::from_ymd_hms_millis(1582, 10, 10, 0, 0, 0, 0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            DateTime::from_ymd_hms_millis(0, 1, 1, 0, 0, 0, 0),
            Err(CalendarError::InvalidYear { year: 0 })
        );
    }

    /// `add_days` 保留时刻，按真实连续天数移动：跨改历一天到 10-15，跨闰日
    /// 正常进位/退位；非法源值返回对应错误，年份 0 目标和可表示范围溢出也返回错误。
    #[test]
    fn test_add_days_preserves_time_and_skips_reform_gap() {
        let before = at(1582, 10, 4, 23, 59, 59, 999);
        assert_eq!(before.add_days(1), Ok(at(1582, 10, 15, 23, 59, 59, 999)));
        assert_eq!(before.add_days(0), Ok(before));
        assert_eq!(at(1582, 10, 15, 23, 59, 59, 999).add_days(-1), Ok(before));

        let leap = at(2024, 2, 28, 23, 30, 0, 250);
        assert_eq!(leap.add_days(1), Ok(at(2024, 2, 29, 23, 30, 0, 250)));
        assert_eq!(leap.add_days(2), Ok(at(2024, 3, 1, 23, 30, 0, 250)));

        assert_eq!(
            at(1582, 10, 10, 12, 0, 0, 0).add_days(0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(2024, 1, 1, 24, 0, 0, 0).add_days(0),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert!(matches!(
            at(i32::MAX, 12, 31, 12, 0, 0, 0).add_days(1),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(matches!(
            at(i32::MIN, 1, 1, 0, 0, 0, 0).add_days(-1),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_weeks` 按 7 个真实日历日移动并保留时刻；跨改历的 10-04 加一周为
    /// 10-21，反向可还原；非法源值返回对应错误，周数乘法溢出返回溢出错误。
    #[test]
    fn test_add_weeks_preserves_time_across_reform() {
        let before = at(1582, 10, 4, 8, 15, 30, 500);
        let after = at(1582, 10, 21, 8, 15, 30, 500);
        assert_eq!(before.add_weeks(1), Ok(after));
        assert_eq!(after.add_weeks(-1), Ok(before));
        assert_eq!(
            at(1582, 10, 10, 8, 15, 30, 500).add_weeks(0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert!(matches!(
            at(2024, 1, 1, 0, 0, 0, 0).add_weeks(i64::MAX),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_months` 保留时刻并在目标月没有对应日号时回退到月末，包含闰年、
    /// 1582 年 10 月的特殊月末；非法源值、年份 0 目标和溢出返回对应错误。
    #[test]
    fn test_add_months_preserves_time_and_clamps_day() {
        assert_eq!(
            at(2024, 1, 31, 12, 34, 56, 789).add_months(1),
            Ok(at(2024, 2, 29, 12, 34, 56, 789))
        );
        assert_eq!(
            at(2023, 1, 31, 12, 34, 56, 789).add_months(1),
            Ok(at(2023, 2, 28, 12, 34, 56, 789))
        );
        assert_eq!(
            at(2024, 3, 31, 12, 34, 56, 789).add_months(-1),
            Ok(at(2024, 2, 29, 12, 34, 56, 789))
        );
        assert_eq!(
            at(1582, 9, 10, 6, 7, 8, 9).add_months(1),
            Ok(at(1582, 10, 31, 6, 7, 8, 9))
        );
        assert_eq!(
            at(1582, 10, 31, 6, 7, 8, 9).add_months(1),
            Ok(at(1582, 11, 30, 6, 7, 8, 9))
        );

        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).add_months(0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(1, 1, 31, 0, 0, 0, 0).add_months(-1),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert!(matches!(
            at(i32::MAX, 12, 1, 0, 0, 0, 0).add_months(1),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_years` 保留时刻，闰日落到平年时取 2 月 28 日，并遵循改历前后的
    /// 闰年规则；非法源值、年份 0 目标和溢出返回对应错误。
    #[test]
    fn test_add_years_preserves_time_and_clamps_leap_day() {
        let leap_day = at(2024, 2, 29, 12, 0, 0, 1);
        assert_eq!(leap_day.add_years(1), Ok(at(2025, 2, 28, 12, 0, 0, 1)));
        assert_eq!(leap_day.add_years(4), Ok(at(2028, 2, 29, 12, 0, 0, 1)));
        assert_eq!(
            at(1583, 10, 10, 6, 30, 0, 500).add_years(-1),
            Ok(at(1582, 10, 31, 6, 30, 0, 500))
        );
        assert_eq!(
            at(1581, 10, 15, 6, 30, 0, 500).add_years(1),
            Ok(at(1582, 10, 15, 6, 30, 0, 500))
        );
        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).add_years(0),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(1, 1, 1, 0, 0, 0, 0).add_years(-1),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert!(matches!(
            at(i32::MAX, 1, 1, 0, 0, 0, 0).add_years(1),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_hours` 跨午夜时自动进退位日期，覆盖跨年、闰日、负增量与 1582 年
    /// 改历跳日；0 小时保持不变，非法源值和结果溢出返回对应错误。
    #[test]
    fn test_add_hours_rolls_over_date() {
        assert_eq!(
            at(2023, 12, 31, 23, 30, 0, 0).add_hours(1),
            Ok(at(2024, 1, 1, 0, 30, 0, 0))
        );
        assert_eq!(
            at(2024, 2, 28, 23, 0, 0, 0).add_hours(1),
            Ok(at(2024, 2, 29, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 30, 0, 0).add_hours(-1),
            Ok(at(2023, 12, 31, 23, 30, 0, 0))
        );
        assert_eq!(
            at(1582, 10, 4, 23, 30, 0, 0).add_hours(1),
            Ok(at(1582, 10, 15, 0, 30, 0, 0))
        );
        assert_eq!(
            at(1582, 10, 15, 0, 30, 0, 0).add_hours(-1),
            Ok(at(1582, 10, 4, 23, 30, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 5, 0, 0, 0).add_hours(24),
            Ok(at(2024, 1, 2, 5, 0, 0, 0))
        );
        let date_time = at(2024, 1, 1, 5, 0, 0, 0);
        assert_eq!(date_time.add_hours(0), Ok(date_time));

        assert_eq!(
            at(2024, 1, 1, 24, 0, 0, 0).add_hours(1),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).add_hours(1),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert!(matches!(
            date_time.add_hours(i64::MAX),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(matches!(
            date_time.add_hours(i64::MIN),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_minutes` 按分钟进位日期：覆盖分钟溢出到次日、负分钟借位到前一日、
    /// 整日分钟数、改历跳日以及非法输入。
    #[test]
    fn test_add_minutes() {
        assert_eq!(
            at(2024, 2, 28, 23, 59, 59, 999).add_minutes(1),
            Ok(at(2024, 2, 29, 0, 0, 59, 999))
        );
        assert_eq!(
            at(2024, 2, 28, 23, 59, 0, 0).add_minutes(1),
            Ok(at(2024, 2, 29, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).add_minutes(-1),
            Ok(at(2023, 12, 31, 23, 59, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).add_minutes(1_440),
            Ok(at(2024, 1, 2, 0, 0, 0, 0))
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 0, 0).add_minutes(1),
            Ok(at(1582, 10, 15, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 60, 0, 0).add_minutes(1),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 60,
                second: 0,
                millisecond: 0
            })
        );
        assert!(matches!(
            at(2024, 1, 1, 0, 0, 0, 0).add_minutes(i64::MAX),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_seconds` 按秒进位日期：覆盖闰日午夜前 1 秒、负秒借位、整日秒数、
    /// 改历跳日以及非法输入。
    #[test]
    fn test_add_seconds() {
        assert_eq!(
            at(2024, 2, 28, 23, 59, 59, 0).add_seconds(1),
            Ok(at(2024, 2, 29, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).add_seconds(-1),
            Ok(at(2023, 12, 31, 23, 59, 59, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).add_seconds(86_400),
            Ok(at(2024, 1, 2, 0, 0, 0, 0))
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 0).add_seconds(1),
            Ok(at(1582, 10, 15, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 60, 0).add_seconds(1),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 60,
                millisecond: 0
            })
        );
        assert!(matches!(
            at(2024, 1, 1, 0, 0, 0, 0).add_seconds(i64::MIN),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `add_millis` 覆盖 1 毫秒的午夜进位、零点向前借位、改历跳日前后相接，
    /// 以及负增量跨整天；i64 全范围的毫秒仍可落入 i32 年份，故极值可以成功，
    /// 而日期本身位于可表示范围边界时再走 1 毫秒返回溢出错误。
    #[test]
    fn test_add_millis() {
        assert_eq!(
            at(2024, 1, 1, 23, 59, 59, 999).add_millis(1),
            Ok(at(2024, 1, 2, 0, 0, 0, 0))
        );
        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 0).add_millis(-1),
            Ok(at(2023, 12, 31, 23, 59, 59, 999))
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 999).add_millis(1),
            Ok(at(1582, 10, 15, 0, 0, 0, 0))
        );
        assert_eq!(
            at(1582, 10, 15, 0, 0, 0, 0).add_millis(-1),
            Ok(at(1582, 10, 4, 23, 59, 59, 999))
        );
        assert_eq!(
            at(2024, 1, 2, 0, 0, 0, 0).add_millis(-86_400_000),
            Ok(at(2024, 1, 1, 0, 0, 0, 0))
        );

        assert_eq!(
            at(2024, 1, 1, 0, 0, 0, 1_000).add_millis(1),
            Err(CalendarError::InvalidTime {
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 1_000
            })
        );
        let date_time = at(2024, 1, 1, 0, 0, 0, 0);
        assert!(date_time.add_millis(i64::MAX).is_ok());
        assert!(date_time.add_millis(i64::MIN).is_ok());
        assert!(matches!(
            at(i32::MAX, 12, 31, 23, 59, 59, 999).add_millis(1),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(matches!(
            at(i32::MIN, 1, 1, 0, 0, 0, 0).add_millis(-1),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `millis_until` 返回 `other - self` 的带符号毫秒差：覆盖同日、跨午夜、
    /// 闰年与平年、改历跳日、非法输入，并确认全 i32 年份范围的结果超过 i64
    /// 上限且正反向互为相反数。
    #[test]
    fn test_millis_until() {
        let start = at(2024, 1, 1, 9, 30, 0, 0);
        let end = at(2024, 1, 1, 10, 0, 0, 250);
        assert_eq!(start.millis_until(start), Ok(0));
        assert_eq!(start.millis_until(end), Ok(1_800_250));
        assert_eq!(end.millis_until(start), Ok(-1_800_250));

        assert_eq!(
            at(2024, 2, 28, 23, 59, 59, 999).millis_until(at(2024, 2, 29, 0, 0, 0, 0)),
            Ok(1)
        );
        assert_eq!(
            at(2023, 2, 28, 0, 0, 0, 0).millis_until(at(2023, 3, 1, 0, 0, 0, 0)),
            Ok(86_400_000)
        );
        assert_eq!(
            at(2024, 2, 28, 0, 0, 0, 0).millis_until(at(2024, 3, 1, 0, 0, 0, 0)),
            Ok(172_800_000)
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 999).millis_until(at(1582, 10, 15, 0, 0, 0, 0)),
            Ok(1)
        );
        assert_eq!(
            at(1582, 10, 4, 0, 0, 0, 0).millis_until(at(1582, 10, 15, 0, 0, 0, 0)),
            Ok(86_400_000)
        );

        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).millis_until(end),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            start.millis_until(at(2024, 1, 1, 24, 0, 0, 0)),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );

        let first = at(i32::MIN, 1, 1, 0, 0, 0, 0);
        let last = at(i32::MAX, 12, 31, 23, 59, 59, 999);
        let total = first.millis_until(last).unwrap();
        assert!(total > i128::from(i64::MAX));
        assert_eq!(last.millis_until(first), Ok(-total));

        for delta in [-86_400_001_i64, -1, 0, 1, 86_400_000] {
            let moved = start.add_millis(delta).unwrap();
            assert_eq!(start.millis_until(moved), Ok(i128::from(delta)));
        }
    }

    /// `seconds_until` 返回向零截断的完整秒差：1,999 毫秒的正反向分别为
    /// 1 与 -1，不足一秒的差为 0；并覆盖跨午夜、改历跳日和全范围差值。
    #[test]
    fn test_seconds_until() {
        let start = at(2024, 1, 1, 9, 30, 0, 0);
        let end = at(2024, 1, 1, 10, 0, 1, 999);
        assert_eq!(start.seconds_until(end), Ok(1_801));
        assert_eq!(end.seconds_until(start), Ok(-1_801));
        assert_eq!(start.seconds_until(start), Ok(0));
        assert_eq!(start.seconds_until(at(2024, 1, 1, 9, 30, 0, 999)), Ok(0));
        assert_eq!(at(2024, 1, 1, 9, 30, 0, 999).seconds_until(start), Ok(0));
        assert_eq!(start.seconds_until(at(2024, 1, 1, 9, 29, 58, 1)), Ok(-1));
        assert_eq!(
            at(2024, 2, 28, 23, 59, 59, 999).seconds_until(at(2024, 2, 29, 0, 0, 1, 999)),
            Ok(2)
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 999).seconds_until(at(1582, 10, 15, 0, 0, 1, 999)),
            Ok(2)
        );
        let first = at(i32::MIN, 1, 1, 0, 0, 0, 0);
        let last = at(i32::MAX, 12, 31, 23, 59, 59, 999);
        assert_eq!(
            first.seconds_until(last),
            Ok(first.millis_until(last).unwrap() / MILLIS_PER_SECOND)
        );
    }

    /// `minutes_until` 按 60,000 毫秒换算并向零截断：差 119,999 毫秒只算
    /// 1 分钟，负差 -60,999 毫秒为 -1；闰日跨午夜与改历跳日均按真实经过时间。
    #[test]
    fn test_minutes_until() {
        let start = at(2024, 2, 28, 23, 30, 0, 0);
        assert_eq!(start.minutes_until(at(2024, 2, 29, 0, 30, 59, 999)), Ok(60));
        assert_eq!(
            at(2024, 2, 29, 0, 30, 59, 999).minutes_until(start),
            Ok(-60)
        );
        assert_eq!(start.minutes_until(at(2024, 2, 28, 23, 31, 59, 999)), Ok(1));
        assert_eq!(start.minutes_until(at(2024, 2, 28, 23, 30, 59, 999)), Ok(0));
        assert_eq!(start.minutes_until(at(2024, 2, 28, 23, 28, 59, 1)), Ok(-1));
        assert_eq!(
            at(1582, 10, 4, 0, 0, 0, 0).minutes_until(at(1582, 10, 15, 0, 0, 0, 0)),
            Ok(1_440)
        );
    }

    /// `hours_until` 按 3,600,000 毫秒换算并向零截断：差 2 小时 59 分
    /// 59 秒 999 毫秒只算 2 小时，反向为 -2 小时；跨午夜正好 3 小时为 3。
    #[test]
    fn test_hours_until() {
        let start = at(2024, 1, 1, 23, 30, 0, 0);
        let end = at(2024, 1, 2, 2, 29, 59, 999);
        assert_eq!(start.hours_until(end), Ok(2));
        assert_eq!(end.hours_until(start), Ok(-2));
        assert_eq!(start.hours_until(at(2024, 1, 2, 2, 30, 0, 0)), Ok(3));
        assert_eq!(at(2024, 1, 2, 2, 30, 0, 0).hours_until(start), Ok(-3));
    }

    /// `whole_days_until` 只计算完整的 24 小时：差 1 天 23 时 59 分
    /// 59 秒 999 毫秒为 1 天，正好两天为 2；跨午夜不足一天为 0，改历时
    /// 10-04 到 10-15 的真实一天为 1，与日期字段差一致。
    #[test]
    fn test_whole_days_until() {
        let start = at(2024, 1, 1, 12, 0, 0, 0);
        let almost_two_days = at(2024, 1, 3, 11, 59, 59, 999);
        let two_days = at(2024, 1, 3, 12, 0, 0, 0);
        assert_eq!(start.whole_days_until(almost_two_days), Ok(1));
        assert_eq!(almost_two_days.whole_days_until(start), Ok(-1));
        assert_eq!(start.whole_days_until(two_days), Ok(2));
        assert_eq!(two_days.whole_days_until(start), Ok(-2));
        assert_eq!(
            at(2024, 1, 1, 23, 59, 59, 999).whole_days_until(at(2024, 1, 2, 0, 0, 0, 0)),
            Ok(0)
        );
        assert_eq!(
            at(1582, 10, 4, 23, 59, 59, 999).whole_days_until(at(1582, 10, 15, 0, 0, 0, 0)),
            Ok(0)
        );
        assert_eq!(
            at(1582, 10, 4, 0, 0, 0, 0).whole_days_until(at(1582, 10, 15, 0, 0, 0, 0)),
            Ok(1)
        );
        let first = at(i32::MIN, 1, 1, 0, 0, 0, 0);
        let last = at(i32::MAX, 12, 31, 23, 59, 59, 999);
        assert_eq!(
            first.whole_days_until(last),
            Ok(first.millis_until(last).unwrap() / MILLIS_PER_DAY)
        );
    }

    /// 新增的四个单位差方法在当前或 `other` 任一含非法日期或非法时刻时都返回
    /// 对应错误，不会对非法日期时间给出截断后的差值。
    #[test]
    fn test_unit_until_invalid_input() {
        let methods: [fn(DateTime, DateTime) -> CalendarResult<i128>; 4] = [
            DateTime::seconds_until,
            DateTime::minutes_until,
            DateTime::hours_until,
            DateTime::whole_days_until,
        ];
        let valid = at(2024, 1, 1, 0, 0, 0, 0);
        let invalid_date = at(1582, 10, 10, 0, 0, 0, 0);
        let invalid_time = at(2024, 1, 1, 24, 0, 0, 0);
        for until in methods {
            assert!(matches!(
                until(invalid_date, valid),
                Err(CalendarError::InvalidDate { .. })
            ));
            assert!(matches!(
                until(valid, invalid_date),
                Err(CalendarError::InvalidDate { .. })
            ));
            assert!(matches!(
                until(invalid_time, valid),
                Err(CalendarError::InvalidTime { .. })
            ));
            assert!(matches!(
                until(valid, invalid_time),
                Err(CalendarError::InvalidTime { .. })
            ));
        }
    }

    /// `from_unix_seconds` 按 UTC 民用时间还原 Unix 秒：覆盖 epoch、正负时间戳、
    /// 1582 年改历前后连续的两天；年份 0 和超出 i32 年份范围的输入返回对应错误。
    #[test]
    fn test_from_unix_seconds() {
        assert_eq!(
            DateTime::from_unix_seconds(0),
            Ok(at(1970, 1, 1, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_seconds(1_767_225_600),
            Ok(at(2026, 1, 1, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_seconds(-1),
            Ok(at(1969, 12, 31, 23, 59, 59, 0))
        );
        assert_eq!(
            DateTime::from_unix_seconds(-12_219_379_200),
            Ok(at(1582, 10, 4, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_seconds(-12_219_292_800),
            Ok(at(1582, 10, 15, 0, 0, 0, 0))
        );

        let first_day_of_year_one = crate::calendar::civil::days_from_civil(1, 1, 1);
        let year_zero_seconds = (first_day_of_year_one - 1) * 86_400;
        assert_eq!(
            DateTime::from_unix_seconds(year_zero_seconds),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert!(matches!(
            DateTime::from_unix_seconds(i64::MIN),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(matches!(
            DateTime::from_unix_seconds(i64::MAX),
            Err(CalendarError::Overflow { .. })
        ));
    }

    /// `from_unix_millis` 保留毫秒并正确处理 1970 年前的负时间戳：`-1` 是
    /// 1969-12-31 23:59:59.999；同时验证跨日、改历边界、年份 0 以及 i64 极值往返。
    #[test]
    fn test_from_unix_millis() {
        assert_eq!(
            DateTime::from_unix_millis(0),
            Ok(at(1970, 1, 1, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_millis(-1),
            Ok(at(1969, 12, 31, 23, 59, 59, 999))
        );
        assert_eq!(
            DateTime::from_unix_millis(999),
            Ok(at(1970, 1, 1, 0, 0, 0, 999))
        );
        assert_eq!(
            DateTime::from_unix_millis(86_400_000),
            Ok(at(1970, 1, 2, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_millis(-86_400_000),
            Ok(at(1969, 12, 31, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_millis(-12_219_379_200_000),
            Ok(at(1582, 10, 4, 0, 0, 0, 0))
        );
        assert_eq!(
            DateTime::from_unix_millis(-12_219_292_800_000),
            Ok(at(1582, 10, 15, 0, 0, 0, 0))
        );

        let first_day_of_year_one = crate::calendar::civil::days_from_civil(1, 1, 1);
        let year_zero_millis = (first_day_of_year_one - 1) * 86_400_000;
        assert_eq!(
            DateTime::from_unix_millis(year_zero_millis),
            Err(CalendarError::InvalidYear { year: 0 })
        );

        let max = DateTime::from_unix_millis(i64::MAX).unwrap();
        assert_eq!(max.unix_millis(), Ok(i64::MAX));
        let min = DateTime::from_unix_millis(i64::MIN).unwrap();
        assert_eq!(min.unix_millis(), Ok(i64::MIN));
    }

    /// `unix_seconds` 把字段按 UTC 解释：覆盖 epoch、正负值、毫秒向负无穷取整、
    /// 1582 年改历边界和非法输入；全 i32 年内合法值的秒数都能放入 i64。
    #[test]
    fn test_unix_seconds() {
        assert_eq!(at(1970, 1, 1, 0, 0, 0, 0).unix_seconds(), Ok(0));
        assert_eq!(at(2026, 1, 1, 0, 0, 0, 0).unix_seconds(), Ok(1_767_225_600));
        assert_eq!(at(1969, 12, 31, 23, 59, 59, 0).unix_seconds(), Ok(-1));
        assert_eq!(at(1969, 12, 31, 23, 59, 59, 999).unix_seconds(), Ok(-1));
        assert_eq!(at(1970, 1, 1, 0, 0, 0, 999).unix_seconds(), Ok(0));
        assert_eq!(
            at(1582, 10, 4, 0, 0, 0, 0).unix_seconds(),
            Ok(-12_219_379_200)
        );
        assert_eq!(
            at(1582, 10, 15, 0, 0, 0, 0).unix_seconds(),
            Ok(-12_219_292_800)
        );

        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).unix_seconds(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(0, 1, 1, 0, 0, 0, 0).unix_seconds(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            at(2024, 1, 1, 24, 0, 0, 0).unix_seconds(),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert!(at(i32::MIN, 1, 1, 0, 0, 0, 0).unix_seconds().is_ok());
        assert!(at(i32::MAX, 12, 31, 23, 59, 59, 0).unix_seconds().is_ok());
    }

    /// `unix_millis` 返回带符号的 Unix 毫秒数：覆盖 epoch、1970 年前一天末、
    /// 改历边界、非法输入，以及合法日期超出 i64 毫秒范围时返回对应错误。
    #[test]
    fn test_unix_millis() {
        assert_eq!(at(1970, 1, 1, 0, 0, 0, 0).unix_millis(), Ok(0));
        assert_eq!(at(1970, 1, 1, 0, 0, 0, 1).unix_millis(), Ok(1));
        assert_eq!(
            at(2026, 1, 1, 0, 0, 0, 0).unix_millis(),
            Ok(1_767_225_600_000)
        );
        assert_eq!(at(1969, 12, 31, 23, 59, 59, 999).unix_millis(), Ok(-1));
        assert_eq!(
            at(1582, 10, 4, 0, 0, 0, 0).unix_millis(),
            Ok(-12_219_379_200_000)
        );
        assert_eq!(
            at(1582, 10, 15, 0, 0, 0, 0).unix_millis(),
            Ok(-12_219_292_800_000)
        );

        assert_eq!(
            at(1582, 10, 10, 0, 0, 0, 0).unix_millis(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10
            })
        );
        assert_eq!(
            at(0, 1, 1, 0, 0, 0, 0).unix_millis(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            at(2024, 1, 1, 24, 0, 0, 0).unix_millis(),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0
            })
        );
        assert!(matches!(
            at(i32::MIN, 1, 1, 0, 0, 0, 0).unix_millis(),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(matches!(
            at(i32::MAX, 12, 31, 23, 59, 59, 999).unix_millis(),
            Err(CalendarError::Overflow { .. })
        ));
    }
}

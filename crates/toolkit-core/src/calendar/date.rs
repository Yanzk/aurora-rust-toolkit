//! 通用公历日期模块。
//!
//! 本模块的 [`Date`] 按历史上实际施行的历法解释年月日：1582-10-15 及以后
//! 使用格里高利历，1582-10-04 及以前使用儒略历，1582-10-05 至 1582-10-14
//! 是改历时被跳过的日期，不合法；年份 0 也不是合法年份。可用
//! [`Date::try_new`] 构造经过校验的日期，或用 [`Date::is_valid`] 判断已有日期
//! 是否合法；也支持日期加减、日期比较、天数差计算、星期 [`Weekday`]、年内
//! 序数与 ISO 周序数查询，并实现 [`Display`]（与 ISO 8601 格式一致）。
//! 加减方法在输入非法、结果超出 `Date` 可表示范围或结果年份为 0 时返回
//! [`CalendarError`]；日期校验、格式化与星期、序数查询同样通过 [`CalendarResult`]
//! 返回错误。
//! [`Date`] 按 `year`、`month`、`day` 的字典序实现比较。
//! [`Date::parse_iso`] 与 [`Date::format_iso`] 使用统一的 ISO 8601 扩展格式，
//! 解析错误为 [`IsoError`]，格式化失败返回 [`CalendarError`]。

use super::error::{CalendarError, CalendarResult};
use crate::calendar::civil;
use crate::calendar::iso::{self, IsoError};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// 公历日期（1582 年改历前按儒略历，之后按格里高利历）。
///
/// 字段均为 `pub`，可以自由构造；[`Date::new`] 不校验字段，[`Date::try_new`]
/// 则只在日期合法时返回 `Ok`，不合法时返回 [`CalendarError`]。1582-10-05 至
/// 1582-10-14 是改历被跳过的日期，年份 0 也不是合法年份，两者都不属于合法日期。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::date::Date;
///
/// let date = Date { year: 2024, month: 2, day: 10 };
/// assert_eq!((date.year, date.month, date.day), (2024, 2, 10));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    /// 年份（公历；1582-10-15 之前为儒略历年份），不能为 0
    pub year: i32,
    /// 月份，取值 1–12
    pub month: u8,
    /// 日期，取值 1–31（具体上限取决于年份和月份，1582 年 10 月没有 5–14 日）
    pub day: u8,
}

impl Date {
    /// 直接用年、月、日构造日期，不进行合法性校验。
    ///
    /// 等价于 `Date { year, month, day }`，允许构造出非法日期。若需要保证结果
    /// 合法，请使用 [`Date::try_new`]，或在构造后调用 [`Date::is_valid`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Date;
    ///
    /// let date = Date::new(2024, 2, 29);
    /// assert_eq!((date.year, date.month, date.day), (2024, 2, 29));
    /// assert!(date.is_valid());
    /// ```
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// 校验当前日期；年份 0 返回 [`CalendarError::InvalidYear`]，其他非法日期
    /// 返回 [`CalendarError::InvalidDate`]。
    fn check(self) -> CalendarResult<()> {
        if self.year == 0 {
            return Err(CalendarError::InvalidYear { year: 0 });
        }
        if !self.is_valid() {
            return Err(CalendarError::InvalidDate {
                year: self.year,
                month: self.month,
                day: self.day,
            });
        }
        Ok(())
    }

    /// 校验年、月、日并构造日期；日期不合法时返回 [`CalendarError`]。
    ///
    /// 年份 0、非法月份或日号，以及 1582-10-05 至 1582-10-14 的改历空档都会
    /// 使校验失败：年份 0 返回 [`CalendarError::InvalidYear`]，其余情况返回
    /// [`CalendarError::InvalidDate`]。1582-10-04 及以前按儒略历、1582-10-15
    /// 及以后按格里高利历的闰年规则判断。
    pub fn try_new(year: i32, month: u8, day: u8) -> CalendarResult<Self> {
        let date = Self::new(year, month, day);
        date.check()?;
        Ok(date)
    }

    /// 解析不带时区的 ISO 8601 扩展格式日期字符串。
    ///
    /// 年份可以写为四位 ASCII 数字（`0000`–`9999`），也可以写为 `+` 或 `-`
    /// 后跟至少四位 ASCII 数字的扩展形式，例如 `+2024`、`-0001`、`+10000`；
    /// 月份和日期必须各为两位 ASCII 数字，字段之间用 `-` 分隔。字符串不符合
    /// 上述形式，或年份超出 [`Date`] 可表示的 `i32` 范围时返回
    /// [`IsoError::InvalidFormat`]。
    ///
    /// 形式正确但年月日不合法时返回 [`IsoError::InvalidDate`]，包括年份 0、
    /// 月日越界、不存在的闰日及 1582-10-05 至 1582-10-14 的改历空档。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::{date::Date, IsoError};
    ///
    /// let date = Date::parse_iso("2024-02-29").unwrap();
    /// assert_eq!(date, Date::new(2024, 2, 29));
    /// assert_eq!(
    ///     Date::parse_iso("+10000-01-02"),
    ///     Ok(Date::new(10_000, 1, 2))
    /// );
    /// assert!(matches!(
    ///     Date::parse_iso("2024/02/29"),
    ///     Err(IsoError::InvalidFormat)
    /// ));
    /// assert!(matches!(
    ///     Date::parse_iso("1582-10-10"),
    ///     Err(IsoError::InvalidDate)
    /// ));
    /// ```
    pub fn parse_iso(input: &str) -> Result<Self, IsoError> {
        let (year, month, day) = iso::parse_date(input)?;
        let date = Self { year, month, day };
        if date.is_valid() {
            Ok(date)
        } else {
            Err(IsoError::InvalidDate)
        }
    }

    /// 将合法日期格式化为不带时区的 ISO 8601 扩展格式。
    ///
    /// 年份在 `0001`–`9999` 时输出四位无符号年份，例如 `2024-02-29`；其他
    /// 合法年份输出带符号的扩展年份，负数至少四位、正数至少五位，例如
    /// `-0001-12-31`、`+10000-01-02`。月份和日期始终为两位 ASCII 数字。
    /// [`Date::parse_iso`] 可以无损解析这些输出。
    ///
    /// 日期非法（含年份 0 和 1582-10-05 至 1582-10-14）时返回 [`CalendarError`]：
    /// 年份 0 返回 [`CalendarError::InvalidYear`]，其余非法日期返回
    /// [`CalendarError::InvalidDate`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::{date::Date, CalendarError};
    ///
    /// assert_eq!(
    ///     Date::new(2024, 2, 29).format_iso().unwrap(),
    ///     "2024-02-29"
    /// );
    /// assert_eq!(
    ///     Date::new(-1, 12, 31).format_iso().unwrap(),
    ///     "-0001-12-31"
    /// );
    /// assert_eq!(
    ///     Date::new(0, 1, 1).format_iso(),
    ///     Err(CalendarError::InvalidYear { year: 0 })
    /// );
    /// assert_eq!(
    ///     Date::new(1582, 10, 10).format_iso(),
    ///     Err(CalendarError::InvalidDate {
    ///         year: 1582,
    ///         month: 10,
    ///         day: 10,
    ///     })
    /// );
    /// ```
    pub fn format_iso(self) -> CalendarResult<String> {
        self.check()?;
        Ok(iso::format_date(self.year, self.month, self.day))
    }

    /// 判断当前日期是否为合法的混合历日期。
    ///
    /// 年份 0、非法月份或日号，以及 1582-10-05 至 1582-10-14 的改历空档返回
    /// `false`。1582-10-04 及以前按儒略历、1582-10-15 及以后按格里高利历的
    /// 闰年规则判断。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Date;
    ///
    /// assert!(Date { year: 1582, month: 10, day: 4 }.is_valid());
    /// assert!(!Date { year: 1582, month: 10, day: 5 }.is_valid());
    /// assert!(Date { year: 1582, month: 10, day: 15 }.is_valid());
    /// assert!(!Date { year: 0, month: 1, day: 1 }.is_valid());
    /// ```
    pub fn is_valid(self) -> bool {
        civil::is_valid_solar(self.year, self.month, self.day)
    }

    /// 返回当前日期加上 `days` 个真实日历日后的日期；`days` 为负数表示向前减。
    ///
    /// 日期按历史上实际施行的儒略历/格里高利历换算，因此 1582-10-04 的下一天
    /// 是 1582-10-15。输入日期不合法（含 1582-10-05 至 1582-10-14）或结果
    /// 超出可表示范围、落入 0 年时返回 [`CalendarError`]：输入非法返回
    /// [`CalendarError::InvalidDate`] 或 [`CalendarError::InvalidYear`]，结果年份
    /// 为 0 返回 [`CalendarError::InvalidYear`]，其余计算溢出返回
    /// [`CalendarError::Overflow`]。
    pub fn add_days(self, days: i64) -> CalendarResult<Self> {
        // 输入日期本身必须合法，否则无法进行天数换算
        self.check()?;
        // 先把当前日期转换为自 1970-01-01 起的天数坐标
        let off_set = civil::days_from_civil(self.year, self.month as u32, self.day as u32);
        let days = off_set.checked_add(days).ok_or(CalendarError::Overflow {
            operation: "Date::add_days",
        })?;

        // 再把天数坐标还原为公历日期；还原失败时区分年份 0 与超出 i32 范围
        let (year, month, day) = match civil::civil_from_days(days) {
            Some(date) => date,
            None => {
                // -1 年 12 月 31 日之后到 1 年元旦之前的天数坐标都属于非法的
                // 年份 0；其余还原失败视为溢出
                let year_zero_start = civil::days_from_civil(-1, 12, 31);
                let year_zero_end = civil::days_from_civil(1, 1, 1);
                if days > year_zero_start && days < year_zero_end {
                    return Err(CalendarError::InvalidYear { year: 0 });
                }
                return Err(CalendarError::Overflow {
                    operation: "Date::add_days",
                });
            }
        };
        Ok(Self { year, month, day })
    }

    /// 返回当前日期加上 `weeks` 周（7 个真实日历日）后的日期；`weeks` 为负数
    /// 表示向前减。
    ///
    /// 与 [`Date::add_days`] 一样按历史上实际施行的历法换算；输入日期不合法、
    /// 结果落入 0 年或超出可表示范围时返回 [`CalendarError`]。`weeks * 7` 溢出
    /// 返回 [`CalendarError::Overflow`]，其余错误与 [`Date::add_days`] 相同。
    pub fn add_weeks(self, weeks: i64) -> CalendarResult<Self> {
        // 一周固定按 7 天换算；先检测乘法溢出，再委托给 add_days
        let days = weeks.checked_mul(7).ok_or(CalendarError::Overflow {
            operation: "Date::add_weeks",
        })?;
        self.add_days(days)
    }

    /// 返回当前日期加上 `months` 个月后的日期；`months` 为负数表示向前减。
    ///
    /// 月份按年月的先后顺序移动，不按实际天数累加。当月没有对应日期时，按
    /// 目标月份的最后一天处理；1582 年 10 月被跳过的 5–14 日同样按此规则
    /// 回退到该月最后一个合法日期（31 日）。输入日期非法返回
    /// [`CalendarError::InvalidDate`] 或 [`CalendarError::InvalidYear`]，目标年份
    /// 为 0 返回 [`CalendarError::InvalidYear`]，年份计算溢出返回
    /// [`CalendarError::Overflow`]。
    pub fn add_months(self, months: i32) -> CalendarResult<Self> {
        self.check()?;

        // 转成“从 0 开始”的月份索引再计算，逻辑更清晰
        let zero_based = i64::from(self.month) - 1 + i64::from(months);

        // 默认除法不支持负数，这里使用欧几里得除法
        let year_add = zero_based.div_euclid(12);
        let year = i64::from(self.year)
            .checked_add(year_add)
            .ok_or(CalendarError::Overflow {
                operation: "Date::add_months",
            })?;
        let year = i32::try_from(year).map_err(|_| CalendarError::Overflow {
            operation: "Date::add_months",
        })?;
        if year == 0 {
            return Err(CalendarError::InvalidYear { year: 0 });
        }

        // 默认取余不支持负数，取余也使用欧几里得余数
        let month = zero_based.rem_euclid(12) as u8 + 1;

        // 目标月份没有当前日期时，截断到目标月份的最后一天（例如 1 月 31 日
        // 加 1 个月，平年得到 2 月 28 日，闰年得到 2 月 29 日）；1582 年 10 月
        // 被跳过的 5–14 日也会回退到该月最后一个合法日期。1582 年 10 月因改历
        // 只有 21 天，不能直接用 days_in_solar_month 作为日号上限。
        let day = civil::clamp_day_to_solar_month(year, month, self.day);

        Ok(Self { year, month, day })
    }

    /// 返回当前日期加上 `years` 年后的日期；`years` 为负数表示向前减。
    ///
    /// 目标年份没有对应日期时（例如 2 月 29 日加到平年），按目标月份的最后一天处理。
    /// 1582 年 10 月被跳过的日号同样回退到该月最后一个合法日期（31 日）。
    /// 输入日期非法返回 [`CalendarError::InvalidDate`] 或
    /// [`CalendarError::InvalidYear`]，目标年份为 0 返回
    /// [`CalendarError::InvalidYear`]，年份计算溢出返回 [`CalendarError::Overflow`]。
    pub fn add_years(self, years: i32) -> CalendarResult<Self> {
        self.check()?;
        let year = self
            .year
            .checked_add(years)
            .ok_or(CalendarError::Overflow {
                operation: "Date::add_years",
            })?;
        if year == 0 {
            return Err(CalendarError::InvalidYear { year: 0 });
        }
        // 目标年份的闰年规则可能改变 2 月天数；跨过 1582 年改历时 10 月还会
        // 出现被跳过的 5–14 日，两种情形统一用目标月份的有效日期上限处理。
        let day = civil::clamp_day_to_solar_month(year, self.month, self.day);

        Ok(Self {
            year,
            month: self.month,
            day,
        })
    }

    /// 计算从当前日期到 `other` 的天数差，即 `other - self`。
    ///
    /// 返回值正数表示 `other` 在当前日期之后，负数表示在之前。
    /// 两个日期按历史上实际施行的混合历换算为连续天数后再作差；
    /// 年份 0 返回 [`CalendarError::InvalidYear`]，其他非法日期返回
    /// [`CalendarError::InvalidDate`]。
    pub fn days_until(self, other: Self) -> CalendarResult<i64> {
        self.check()?;
        other.check()?;
        // 两个日期都换算成自 1970-01-01 起的天数坐标后再作差
        let current = civil::days_from_civil(self.year, self.month as u32, self.day as u32);
        let others = civil::days_from_civil(other.year, other.month as u32, other.day as u32);
        Ok(others - current)
    }

    /// 返回当前日期的星期；日期非法时返回 [`CalendarError::InvalidDate`] 或
    /// [`CalendarError::InvalidYear`]。
    ///
    /// 星期按历史上实际施行的历法连续推算，改历不打断星期：1582-10-04
    /// （儒略历）是周四，下一天 1582-10-15（格里高利历）是周五。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::{Date, Weekday};
    /// use aurora_toolkit_core::calendar::CalendarError;
    ///
    /// assert_eq!(Date::new(1970, 1, 1).weekday(), Ok(Weekday::Thursday));
    /// assert_eq!(Date::new(2024, 1, 1).weekday(), Ok(Weekday::Monday));
    /// assert_eq!(Date::new(1582, 10, 4).weekday(), Ok(Weekday::Thursday));
    /// assert_eq!(Date::new(1582, 10, 15).weekday(), Ok(Weekday::Friday));
    /// assert!(matches!(
    ///     Date::new(1582, 10, 10).weekday(),
    ///     Err(CalendarError::InvalidDate { .. })
    /// ));
    /// ```
    pub fn weekday(self) -> CalendarResult<Weekday> {
        self.check()?;
        // 自 1970-01-01（星期四）起的天数换算为 ISO 序号（周一=1 …… 周日=7）
        let days = civil::days_from_civil(self.year, self.month as u32, self.day as u32);
        Weekday::from_index(((days + 3).rem_euclid(7)) as u8 + 1)
    }

    /// 返回当前日期在这一年中的序数：1 月 1 日为 1，平年最后一天为 365，
    /// 闰年为 366；日期非法时返回 [`CalendarError::InvalidDate`] 或
    /// [`CalendarError::InvalidYear`]。
    ///
    /// 序数按该日期所属历法的月份天数累加。1582 年改历处序数不连续：
    /// 1582-10-04（儒略历）是第 277 天，1582-10-15（格里高利历）是第 288 天，
    /// 中间被跳过的 10 个日号不占序数。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Date;
    /// use aurora_toolkit_core::calendar::CalendarError;
    ///
    /// assert_eq!(Date::new(2024, 1, 1).day_of_year(), Ok(1));
    /// assert_eq!(Date::new(2023, 12, 31).day_of_year(), Ok(365));
    /// assert_eq!(Date::new(2024, 12, 31).day_of_year(), Ok(366));
    /// assert_eq!(Date::new(1582, 10, 4).day_of_year(), Ok(277));
    /// assert_eq!(Date::new(1582, 10, 15).day_of_year(), Ok(288));
    /// assert!(matches!(
    ///     Date::new(1582, 10, 10).day_of_year(),
    ///     Err(CalendarError::InvalidDate { .. })
    /// ));
    /// ```
    pub fn day_of_year(self) -> CalendarResult<u16> {
        self.check()?;
        let mut total = 0u16;
        for month in 1..self.month {
            total += u16::from(civil::days_in_solar_month(self.year, month));
        }
        Ok(total + u16::from(self.day))
    }

    /// 按 ISO 8601 计算当前日期所在的周序数（1–53）；日期非法、或所在周的
    /// 星期四超出 `Date` 可表示范围时返回 [`CalendarError`]。
    ///
    /// ISO 8601 以周一为一周之始，包含当年第一个星期四的那一周是第 1 周。
    /// 实现上取“所在周的星期四”，按它在自己年内的序数推算周数，因此年初、
    /// 年末的日期可能归入相邻年份：2021-01-01（周五）是第 53 周，
    /// 2019-12-30（周一）是第 1 周。1582 年改历两侧同样按此规则，星期四
    /// 取真实日历日（1582-10-15 所在周的星期四是 1582-10-04）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Date;
    /// use aurora_toolkit_core::calendar::CalendarError;
    ///
    /// assert_eq!(Date::new(2021, 1, 1).week_of_year(), Ok(53));
    /// assert_eq!(Date::new(2021, 1, 4).week_of_year(), Ok(1));
    /// assert_eq!(Date::new(2016, 1, 1).week_of_year(), Ok(53));
    /// assert_eq!(Date::new(2019, 12, 30).week_of_year(), Ok(1));
    /// assert_eq!(Date::new(1582, 10, 15).week_of_year(), Ok(40));
    /// assert!(matches!(
    ///     Date::new(1582, 10, 10).week_of_year(),
    ///     Err(CalendarError::InvalidDate { .. })
    /// ));
    /// ```
    pub fn week_of_year(self) -> CalendarResult<u8> {
        // 所在周的星期四落在第几周，该日期就是第几周
        let weekday = self.weekday()?;
        let thursday = self.add_days(4 - i64::from(weekday.as_index()))?;
        let thursday_day_of_year = thursday.day_of_year()?;
        Ok(((thursday_day_of_year - 1) / 7 + 1) as u8)
    }
}

/// 星期几（ISO 8601：周一为一周之始）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::date::Weekday;
///
/// assert_eq!(Weekday::from_index(1), Ok(Weekday::Monday));
/// assert_eq!(Weekday::Sunday.as_index(), 7);
/// assert_eq!(Weekday::Saturday.as_chinese(), "周六");
/// assert!(Weekday::Sunday.is_weekend());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weekday {
    /// 周一
    Monday,
    /// 周二
    Tuesday,
    /// 周三
    Wednesday,
    /// 周四
    Thursday,
    /// 周五
    Friday,
    /// 周六
    Saturday,
    /// 周日
    Sunday,
}

impl Weekday {
    /// 按 ISO 8601 的星期序号构造：周一=1、……、周日=7；越界返回
    /// [`CalendarError::IndexOutOfRange`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    /// use aurora_toolkit_core::calendar::CalendarError;
    ///
    /// assert_eq!(Weekday::from_index(1), Ok(Weekday::Monday));
    /// assert_eq!(Weekday::from_index(7), Ok(Weekday::Sunday));
    /// assert_eq!(
    ///     Weekday::from_index(0),
    ///     Err(CalendarError::IndexOutOfRange {
    ///         index: 0,
    ///         min: 1,
    ///         max: 7,
    ///     })
    /// );
    /// assert_eq!(
    ///     Weekday::from_index(8),
    ///     Err(CalendarError::IndexOutOfRange {
    ///         index: 8,
    ///         min: 1,
    ///         max: 7,
    ///     })
    /// );
    /// ```
    pub fn from_index(index: u8) -> CalendarResult<Self> {
        match index {
            1 => Ok(Self::Monday),
            2 => Ok(Self::Tuesday),
            3 => Ok(Self::Wednesday),
            4 => Ok(Self::Thursday),
            5 => Ok(Self::Friday),
            6 => Ok(Self::Saturday),
            7 => Ok(Self::Sunday),
            _ => Err(CalendarError::IndexOutOfRange {
                index: i64::from(index),
                min: 1,
                max: 7,
            }),
        }
    }

    /// 返回 ISO 8601 的星期序号（周一=1、……、周日=7）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// assert_eq!(Weekday::Monday.as_index(), 1);
    /// assert_eq!(Weekday::Sunday.as_index(), 7);
    /// ```
    pub fn as_index(&self) -> u8 {
        match self {
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 3,
            Self::Thursday => 4,
            Self::Friday => 5,
            Self::Saturday => 6,
            Self::Sunday => 7,
        }
    }

    /// 返回星期的中文名称：“周一”……“周日”。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// assert_eq!(Weekday::Monday.as_chinese(), "周一");
    /// assert_eq!(Weekday::Sunday.as_chinese(), "周日");
    /// ```
    pub fn as_chinese(&self) -> &'static str {
        match self {
            Self::Monday => "周一",
            Self::Tuesday => "周二",
            Self::Wednesday => "周三",
            Self::Thursday => "周四",
            Self::Friday => "周五",
            Self::Saturday => "周六",
            Self::Sunday => "周日",
        }
    }

    /// 是否为周末（周六或周日）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// assert!(Weekday::Saturday.is_weekend());
    /// assert!(Weekday::Sunday.is_weekend());
    /// assert!(!Weekday::Friday.is_weekend());
    /// ```
    pub fn is_weekend(&self) -> bool {
        matches!(self, Self::Saturday | Self::Sunday)
    }

    /// 返回星期的英文简称：“Mon”……“Sun”。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// assert_eq!(Weekday::Monday.as_english_abbrev(), "Mon");
    /// assert_eq!(Weekday::Wednesday.as_english_abbrev(), "Wed");
    /// assert_eq!(Weekday::Sunday.as_english_abbrev(), "Sun");
    /// ```
    pub fn as_english_abbrev(&self) -> &'static str {
        match self {
            Self::Monday => "Mon",
            Self::Tuesday => "Tue",
            Self::Wednesday => "Wed",
            Self::Thursday => "Thu",
            Self::Friday => "Fri",
            Self::Saturday => "Sat",
            Self::Sunday => "Sun",
        }
    }

    /// 返回星期的英文全称：“Monday”……“Sunday”。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Weekday;
    ///
    /// assert_eq!(Weekday::Monday.as_english_full(), "Monday");
    /// assert_eq!(Weekday::Thursday.as_english_full(), "Thursday");
    /// assert_eq!(Weekday::Sunday.as_english_full(), "Sunday");
    /// ```
    pub fn as_english_full(&self) -> &'static str {
        match self {
            Self::Monday => "Monday",
            Self::Tuesday => "Tuesday",
            Self::Wednesday => "Wednesday",
            Self::Thursday => "Thursday",
            Self::Friday => "Friday",
            Self::Saturday => "Saturday",
            Self::Sunday => "Sunday",
        }
    }
}

/// 以中文输出星期（“周一”……“周日”，与 [`Weekday::as_chinese`] 一致）。
///
/// 英文简称与全称分别见 [`Weekday::as_english_abbrev`] 与
/// [`Weekday::as_english_full`]。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::date::Weekday;
///
/// assert_eq!(Weekday::Monday.to_string(), "周一");
/// assert_eq!(Weekday::Sunday.to_string(), "周日");
/// ```
impl Display for Weekday {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.as_chinese())
    }
}

/// 以 ISO 8601 扩展格式输出日期（`YYYY-MM-DD`，与 [`Date::format_iso`] 一致）。
///
/// 合法日期的输出与 [`Date::format_iso`] 相同，可被 [`Date::parse_iso`] 无损
/// 解析；非法日期不校验，按字段原样输出（月份、日期补零到两位），便于调试。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::date::Date;
///
/// assert_eq!(Date::new(2024, 2, 29).to_string(), "2024-02-29");
/// assert_eq!(Date::new(-1, 12, 31).to_string(), "-0001-12-31");
/// assert_eq!(Date::new(2023, 2, 30).to_string(), "2023-02-30");
/// ```
impl Display for Date {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}",
            iso::format_date(self.year, self.month, self.day)
        )
    }
}

/// 以 ISO 8601 扩展格式解析日期字符串，规则与 [`Date::parse_iso`] 完全相同。
///
/// 本实现与 [`Date::parse_iso`] 等价，提供标准的 [`FromStr`](std::str::FromStr)
/// 入口：既支持 `"...".parse::<Date>()` 的惯用写法，也便于 `T: FromStr`
/// 泛型约束（如 clap 的 `value_parser!`）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::date::Date;
///
/// assert_eq!("2024-02-29".parse::<Date>().unwrap(), Date::new(2024, 2, 29));
/// assert_eq!("-0001-12-31".parse::<Date>().unwrap(), Date::new(-1, 12, 31));
/// assert!("2024/02/29".parse::<Date>().is_err());
/// ```
impl FromStr for Date {
    type Err = IsoError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse_iso(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    /// `Date::new` 原样保存字段但不校验，非法日期也能构造；`Date::try_new`
    /// 对合法日期返回 `Ok`，对年份 0 返回 `InvalidYear`，对改历空档与不存在的
    /// 月日返回 `InvalidDate`。
    #[test]
    fn test_new_and_try_new() {
        let leap_day = Date::new(2024, 2, 29);
        assert_eq!((leap_day.year, leap_day.month, leap_day.day), (2024, 2, 29));
        assert!(leap_day.is_valid());
        assert_eq!(Date::try_new(2024, 2, 29), Ok(leap_day));

        let reform_before = Date::try_new(1582, 10, 4);
        assert_eq!(reform_before, Ok(date(1582, 10, 4)));
        assert_eq!(Date::try_new(1582, 10, 15), Ok(date(1582, 10, 15)));

        let skipped = Date::new(1582, 10, 10);
        assert_eq!((skipped.year, skipped.month, skipped.day), (1582, 10, 10));
        assert!(!skipped.is_valid());
        assert_eq!(
            Date::try_new(1582, 10, 10),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10,
            })
        );
        assert_eq!(
            Date::try_new(2023, 2, 29),
            Err(CalendarError::InvalidDate {
                year: 2023,
                month: 2,
                day: 29,
            })
        );
        assert_eq!(
            Date::try_new(0, 1, 1),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            Date::try_new(2024, 0, 1),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 0,
                day: 1,
            })
        );
        assert_eq!(
            Date::try_new(2024, 1, 32),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 1,
                day: 32,
            })
        );
    }

    /// `parse_iso` 解析 ISO 8601 扩展格式日期：覆盖闰日、混合历改历两侧、
    /// 儒略历闰年、四位年份边界、带符号扩展年份以及 `i32` 年份极值。
    #[test]
    fn test_parse_iso() {
        for (input, expected) in [
            ("2024-02-29", date(2024, 2, 29)),
            ("2023-12-31", date(2023, 12, 31)),
            ("1500-02-29", date(1500, 2, 29)),
            ("1582-10-04", date(1582, 10, 4)),
            ("1582-10-15", date(1582, 10, 15)),
            ("0001-01-01", date(1, 1, 1)),
            ("9999-12-31", date(9999, 12, 31)),
            ("+2024-02-29", date(2024, 2, 29)),
            ("-0001-12-31", date(-1, 12, 31)),
            ("+10000-01-02", date(10_000, 1, 2)),
            ("+2147483647-12-31", date(i32::MAX, 12, 31)),
            ("-2147483648-01-01", date(i32::MIN, 1, 1)),
        ] {
            assert_eq!(Date::parse_iso(input).unwrap(), expected);
        }
    }

    /// `FromStr` 与 `parse_iso` 规则相同：规范 ISO 日期成功解析，其他写法拒绝。
    #[test]
    fn test_from_str() {
        assert_eq!("2024-02-29".parse::<Date>(), Ok(date(2024, 2, 29)));
        assert_eq!("-0001-12-31".parse::<Date>(), Ok(date(-1, 12, 31)));
        assert_eq!("+10000-01-02".parse::<Date>(), Ok(date(10_000, 1, 2)));
        for input in ["", "2024/02/29", "2024-2-29", " 2024-02-29"] {
            assert!(
                matches!(input.parse::<Date>(), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
        assert!(matches!(
            "1582-10-10".parse::<Date>(),
            Err(IsoError::InvalidDate)
        ));
    }

    /// `parse_iso` 的格式错误：长度不符、无符号年份不是四位、分隔符错误、
    /// 带符号年份少于四位、年月日不是纯 ASCII 数字或年份溢出 `i32` 范围，
    /// 都返回 `IsoError::InvalidFormat`。
    #[test]
    fn test_parse_iso_invalid_format() {
        for input in [
            "",
            "2024-2-29",
            "2024-02-9",
            "2024/02/29",
            "2024-02-29-",
            "2024-02-29T00:00:00",
            "abcd-02-29",
            "2024-ab-29",
            "2024-02-ab",
            " 024-02-29",
            "+024-02-29",
            "-001-01-01",
            "2024- 2-29",
            "2024-é-29",
            "10000-01-01",
            "--2024-01-01",
            "+-2024-01-01",
            "+2147483648-01-01",
            "-2147483649-01-01",
            "2024-02-29T00:00:00.000",
        ] {
            assert!(
                matches!(Date::parse_iso(input), Err(IsoError::InvalidFormat)),
                "input: {input:?}"
            );
        }
    }

    /// `parse_iso` 的日期错误：形式正确但年份 0、月日越界、不存在的闰日或
    /// 1582 年改历空档都返回 `IsoError::InvalidDate`，包括带符号扩展年份。
    #[test]
    fn test_parse_iso_invalid_date() {
        for input in [
            "0000-01-01",
            "-0000-01-01",
            "2024-00-01",
            "2024-13-01",
            "2024-01-00",
            "2024-01-32",
            "2023-02-29",
            "2024-04-31",
            "1700-02-29",
            "1582-10-05",
            "1582-10-14",
            "-0001-02-29",
            "+10001-02-29",
        ] {
            assert!(
                matches!(Date::parse_iso(input), Err(IsoError::InvalidDate)),
                "input: {input:?}"
            );
        }
    }

    /// `format_iso` 对合法日期输出四位普通年份或带符号扩展年份，始终补零到
    /// 两位月日；输出可被 `parse_iso` 无损解析，非法日期返回具体错误。
    #[test]
    fn test_format_iso() {
        for (date, expected) in [
            (date(1, 1, 1), "0001-01-01"),
            (date(2024, 2, 29), "2024-02-29"),
            (date(1582, 10, 4), "1582-10-04"),
            (date(1582, 10, 15), "1582-10-15"),
            (date(9999, 12, 31), "9999-12-31"),
            (date(-1, 12, 31), "-0001-12-31"),
            (date(10_000, 1, 2), "+10000-01-02"),
            (date(i32::MAX, 12, 31), "+2147483647-12-31"),
            (date(i32::MIN, 1, 1), "-2147483648-01-01"),
        ] {
            let formatted = date.format_iso().unwrap();
            assert_eq!(formatted, expected);
            assert_eq!(Date::parse_iso(&formatted), Ok(date));
        }

        for (invalid, expected) in [
            (date(0, 1, 1), CalendarError::InvalidYear { year: 0 }),
            (
                date(1582, 10, 10),
                CalendarError::InvalidDate {
                    year: 1582,
                    month: 10,
                    day: 10,
                },
            ),
            (
                date(2023, 2, 29),
                CalendarError::InvalidDate {
                    year: 2023,
                    month: 2,
                    day: 29,
                },
            ),
            (
                date(2024, 13, 1),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 13,
                    day: 1,
                },
            ),
        ] {
            assert_eq!(invalid.format_iso(), Err(expected));
        }
    }

    /// `Date::parse_iso` 返回的 `IsoError` 可以通过 `?` 转成
    /// `Box<dyn std::error::Error>`，并保留统一的错误文案。
    #[test]
    fn test_parse_iso_error_question_mark() {
        fn parse() -> Result<Date, Box<dyn std::error::Error>> {
            Ok(Date::parse_iso("2024-02-29")?)
        }
        assert_eq!(parse().unwrap(), date(2024, 2, 29));
        assert_eq!(
            Date::parse_iso("1582-10-10").unwrap_err().to_string(),
            "invalid date"
        );
    }

    /// 比较语义：`Date` 按派生出的 `(year, month, day)` 字典序判断先后与相等。
    #[test]
    fn test_date_ordering() {
        assert!(date(2023, 12, 31) < date(2024, 1, 1));
        assert!(date(2024, 1, 1) < date(2024, 1, 2));
        assert!(date(2024, 1, 31) < date(2024, 2, 1));
        assert_eq!(date(2024, 1, 1), date(2024, 1, 1));
    }

    /// 日期合法性：覆盖普通日期、混合历闰年差异、1582 年改历空档、越界字段
    /// 与年份 0。
    #[test]
    fn test_is_valid() {
        assert!(date(2024, 2, 29).is_valid());
        assert!(date(2023, 2, 28).is_valid());
        assert!(!date(2023, 2, 29).is_valid());
        assert!(!date(2024, 0, 1).is_valid());
        assert!(!date(2024, 13, 1).is_valid());
        assert!(!date(2024, 1, 0).is_valid());
        assert!(!date(2024, 1, 32).is_valid());
        assert!(!date(2024, 4, 31).is_valid());

        // 1582 年及以前按儒略历，之后按格里高利历的闰年规则。
        assert!(date(1500, 2, 29).is_valid());
        assert!(date(1600, 2, 29).is_valid());
        assert!(!date(1700, 2, 29).is_valid());
        assert!(!date(1900, 2, 29).is_valid());
        assert!(date(2000, 2, 29).is_valid());

        // 1582 年 10 月 4 日和 15 日是改历空档两侧的合法边界。
        assert!(date(1582, 10, 4).is_valid());
        for day in 5..=14 {
            assert!(!date(1582, 10, day).is_valid());
        }
        assert!(date(1582, 10, 15).is_valid());
        assert!(date(1582, 10, 31).is_valid());
        assert!(!date(1582, 10, 32).is_valid());
        assert!(!date(1582, 9, 31).is_valid());

        assert!(!date(0, 1, 1).is_valid());
        assert!(!date(0, 2, 29).is_valid());
        assert!(!date(0, 12, 31).is_valid());
        assert!(date(i32::MIN, 1, 1).is_valid());
        assert!(date(i32::MAX, 12, 31).is_valid());
    }

    /// 正反向天数平移：覆盖 0 天、普通跨日/跨月/跨年、闰年和平年、世纪年，
    /// 以及 i32 年份极值加 0 天时保持原日期。
    #[test]
    fn test_add_days() {
        assert_eq!(date(2024, 1, 1).add_days(0), Ok(date(2024, 1, 1)));
        assert_eq!(date(2024, 2, 28).add_days(1), Ok(date(2024, 2, 29)));
        assert_eq!(date(2024, 2, 28).add_days(2), Ok(date(2024, 3, 1)));
        assert_eq!(date(2024, 3, 1).add_days(-1), Ok(date(2024, 2, 29)));
        assert_eq!(date(2023, 12, 31).add_days(1), Ok(date(2024, 1, 1)));
        assert_eq!(date(2024, 1, 1).add_days(-1), Ok(date(2023, 12, 31)));
        assert_eq!(date(1970, 1, 1).add_days(-1), Ok(date(1969, 12, 31)));
        assert_eq!(date(1900, 2, 28).add_days(1), Ok(date(1900, 3, 1)));
        assert_eq!(date(2000, 2, 28).add_days(1), Ok(date(2000, 2, 29)));
        assert_eq!(date(2024, 1, 1).add_days(366), Ok(date(2025, 1, 1)));
        assert_eq!(date(i32::MIN, 1, 1).add_days(0), Ok(date(i32::MIN, 1, 1)));
        assert_eq!(
            date(i32::MAX, 12, 31).add_days(0),
            Ok(date(i32::MAX, 12, 31))
        );
    }

    /// 非法源日期：月份越界、日号为 0 或超过当月上限、平年 2 月 29 日等
    /// 输入即使加 1 天也应返回 `InvalidDate`。
    #[test]
    fn test_add_days_invalid_input() {
        for (input, expected) in [
            (
                date(2024, 0, 1),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 0,
                    day: 1,
                },
            ),
            (
                date(2024, 13, 1),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 13,
                    day: 1,
                },
            ),
            (
                date(2024, 1, 0),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 1,
                    day: 0,
                },
            ),
            (
                date(2024, 1, 32),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 1,
                    day: 32,
                },
            ),
            (
                date(2024, 2, 30),
                CalendarError::InvalidDate {
                    year: 2024,
                    month: 2,
                    day: 30,
                },
            ),
            (
                date(2023, 2, 29),
                CalendarError::InvalidDate {
                    year: 2023,
                    month: 2,
                    day: 29,
                },
            ),
        ] {
            assert_eq!(input.add_days(1), Err(expected));
        }
    }

    /// 越界保护：加极大的正负天数，或从 i32 年份极值继续外推，不能溢出或
    /// panic，而应返回 `Overflow`。
    #[test]
    fn test_add_days_out_of_range_returns_error() {
        let overflow = Err(CalendarError::Overflow {
            operation: "Date::add_days",
        });
        assert_eq!(date(1970, 1, 1).add_days(i64::MAX), overflow);
        assert_eq!(date(2024, 1, 1).add_days(i64::MAX), overflow);
        assert_eq!(date(2024, 1, 1).add_days(i64::MIN), overflow);
        assert_eq!(date(2024, 1, 1).add_days(1_000_000_000_000), overflow);
        assert_eq!(date(i32::MAX, 12, 31).add_days(1), overflow);
        assert_eq!(date(i32::MIN, 1, 1).add_days(-1), overflow);
    }

    /// 年份 0 结果：合法日期平移后落入 0 年时返回 `InvalidYear`，而不是溢出。
    #[test]
    fn test_add_days_year_zero_result_is_invalid_year() {
        let invalid_year = Err(CalendarError::InvalidYear { year: 0 });
        assert_eq!(date(1, 1, 1).add_days(-1), invalid_year);
        assert_eq!(date(1, 1, 1).add_days(-366), invalid_year);
        assert_eq!(date(-1, 12, 31).add_days(1), invalid_year);
    }

    /// 周加减：`weeks` 按固定 7 天换算，覆盖 0 周、正负周和跨月。
    #[test]
    fn test_add_weeks() {
        assert_eq!(date(2024, 1, 1).add_weeks(0), Ok(date(2024, 1, 1)));
        assert_eq!(date(2024, 1, 1).add_weeks(1), Ok(date(2024, 1, 8)));
        assert_eq!(date(2024, 1, 1).add_weeks(-1), Ok(date(2023, 12, 25)));
        assert_eq!(date(2024, 2, 25).add_weeks(1), Ok(date(2024, 3, 3)));
    }

    /// 周偏移越界：`weeks * 7` 溢出或平移结果超出可表示范围时返回 `Overflow`。
    #[test]
    fn test_add_weeks_out_of_range_returns_error() {
        let overflow = Err(CalendarError::Overflow {
            operation: "Date::add_weeks",
        });
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MAX), overflow);
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MIN), overflow);
    }

    /// 月份平移与月末截断：覆盖 0 月、正负跨年、1 月 31 日落到 2 月末，
    /// 以及闰年 2 月 29 日加 12 个月后按平年 2 月 28 日处理。
    #[test]
    fn test_add_months() {
        assert_eq!(date(2024, 1, 31).add_months(0), Ok(date(2024, 1, 31)));
        assert_eq!(date(2024, 1, 31).add_months(1), Ok(date(2024, 2, 29)));
        assert_eq!(date(2023, 1, 31).add_months(1), Ok(date(2023, 2, 28)));
        assert_eq!(date(2024, 3, 31).add_months(-1), Ok(date(2024, 2, 29)));
        assert_eq!(date(2024, 1, 15).add_months(-1), Ok(date(2023, 12, 15)));
        assert_eq!(date(2024, 12, 31).add_months(1), Ok(date(2025, 1, 31)));
        assert_eq!(date(2024, 1, 31).add_months(-13), Ok(date(2022, 12, 31)));
        assert_eq!(date(2024, 1, 31).add_months(13), Ok(date(2025, 2, 28)));
        assert_eq!(date(2020, 2, 29).add_months(12), Ok(date(2021, 2, 28)));
    }

    /// 非法源日期：年月日任一项非法时，加 0 个月或其他月份都应返回 `InvalidDate`。
    #[test]
    fn test_add_months_invalid_input() {
        for (input, months) in [
            (date(2024, 0, 1), 1),
            (date(2024, 13, 1), 0),
            (date(2024, 1, 0), 1),
            (date(2024, 1, 32), 0),
            (date(2024, 2, 30), 1),
            (date(2024, 4, 31), 0),
        ] {
            assert_eq!(
                input.add_months(months),
                Err(CalendarError::InvalidDate {
                    year: input.year,
                    month: input.month,
                    day: input.day,
                })
            );
        }
    }

    /// 月份平移边界：极端年份下偏移溢出返回 `Overflow`；也验证极大 `months`
    /// 恰好把年份抵消回合法范围时仍能算出结果。
    #[test]
    fn test_add_months_out_of_range_returns_error() {
        let overflow = Err(CalendarError::Overflow {
            operation: "Date::add_months",
        });
        assert_eq!(date(i32::MAX, 12, 1).add_months(1), overflow);
        assert_eq!(date(i32::MIN, 1, 1).add_months(-1), overflow);
        assert_eq!(date(i32::MAX, 1, 1).add_months(i32::MAX), overflow);
        assert_eq!(date(i32::MIN, 1, 1).add_months(i32::MIN), overflow);
        assert_eq!(
            date(i32::MIN, 12, 1).add_months(i32::MAX),
            Ok(date(-1_968_526_677, 7, 1))
        );
    }

    /// 年份平移与闰日截断：2 月 29 日加到平年取 2 月 28 日，并验证
    /// 2000→2100/2400 的世纪闰年规则。
    #[test]
    fn test_add_years() {
        assert_eq!(date(2024, 2, 29).add_years(0), Ok(date(2024, 2, 29)));
        assert_eq!(date(2024, 2, 29).add_years(1), Ok(date(2025, 2, 28)));
        assert_eq!(date(2024, 2, 29).add_years(-1), Ok(date(2023, 2, 28)));
        assert_eq!(date(2024, 2, 29).add_years(4), Ok(date(2028, 2, 29)));
        assert_eq!(date(2023, 2, 28).add_years(1), Ok(date(2024, 2, 28)));
        assert_eq!(date(2024, 3, 1).add_years(1), Ok(date(2025, 3, 1)));
        assert_eq!(date(2024, 12, 31).add_years(-1), Ok(date(2023, 12, 31)));
        assert_eq!(date(2000, 2, 29).add_years(100), Ok(date(2100, 2, 28)));
        assert_eq!(date(2000, 2, 29).add_years(400), Ok(date(2400, 2, 29)));
    }

    /// 非法源日期：源日期年月日不合法时，加 0 年或其他年份都返回 `InvalidDate`。
    #[test]
    fn test_add_years_invalid_input() {
        for (input, years) in [
            (date(2024, 0, 1), 1),
            (date(2024, 13, 1), 0),
            (date(2024, 1, 0), 1),
            (date(2024, 2, 30), 1),
            (date(2024, 4, 31), 0),
        ] {
            assert_eq!(
                input.add_years(years),
                Err(CalendarError::InvalidDate {
                    year: input.year,
                    month: input.month,
                    day: input.day,
                })
            );
        }
    }

    /// 年偏移越界：年份加法溢出或结果超出 i32 范围时返回 `Overflow`。
    #[test]
    fn test_add_years_out_of_range_returns_error() {
        let overflow = Err(CalendarError::Overflow {
            operation: "Date::add_years",
        });
        assert_eq!(date(i32::MAX, 1, 1).add_years(1), overflow);
        assert_eq!(date(i32::MIN, 12, 31).add_years(-1), overflow);
        assert_eq!(date(2024, 1, 1).add_years(i32::MAX), overflow);
    }

    /// 天数差：同一天为 0、方向相反取负，覆盖跨月、跨年、闰年与极值年间日；
    /// 非法输入返回对应的 `CalendarError`。
    #[test]
    fn test_days_until() {
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 1, 1)), Ok(0));
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 1, 31)), Ok(30));
        assert_eq!(date(2024, 1, 31).days_until(date(2024, 1, 1)), Ok(-30));
        assert_eq!(date(2024, 2, 28).days_until(date(2024, 3, 1)), Ok(2));
        assert_eq!(date(2023, 12, 31).days_until(date(2024, 1, 1)), Ok(1));
        assert_eq!(date(1970, 1, 1).days_until(date(1970, 1, 2)), Ok(1));
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 3, 1)), Ok(60));
        assert_eq!(date(2024, 1, 1).days_until(date(2025, 1, 1)), Ok(366));
        assert_eq!(date(2024, 2, 29).days_until(date(2025, 2, 28)), Ok(365));
        assert_eq!(date(i32::MIN, 1, 1).days_until(date(i32::MIN, 1, 1)), Ok(0));
        assert_eq!(
            date(2024, 2, 30).days_until(date(2024, 3, 1)),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 2,
                day: 30,
            })
        );
        assert_eq!(
            date(2024, 2, 29).days_until(date(0, 1, 1)),
            Err(CalendarError::InvalidYear { year: 0 })
        );
    }

    /// 混合历法的日加减：1582-10-04 加 1 天直接到 1582-10-15；并验证儒略历
    /// 1500 年闰日与格里高利历 1600/1700 年的闰年差别。
    #[test]
    fn test_add_days_uses_hybrid_julian_gregorian_calendar() {
        assert_eq!(date(1582, 10, 4).add_days(1), Ok(date(1582, 10, 15)));
        assert_eq!(date(1582, 10, 15).add_days(-1), Ok(date(1582, 10, 4)));
        assert_eq!(date(1582, 9, 30).add_days(10), Ok(date(1582, 10, 20)));
        assert_eq!(date(1582, 9, 25).add_days(20), Ok(date(1582, 10, 25)));

        // 儒略历每 4 年一闰（1500 年是闰年）；改历后使用格里高利历规则
        // （1600 年是闰年，1700 年不是）。
        assert_eq!(date(1500, 2, 28).add_days(1), Ok(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_days(1), Ok(date(1500, 3, 1)));
        assert_eq!(date(1500, 3, 1).add_days(-2), Ok(date(1500, 2, 28)));
        assert_eq!(date(1600, 2, 28).add_days(1), Ok(date(1600, 2, 29)));
        assert_eq!(date(1700, 2, 28).add_days(1), Ok(date(1700, 3, 1)));
    }

    /// 跳过改历缺失日：从 1582-09-25 连续加 20 天到 10-25，中间每一步都
    /// 必须是合法日期，且不会产生 1582-10-05 至 10-14。
    #[test]
    fn test_add_days_skips_reform_gap() {
        let mut current = date(1582, 9, 25);
        let mut visited = Vec::new();
        for _ in 0..20 {
            current = current.add_days(1).unwrap();
            assert!(crate::calendar::civil::is_valid_solar(
                current.year,
                current.month,
                current.day
            ));
            visited.push((current.month, current.day));
        }
        assert_eq!(current, date(1582, 10, 25));
        assert!(
            !visited
                .iter()
                .any(|&(month, day)| month == 10 && (5..=14).contains(&day))
        );
    }

    /// 跨改历的周加减：按真实天数加一周会跳过 10-05 至 10-14，且正反操作可还原。
    #[test]
    fn test_add_weeks_across_reform() {
        assert_eq!(date(1582, 10, 4).add_weeks(1), Ok(date(1582, 10, 21)));
        assert_eq!(date(1582, 10, 15).add_weeks(-1), Ok(date(1582, 9, 28)));
        assert_eq!(
            date(1582, 10, 4).add_weeks(1).unwrap().add_weeks(-1),
            Ok(date(1582, 10, 4))
        );
    }

    /// 历法相关的月末截断：在改历前后平移月份到 2 月时，分别遵循当时的
    /// 闰年规则（1500 闰，1600 闰，1700/1900 平）。
    #[test]
    fn test_add_months_uses_historical_leap_year_rules() {
        assert_eq!(date(1500, 1, 31).add_months(1), Ok(date(1500, 2, 29)));
        assert_eq!(date(1500, 1, 29).add_months(1), Ok(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_months(1), Ok(date(1500, 3, 29)));
        assert_eq!(date(1600, 1, 31).add_months(1), Ok(date(1600, 2, 29)));
        assert_eq!(date(1700, 1, 31).add_months(1), Ok(date(1700, 2, 28)));
        assert_eq!(date(1900, 1, 31).add_months(1), Ok(date(1900, 2, 28)));
    }

    /// 改历月份的月平移：从 9 月或 11 月进入 1582 年 10 月时，已存在的日号
    /// 保持不变；落在缺失 5–14 日的日号回退到 31 日，并覆盖反向平移。
    #[test]
    fn test_add_months_across_reform() {
        // 1582 年 10 月被跳过的 5–14 日回退到该月最后一天。
        assert_eq!(date(1582, 9, 4).add_months(1), Ok(date(1582, 10, 4)));
        assert_eq!(date(1582, 9, 5).add_months(1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 10).add_months(1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 14).add_months(1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 15).add_months(1), Ok(date(1582, 10, 15)));
        assert_eq!(date(1582, 9, 30).add_months(1), Ok(date(1582, 10, 30)));

        assert_eq!(date(1582, 11, 4).add_months(-1), Ok(date(1582, 10, 4)));
        assert_eq!(date(1582, 11, 5).add_months(-1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1582, 11, 10).add_months(-1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1582, 11, 15).add_months(-1), Ok(date(1582, 10, 15)));
        assert_eq!(date(1582, 11, 30).add_months(-1), Ok(date(1582, 10, 30)));

        assert_eq!(date(1582, 10, 31).add_months(-1), Ok(date(1582, 9, 30)));
        assert_eq!(date(1582, 10, 15).add_months(1), Ok(date(1582, 11, 15)));
        assert_eq!(date(1582, 10, 31).add_months(1), Ok(date(1582, 11, 30)));
    }

    /// 跨改历的年份平移：落到 1582 年 10 月时按 31 日回退缺失日号，并验证
    /// 跨历法时 2 月 29 日在闰年和平年之间的截断。
    #[test]
    fn test_add_years_across_reform_and_calendar_change() {
        assert_eq!(date(1581, 10, 4).add_years(1), Ok(date(1582, 10, 4)));
        assert_eq!(date(1581, 10, 10).add_years(1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1581, 10, 15).add_years(1), Ok(date(1582, 10, 15)));
        assert_eq!(date(1582, 10, 31).add_years(-1), Ok(date(1581, 10, 31)));
        assert_eq!(date(1583, 10, 10).add_years(-1), Ok(date(1582, 10, 31)));
        assert_eq!(date(1583, 10, 15).add_years(-1), Ok(date(1582, 10, 15)));

        // 儒略历每 4 年一闰，没有世纪年例外；格里高利历仍按 4/100/400 规则。
        assert_eq!(date(1500, 2, 29).add_years(100), Ok(date(1600, 2, 29)));
        assert_eq!(date(1600, 2, 29).add_years(-100), Ok(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_years(101), Ok(date(1601, 2, 28)));
        assert_eq!(date(1600, 2, 29).add_years(100), Ok(date(1700, 2, 28)));
    }

    /// 非法源日期：1582-10-05 至 10-14 作为输入调用各加减方法都返回
    /// `InvalidDate`，而前后相邻的合法日期加 0 天仍返回自身。
    #[test]
    fn test_reform_gap_dates_are_invalid() {
        for day in 5..=14 {
            let skipped = date(1582, 10, day);
            let invalid_date = Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day,
            });
            assert_eq!(skipped.add_days(0), invalid_date);
            assert_eq!(skipped.add_days(1), invalid_date);
            assert_eq!(skipped.add_weeks(1), invalid_date);
            assert_eq!(skipped.add_months(0), invalid_date);
            assert_eq!(skipped.add_months(1), invalid_date);
            assert_eq!(skipped.add_years(0), invalid_date);
            assert_eq!(skipped.add_years(1), invalid_date);
        }
        assert_eq!(date(1582, 10, 4).add_days(0), Ok(date(1582, 10, 4)));
        assert_eq!(date(1582, 10, 15).add_days(0), Ok(date(1582, 10, 15)));
    }

    /// 跨改历天数差：改历两侧相邻日期只差 1 天；同时核对儒略历闰年和
    /// 公元 1 年到 2000 年的累计天数。
    #[test]
    fn test_days_until_across_reform() {
        assert_eq!(date(1582, 10, 4).days_until(date(1582, 10, 15)), Ok(1));
        assert_eq!(date(1582, 10, 15).days_until(date(1582, 10, 4)), Ok(-1));
        assert_eq!(date(1582, 9, 30).days_until(date(1582, 10, 20)), Ok(10));
        assert_eq!(date(1500, 2, 28).days_until(date(1500, 3, 1)), Ok(2));
        assert_eq!(date(1, 1, 1).days_until(date(2000, 1, 1)), Ok(730_121));
    }

    /// 年份 0 非法：0 年的日期不能作为输入，也不能成为运算结果；从 1-01-01
    /// 回退 1 天/1 个月/1 年都会返回 `InvalidYear`，而 -1 年与 1 年边界日期合法。
    #[test]
    fn test_year_zero_is_invalid() {
        let invalid_year = Err(CalendarError::InvalidYear { year: 0 });
        for invalid in [date(0, 1, 1), date(0, 2, 29), date(0, 12, 31)] {
            assert_eq!(invalid.add_days(0), invalid_year);
            assert_eq!(invalid.add_days(1), invalid_year);
            assert_eq!(invalid.add_weeks(-1), invalid_year);
            assert_eq!(invalid.add_months(0), invalid_year);
            assert_eq!(invalid.add_years(0), invalid_year);
        }

        assert_eq!(date(1, 1, 1).add_days(-1), invalid_year);
        assert_eq!(date(1, 1, 1).add_days(-366), invalid_year);
        assert_eq!(date(1, 1, 1).add_days(-367), Ok(date(-1, 12, 31)));
        assert_eq!(date(-1, 12, 31).add_days(1), invalid_year);
        assert_eq!(date(1, 1, 1).add_weeks(-1), invalid_year);

        assert_eq!(date(1, 1, 1).add_months(-1), invalid_year);
        assert_eq!(date(1, 1, 1).add_months(-12), invalid_year);
        assert_eq!(date(1, 1, 1).add_months(-13), Ok(date(-1, 12, 1)));
        assert_eq!(date(-1, 1, 1).add_months(12), invalid_year);

        assert_eq!(date(1, 1, 1).add_years(-1), invalid_year);
        assert_eq!(date(-1, 1, 1).add_years(1), invalid_year);
        assert_eq!(date(1, 1, 1).add_years(-2), Ok(date(-1, 1, 1)));
    }

    /// 星期推算：核对纪元与跨世纪锚点、改历两侧的连续性、整周循环，以及
    /// 非法日期返回对应错误。
    #[test]
    fn test_weekday() {
        // 1970-01-01 是星期四（Unix 纪元），2000-01-01 是星期六
        assert_eq!(date(1970, 1, 1).weekday(), Ok(Weekday::Thursday));
        assert_eq!(date(2000, 1, 1).weekday(), Ok(Weekday::Saturday));
        assert_eq!(date(2024, 1, 1).weekday(), Ok(Weekday::Monday));
        assert_eq!(date(2024, 2, 29).weekday(), Ok(Weekday::Thursday));
        assert_eq!(date(2026, 12, 27).weekday(), Ok(Weekday::Sunday));
        assert_eq!(date(2100, 1, 1).weekday(), Ok(Weekday::Friday));

        // 1582 年改历两侧：10-04（儒略历）是周四，10-15（格里高利历）是周五，
        // 星期随真实日历日连续推进。
        assert_eq!(date(1582, 10, 4).weekday(), Ok(Weekday::Thursday));
        assert_eq!(date(1582, 10, 15).weekday(), Ok(Weekday::Friday));
        assert_eq!(
            date(1582, 10, 4).add_days(1).unwrap().weekday(),
            Ok(Weekday::Friday)
        );

        // 从周一开始连续 7 天正好遍历周一到周日
        let monday = date(2024, 5, 6);
        for (offset, expected) in [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
            Weekday::Saturday,
            Weekday::Sunday,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                monday.add_days(offset as i64).unwrap().weekday(),
                Ok(expected)
            );
        }

        // 非法日期返回对应错误
        assert_eq!(
            date(1582, 10, 10).weekday(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10,
            })
        );
        assert_eq!(
            date(0, 1, 1).weekday(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            date(2023, 2, 29).weekday(),
            Err(CalendarError::InvalidDate {
                year: 2023,
                month: 2,
                day: 29,
            })
        );
        assert_eq!(
            date(2024, 13, 1).weekday(),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 13,
                day: 1,
            })
        );
    }

    /// 年内序数：核对平年/闰年首末日、世纪闰年、1582 年改历两侧的序数
    /// 跳变，以及非法日期返回对应错误。
    #[test]
    fn test_day_of_year() {
        assert_eq!(date(2024, 1, 1).day_of_year(), Ok(1));
        assert_eq!(date(2024, 3, 1).day_of_year(), Ok(61)); // 31 + 29 + 1
        assert_eq!(date(2023, 3, 1).day_of_year(), Ok(60)); // 31 + 28 + 1
        assert_eq!(date(2023, 12, 31).day_of_year(), Ok(365));
        assert_eq!(date(2024, 12, 31).day_of_year(), Ok(366));
        assert_eq!(date(1900, 12, 31).day_of_year(), Ok(365)); // 世纪平年
        assert_eq!(date(2000, 12, 31).day_of_year(), Ok(366)); // 世纪闰年

        // 1582 年改历：10-04 是儒略历第 277 天，10-15 是格里高利历第 288 天，
        // 被跳过的 10 天不占序数。
        assert_eq!(date(1582, 1, 1).day_of_year(), Ok(1));
        assert_eq!(date(1582, 10, 4).day_of_year(), Ok(277));
        assert_eq!(date(1582, 10, 15).day_of_year(), Ok(288));

        // 非法日期返回对应错误
        assert_eq!(
            date(1582, 10, 10).day_of_year(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10,
            })
        );
        assert_eq!(
            date(0, 1, 1).day_of_year(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
        assert_eq!(
            date(2023, 2, 29).day_of_year(),
            Err(CalendarError::InvalidDate {
                year: 2023,
                month: 2,
                day: 29,
            })
        );
    }

    /// ISO 8601 周序数：核对年初/年末归入上一年的第 52/53 周、新年第 1 周、
    /// 53 周年份、改历两侧与非法日期。
    #[test]
    fn test_week_of_year() {
        // 2020 年有 53 周：2021-01-01（周五）属于上一年的第 53 周
        assert_eq!(date(2021, 1, 1).week_of_year(), Ok(53));
        assert_eq!(date(2020, 12, 31).week_of_year(), Ok(53));
        // 含当年第一个星期四的那周是第 1 周
        assert_eq!(date(2021, 1, 4).week_of_year(), Ok(1));
        assert_eq!(date(2024, 1, 1).week_of_year(), Ok(1));
        // 2015 年有 53 周：2016-01-01（周五）属于 2015 年第 53 周
        assert_eq!(date(2016, 1, 1).week_of_year(), Ok(53));
        // 2019-12-30（周一）与 2024-12-30（周一）都属于下一年的第 1 周
        assert_eq!(date(2019, 12, 30).week_of_year(), Ok(1));
        assert_eq!(date(2024, 12, 30).week_of_year(), Ok(1));
        // 周日仍属于当年的周
        assert_eq!(date(2024, 12, 29).week_of_year(), Ok(52));
        assert_eq!(date(2024, 6, 15).week_of_year(), Ok(24));

        // 1582 年改历两侧按同一规则：所在周的星期四取真实日历日
        assert_eq!(date(1582, 10, 4).week_of_year(), Ok(40));
        assert_eq!(date(1582, 10, 15).week_of_year(), Ok(40));

        // 非法日期返回对应错误
        assert_eq!(
            date(1582, 10, 10).week_of_year(),
            Err(CalendarError::InvalidDate {
                year: 1582,
                month: 10,
                day: 10,
            })
        );
        assert_eq!(
            date(0, 1, 1).week_of_year(),
            Err(CalendarError::InvalidYear { year: 0 })
        );
    }

    /// Weekday 序号与中文名：ISO 1–7 双向转换、越界拒绝、周末判断与派生序关系。
    #[test]
    fn test_weekday_enum() {
        for index in 1..=7u8 {
            let weekday = Weekday::from_index(index).unwrap();
            assert_eq!(weekday.as_index(), index);
        }
        assert_eq!(
            Weekday::from_index(0),
            Err(CalendarError::IndexOutOfRange {
                index: 0,
                min: 1,
                max: 7,
            })
        );
        assert_eq!(
            Weekday::from_index(8),
            Err(CalendarError::IndexOutOfRange {
                index: 8,
                min: 1,
                max: 7,
            })
        );
        assert_eq!(Weekday::from_index(1), Ok(Weekday::Monday));
        assert_eq!(Weekday::from_index(7), Ok(Weekday::Sunday));
        assert_eq!(Weekday::Monday.as_chinese(), "周一");
        assert_eq!(Weekday::Sunday.as_chinese(), "周日");
        assert!(Weekday::Saturday.is_weekend());
        assert!(Weekday::Sunday.is_weekend());
        assert!(!Weekday::Friday.is_weekend());
        assert!(Weekday::Monday < Weekday::Sunday);
    }

    /// 七个变体的英文简称、英文全称与 Display：Display 与中文名一致。
    #[test]
    fn test_weekday_english_and_display() {
        for (weekday, abbrev, full, chinese) in [
            (Weekday::Monday, "Mon", "Monday", "周一"),
            (Weekday::Tuesday, "Tue", "Tuesday", "周二"),
            (Weekday::Wednesday, "Wed", "Wednesday", "周三"),
            (Weekday::Thursday, "Thu", "Thursday", "周四"),
            (Weekday::Friday, "Fri", "Friday", "周五"),
            (Weekday::Saturday, "Sat", "Saturday", "周六"),
            (Weekday::Sunday, "Sun", "Sunday", "周日"),
        ] {
            assert_eq!(weekday.as_english_abbrev(), abbrev);
            assert_eq!(weekday.as_english_full(), full);
            assert_eq!(weekday.to_string(), chinese);
        }
    }

    /// Display 输出与 `format_iso` 的字段规则一致；非法日期按字段原样输出。
    #[test]
    fn test_display() {
        for valid in [
            date(2024, 2, 29),
            date(1, 1, 1),
            date(-1, 12, 31),
            date(10_000, 1, 2),
            date(1582, 10, 4),
        ] {
            assert_eq!(valid.to_string(), valid.format_iso().unwrap());
        }
        assert_eq!(date(2024, 2, 29).to_string(), "2024-02-29");
        assert_eq!(date(-1, 12, 31).to_string(), "-0001-12-31");
        assert_eq!(date(10_000, 1, 2).to_string(), "+10000-01-02");
        // 非法日期不校验，按字段原样输出
        assert_eq!(date(2023, 2, 30).to_string(), "2023-02-30");
        assert_eq!(date(0, 1, 1).to_string(), "+0000-01-01");
        assert_eq!(date(1582, 10, 10).to_string(), "1582-10-10");
    }
}

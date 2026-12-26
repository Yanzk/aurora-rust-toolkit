//! 通用公历日期模块。
//!
//! 本模块的 [`Date`] 按历史上实际施行的历法解释年月日：1582-10-15 及以后
//! 使用格里高利历，1582-10-04 及以前使用儒略历，1582-10-05 至 1582-10-14
//! 是改历时被跳过的日期，不合法；年份 0 也不是合法年份。可用
//! [`Date::try_new`] 构造经过校验的日期，或用 [`Date::is_valid`] 判断已有日期
//! 是否合法；也支持日期加减、日期比较以及计算两个日期之间的天数差。加减方法
//! 在输入非法、结果超出 `Date` 可表示范围或结果年份为 0 时返回 `None`。
//! [`Date`] 按 `year`、`month`、`day` 的字典序实现比较。
//! [`Date::parse_iso`] 与 [`Date::format_iso`] 使用统一的 ISO 8601 扩展格式，
//! 解析错误为 [`IsoError`]。

use crate::calendar::civil;
use crate::calendar::iso::{self, IsoError};

/// 公历日期（1582 年改历前按儒略历，之后按格里高利历）。
///
/// 字段均为 `pub`，可以自由构造；[`Date::new`] 不校验字段，[`Date::try_new`]
/// 则只在日期合法时返回 `Some`。1582-10-05 至 1582-10-14 是改历被跳过的日期，
/// 年份 0 也不是合法年份，两者都不属于合法日期。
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

    /// 校验年、月、日并构造日期；日期不合法时返回 `None`。
    ///
    /// 年份 0、非法月份或日号，以及 1582-10-05 至 1582-10-14 的改历空档都会
    /// 返回 `None`。1582-10-04 及以前按儒略历、1582-10-15 及以后按格里高利历
    /// 的闰年规则判断。
    pub fn try_new(year: i32, month: u8, day: u8) -> Option<Self> {
        let date = Self::new(year, month, day);
        date.is_valid().then_some(date)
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
    /// 日期非法（含年份 0 和 1582-10-05 至 1582-10-14）时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::date::Date;
    ///
    /// assert_eq!(
    ///     Date::new(2024, 2, 29).format_iso().as_deref(),
    ///     Some("2024-02-29")
    /// );
    /// assert_eq!(
    ///     Date::new(-1, 12, 31).format_iso().as_deref(),
    ///     Some("-0001-12-31")
    /// );
    /// assert_eq!(Date::new(1582, 10, 10).format_iso(), None);
    /// ```
    pub fn format_iso(self) -> Option<String> {
        self.is_valid()
            .then(|| iso::format_date(self.year, self.month, self.day))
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
    /// 超出可表示范围、落入 0 年时返回 `None`。
    pub fn add_days(self, days: i64) -> Option<Self> {
        // 输入日期本身必须合法，否则直接返回 None
        if !civil::is_valid_solar(self.year, self.month, self.day) {
            return None;
        }
        // 先把当前日期转换为自 1970-01-01 起的天数坐标
        let off_set = civil::days_from_civil(self.year, self.month as u32, self.day as u32);
        let days = off_set.checked_add(days)?;

        // 再把天数坐标还原为公历日期
        let (year, month, day) = civil::civil_from_days(days)?;
        Some(Self { year, month, day })
    }

    /// 返回当前日期加上 `weeks` 周（7 个真实日历日）后的日期；`weeks` 为负数
    /// 表示向前减。
    ///
    /// 与 [`Date::add_days`] 一样按历史上实际施行的历法换算；输入日期不合法、
    /// 结果落入 0 年或超出可表示范围时返回 `None`。
    pub fn add_weeks(self, weeks: i64) -> Option<Self> {
        // 一周固定按 7 天换算
        self.add_days(weeks.checked_mul(7)?)
    }

    /// 返回当前日期加上 `months` 个月后的日期；`months` 为负数表示向前减。
    ///
    /// 月份按年月的先后顺序移动，不按实际天数累加。当月没有对应日期时，按
    /// 目标月份的最后一天处理；1582 年 10 月被跳过的 5–14 日同样按此规则
    /// 回退到该月最后一个合法日期（31 日）。目标年份为 0 时返回 `None`。
    pub fn add_months(self, months: i32) -> Option<Self> {
        if !civil::is_valid_solar(self.year, self.month, self.day) {
            return None;
        }

        // 转成“从 0 开始”的月份索引再计算，逻辑更清晰
        let zero_based = i64::from(self.month) - 1 + i64::from(months);

        // 默认除法不支持负数，这里使用欧几里得除法
        let year_add = zero_based.div_euclid(12);
        let year = i64::from(self.year).checked_add(year_add)?;
        let year = i32::try_from(year).ok()?;
        if year == 0 {
            return None;
        }

        // 默认取余不支持负数，取余也使用欧几里得余数
        let month = zero_based.rem_euclid(12) as u8 + 1;

        // 目标月份没有当前日期时，截断到目标月份的最后一天（例如 1 月 31 日
        // 加 1 个月，平年得到 2 月 28 日，闰年得到 2 月 29 日）；1582 年 10 月
        // 被跳过的 5–14 日也会回退到该月最后一个合法日期。1582 年 10 月因改历
        // 只有 21 天，不能直接用 days_in_solar_month 作为日号上限。
        let day = civil::clamp_day_to_solar_month(year, month, self.day);

        Some(Self { year, month, day })
    }

    /// 返回当前日期加上 `years` 年后的日期；`years` 为负数表示向前减。
    ///
    /// 目标年份没有对应日期时（例如 2 月 29 日加到平年），按目标月份的最后一天处理。
    /// 1582 年 10 月被跳过的日号同样回退到该月最后一个合法日期（31 日）。
    /// 目标年份为 0 时返回 `None`。
    pub fn add_years(self, years: i32) -> Option<Self> {
        if !civil::is_valid_solar(self.year, self.month, self.day) {
            return None;
        }
        let year = self.year.checked_add(years)?;
        if year == 0 {
            return None;
        }
        // 目标年份的闰年规则可能改变 2 月天数；跨过 1582 年改历时 10 月还会
        // 出现被跳过的 5–14 日，两种情形统一用目标月份的有效日期上限处理。
        let day = civil::clamp_day_to_solar_month(year, self.month, self.day);

        Some(Self {
            year,
            month: self.month,
            day,
        })
    }

    /// 计算从当前日期到 `other` 的天数差，即 `other - self`。
    ///
    /// 返回值正数表示 `other` 在当前日期之后，负数表示在之前。
    /// 调用方应保证两个日期均为合法的公历日期（1582 年改历前按儒略历，
    /// 之后按格里高利历；年份不能是 0）。本函数不做合法性校验。
    pub fn days_until(self, other: Self) -> i64 {
        // 两个日期都换算成自 1970-01-01 起的天数坐标后再作差
        let current = civil::days_from_civil(self.year, self.month as u32, self.day as u32);
        let others = civil::days_from_civil(other.year, other.month as u32, other.day as u32);
        others - current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    /// `Date::new` 原样保存字段但不校验，非法日期也能构造；`Date::try_new`
    /// 对合法日期返回 `Some`，对年份 0、改历空档、不存在的月日返回 `None`。
    #[test]
    fn test_new_and_try_new() {
        let leap_day = Date::new(2024, 2, 29);
        assert_eq!((leap_day.year, leap_day.month, leap_day.day), (2024, 2, 29));
        assert!(leap_day.is_valid());
        assert_eq!(Date::try_new(2024, 2, 29), Some(leap_day));

        let reform_before = Date::try_new(1582, 10, 4);
        assert_eq!(reform_before, Some(date(1582, 10, 4)));
        assert_eq!(Date::try_new(1582, 10, 15), Some(date(1582, 10, 15)));

        let skipped = Date::new(1582, 10, 10);
        assert_eq!((skipped.year, skipped.month, skipped.day), (1582, 10, 10));
        assert!(!skipped.is_valid());
        assert_eq!(Date::try_new(1582, 10, 10), None);
        assert_eq!(Date::try_new(2023, 2, 29), None);
        assert_eq!(Date::try_new(0, 1, 1), None);
        assert_eq!(Date::try_new(2024, 0, 1), None);
        assert_eq!(Date::try_new(2024, 1, 32), None);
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
    /// 两位月日；输出可被 `parse_iso` 无损解析，非法日期返回 `None`。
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

        for invalid in [
            date(0, 1, 1),
            date(1582, 10, 10),
            date(2023, 2, 29),
            date(2024, 13, 1),
        ] {
            assert_eq!(invalid.format_iso(), None);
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
        assert_eq!(date(2024, 1, 1).add_days(0), Some(date(2024, 1, 1)));
        assert_eq!(date(2024, 2, 28).add_days(1), Some(date(2024, 2, 29)));
        assert_eq!(date(2024, 2, 28).add_days(2), Some(date(2024, 3, 1)));
        assert_eq!(date(2024, 3, 1).add_days(-1), Some(date(2024, 2, 29)));
        assert_eq!(date(2023, 12, 31).add_days(1), Some(date(2024, 1, 1)));
        assert_eq!(date(2024, 1, 1).add_days(-1), Some(date(2023, 12, 31)));
        assert_eq!(date(1970, 1, 1).add_days(-1), Some(date(1969, 12, 31)));
        assert_eq!(date(1900, 2, 28).add_days(1), Some(date(1900, 3, 1)));
        assert_eq!(date(2000, 2, 28).add_days(1), Some(date(2000, 2, 29)));
        assert_eq!(date(2024, 1, 1).add_days(366), Some(date(2025, 1, 1)));
        assert_eq!(date(i32::MIN, 1, 1).add_days(0), Some(date(i32::MIN, 1, 1)));
        assert_eq!(
            date(i32::MAX, 12, 31).add_days(0),
            Some(date(i32::MAX, 12, 31))
        );
    }

    /// 非法源日期：月份越界、日号为 0 或超过当月上限、平年 2 月 29 日等
    /// 输入即使加 1 天也应返回 `None`。
    #[test]
    fn test_add_days_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_days(1), None);
        assert_eq!(date(2024, 13, 1).add_days(1), None);
        assert_eq!(date(2024, 1, 0).add_days(1), None);
        assert_eq!(date(2024, 1, 32).add_days(1), None);
        assert_eq!(date(2024, 2, 30).add_days(1), None);
        assert_eq!(date(2023, 2, 29).add_days(1), None);
    }

    /// 越界保护：加极大的正负天数，或从 i32 年份极值继续外推，不能溢出或
    /// panic，而应返回 `None`。
    #[test]
    fn test_add_days_out_of_range_returns_none() {
        assert_eq!(date(1970, 1, 1).add_days(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_days(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_days(i64::MIN), None);
        assert_eq!(date(2024, 1, 1).add_days(1_000_000_000_000), None);
        assert_eq!(date(i32::MAX, 12, 31).add_days(1), None);
        assert_eq!(date(i32::MIN, 1, 1).add_days(-1), None);
    }

    /// 周加减：`weeks` 按固定 7 天换算，覆盖 0 周、正负周和跨月。
    #[test]
    fn test_add_weeks() {
        assert_eq!(date(2024, 1, 1).add_weeks(0), Some(date(2024, 1, 1)));
        assert_eq!(date(2024, 1, 1).add_weeks(1), Some(date(2024, 1, 8)));
        assert_eq!(date(2024, 1, 1).add_weeks(-1), Some(date(2023, 12, 25)));
        assert_eq!(date(2024, 2, 25).add_weeks(1), Some(date(2024, 3, 3)));
    }

    /// 周偏移越界：`weeks * 7` 溢出或平移结果超出可表示范围时返回 `None`。
    #[test]
    fn test_add_weeks_out_of_range_returns_none() {
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MIN), None);
    }

    /// 月份平移与月末截断：覆盖 0 月、正负跨年、1 月 31 日落到 2 月末，
    /// 以及闰年 2 月 29 日加 12 个月后按平年 2 月 28 日处理。
    #[test]
    fn test_add_months() {
        assert_eq!(date(2024, 1, 31).add_months(0), Some(date(2024, 1, 31)));
        assert_eq!(date(2024, 1, 31).add_months(1), Some(date(2024, 2, 29)));
        assert_eq!(date(2023, 1, 31).add_months(1), Some(date(2023, 2, 28)));
        assert_eq!(date(2024, 3, 31).add_months(-1), Some(date(2024, 2, 29)));
        assert_eq!(date(2024, 1, 15).add_months(-1), Some(date(2023, 12, 15)));
        assert_eq!(date(2024, 12, 31).add_months(1), Some(date(2025, 1, 31)));
        assert_eq!(date(2024, 1, 31).add_months(-13), Some(date(2022, 12, 31)));
        assert_eq!(date(2024, 1, 31).add_months(13), Some(date(2025, 2, 28)));
        assert_eq!(date(2020, 2, 29).add_months(12), Some(date(2021, 2, 28)));
    }

    /// 非法源日期：年月日任一项非法时，加 0 个月或其他月份都应返回 `None`。
    #[test]
    fn test_add_months_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_months(1), None);
        assert_eq!(date(2024, 13, 1).add_months(0), None);
        assert_eq!(date(2024, 1, 0).add_months(1), None);
        assert_eq!(date(2024, 1, 32).add_months(0), None);
        assert_eq!(date(2024, 2, 30).add_months(1), None);
        assert_eq!(date(2024, 4, 31).add_months(0), None);
    }

    /// 月份平移边界：极端年份下偏移溢出返回 `None`；也验证极大 `months`
    /// 恰好把年份抵消回合法范围时仍能算出结果。
    #[test]
    fn test_add_months_out_of_range_returns_none() {
        assert_eq!(date(i32::MAX, 12, 1).add_months(1), None);
        assert_eq!(date(i32::MIN, 1, 1).add_months(-1), None);
        assert_eq!(date(i32::MAX, 1, 1).add_months(i32::MAX), None);
        assert_eq!(date(i32::MIN, 1, 1).add_months(i32::MIN), None);
        assert_eq!(
            date(i32::MIN, 12, 1).add_months(i32::MAX),
            Some(date(-1_968_526_677, 7, 1))
        );
    }

    /// 年份平移与闰日截断：2 月 29 日加到平年取 2 月 28 日，并验证
    /// 2000→2100/2400 的世纪闰年规则。
    #[test]
    fn test_add_years() {
        assert_eq!(date(2024, 2, 29).add_years(0), Some(date(2024, 2, 29)));
        assert_eq!(date(2024, 2, 29).add_years(1), Some(date(2025, 2, 28)));
        assert_eq!(date(2024, 2, 29).add_years(-1), Some(date(2023, 2, 28)));
        assert_eq!(date(2024, 2, 29).add_years(4), Some(date(2028, 2, 29)));
        assert_eq!(date(2023, 2, 28).add_years(1), Some(date(2024, 2, 28)));
        assert_eq!(date(2024, 3, 1).add_years(1), Some(date(2025, 3, 1)));
        assert_eq!(date(2024, 12, 31).add_years(-1), Some(date(2023, 12, 31)));
        assert_eq!(date(2000, 2, 29).add_years(100), Some(date(2100, 2, 28)));
        assert_eq!(date(2000, 2, 29).add_years(400), Some(date(2400, 2, 29)));
    }

    /// 非法源日期：源日期年月日不合法时，加 0 年或其他年份都返回 `None`。
    #[test]
    fn test_add_years_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_years(1), None);
        assert_eq!(date(2024, 13, 1).add_years(0), None);
        assert_eq!(date(2024, 1, 0).add_years(1), None);
        assert_eq!(date(2024, 2, 30).add_years(1), None);
        assert_eq!(date(2024, 4, 31).add_years(0), None);
    }

    /// 年偏移越界：年份加法溢出或结果超出 i32 范围时返回 `None`。
    #[test]
    fn test_add_years_out_of_range_returns_none() {
        assert_eq!(date(i32::MAX, 1, 1).add_years(1), None);
        assert_eq!(date(i32::MIN, 12, 31).add_years(-1), None);
        assert_eq!(date(2024, 1, 1).add_years(i32::MAX), None);
    }

    /// 天数差：同一天为 0、方向相反取负，覆盖跨月、跨年、闰年与极值年间日；
    /// 该方法不做合法性校验，调用方应保证输入日期合法。
    #[test]
    fn test_days_until() {
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 1, 1)), 0);
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 1, 31)), 30);
        assert_eq!(date(2024, 1, 31).days_until(date(2024, 1, 1)), -30);
        assert_eq!(date(2024, 2, 28).days_until(date(2024, 3, 1)), 2);
        assert_eq!(date(2023, 12, 31).days_until(date(2024, 1, 1)), 1);
        assert_eq!(date(1970, 1, 1).days_until(date(1970, 1, 2)), 1);
        assert_eq!(date(2024, 1, 1).days_until(date(2024, 3, 1)), 60);
        assert_eq!(date(2024, 1, 1).days_until(date(2025, 1, 1)), 366);
        assert_eq!(date(2024, 2, 29).days_until(date(2025, 2, 28)), 365);
        assert_eq!(date(i32::MIN, 1, 1).days_until(date(i32::MIN, 1, 1)), 0);
    }

    /// 混合历法的日加减：1582-10-04 加 1 天直接到 1582-10-15；并验证儒略历
    /// 1500 年闰日与格里高利历 1600/1700 年的闰年差别。
    #[test]
    fn test_add_days_uses_hybrid_julian_gregorian_calendar() {
        assert_eq!(date(1582, 10, 4).add_days(1), Some(date(1582, 10, 15)));
        assert_eq!(date(1582, 10, 15).add_days(-1), Some(date(1582, 10, 4)));
        assert_eq!(date(1582, 9, 30).add_days(10), Some(date(1582, 10, 20)));
        assert_eq!(date(1582, 9, 25).add_days(20), Some(date(1582, 10, 25)));

        // 儒略历每 4 年一闰（1500 年是闰年）；改历后使用格里高利历规则
        // （1600 年是闰年，1700 年不是）。
        assert_eq!(date(1500, 2, 28).add_days(1), Some(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_days(1), Some(date(1500, 3, 1)));
        assert_eq!(date(1500, 3, 1).add_days(-2), Some(date(1500, 2, 28)));
        assert_eq!(date(1600, 2, 28).add_days(1), Some(date(1600, 2, 29)));
        assert_eq!(date(1700, 2, 28).add_days(1), Some(date(1700, 3, 1)));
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
        assert_eq!(date(1582, 10, 4).add_weeks(1), Some(date(1582, 10, 21)));
        assert_eq!(date(1582, 10, 15).add_weeks(-1), Some(date(1582, 9, 28)));
        assert_eq!(
            date(1582, 10, 4).add_weeks(1).unwrap().add_weeks(-1),
            Some(date(1582, 10, 4))
        );
    }

    /// 历法相关的月末截断：在改历前后平移月份到 2 月时，分别遵循当时的
    /// 闰年规则（1500 闰，1600 闰，1700/1900 平）。
    #[test]
    fn test_add_months_uses_historical_leap_year_rules() {
        assert_eq!(date(1500, 1, 31).add_months(1), Some(date(1500, 2, 29)));
        assert_eq!(date(1500, 1, 29).add_months(1), Some(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_months(1), Some(date(1500, 3, 29)));
        assert_eq!(date(1600, 1, 31).add_months(1), Some(date(1600, 2, 29)));
        assert_eq!(date(1700, 1, 31).add_months(1), Some(date(1700, 2, 28)));
        assert_eq!(date(1900, 1, 31).add_months(1), Some(date(1900, 2, 28)));
    }

    /// 改历月份的月平移：从 9 月或 11 月进入 1582 年 10 月时，已存在的日号
    /// 保持不变；落在缺失 5–14 日的日号回退到 31 日，并覆盖反向平移。
    #[test]
    fn test_add_months_across_reform() {
        // 1582 年 10 月被跳过的 5–14 日回退到该月最后一天。
        assert_eq!(date(1582, 9, 4).add_months(1), Some(date(1582, 10, 4)));
        assert_eq!(date(1582, 9, 5).add_months(1), Some(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 10).add_months(1), Some(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 14).add_months(1), Some(date(1582, 10, 31)));
        assert_eq!(date(1582, 9, 15).add_months(1), Some(date(1582, 10, 15)));
        assert_eq!(date(1582, 9, 30).add_months(1), Some(date(1582, 10, 30)));

        assert_eq!(date(1582, 11, 4).add_months(-1), Some(date(1582, 10, 4)));
        assert_eq!(date(1582, 11, 5).add_months(-1), Some(date(1582, 10, 31)));
        assert_eq!(date(1582, 11, 10).add_months(-1), Some(date(1582, 10, 31)));
        assert_eq!(date(1582, 11, 15).add_months(-1), Some(date(1582, 10, 15)));
        assert_eq!(date(1582, 11, 30).add_months(-1), Some(date(1582, 10, 30)));

        assert_eq!(date(1582, 10, 31).add_months(-1), Some(date(1582, 9, 30)));
        assert_eq!(date(1582, 10, 15).add_months(1), Some(date(1582, 11, 15)));
        assert_eq!(date(1582, 10, 31).add_months(1), Some(date(1582, 11, 30)));
    }

    /// 跨改历的年份平移：落到 1582 年 10 月时按 31 日回退缺失日号，并验证
    /// 跨历法时 2 月 29 日在闰年和平年之间的截断。
    #[test]
    fn test_add_years_across_reform_and_calendar_change() {
        assert_eq!(date(1581, 10, 4).add_years(1), Some(date(1582, 10, 4)));
        assert_eq!(date(1581, 10, 10).add_years(1), Some(date(1582, 10, 31)));
        assert_eq!(date(1581, 10, 15).add_years(1), Some(date(1582, 10, 15)));
        assert_eq!(date(1582, 10, 31).add_years(-1), Some(date(1581, 10, 31)));
        assert_eq!(date(1583, 10, 10).add_years(-1), Some(date(1582, 10, 31)));
        assert_eq!(date(1583, 10, 15).add_years(-1), Some(date(1582, 10, 15)));

        // 儒略历每 4 年一闰，没有世纪年例外；格里高利历仍按 4/100/400 规则。
        assert_eq!(date(1500, 2, 29).add_years(100), Some(date(1600, 2, 29)));
        assert_eq!(date(1600, 2, 29).add_years(-100), Some(date(1500, 2, 29)));
        assert_eq!(date(1500, 2, 29).add_years(101), Some(date(1601, 2, 28)));
        assert_eq!(date(1600, 2, 29).add_years(100), Some(date(1700, 2, 28)));
    }

    /// 非法源日期：1582-10-05 至 10-14 作为输入调用各加减方法都返回 `None`，
    /// 而前后相邻的合法日期加 0 天仍返回自身。
    #[test]
    fn test_reform_gap_dates_are_invalid() {
        for day in 5..=14 {
            let skipped = date(1582, 10, day);
            assert_eq!(skipped.add_days(0), None);
            assert_eq!(skipped.add_days(1), None);
            assert_eq!(skipped.add_weeks(1), None);
            assert_eq!(skipped.add_months(0), None);
            assert_eq!(skipped.add_months(1), None);
            assert_eq!(skipped.add_years(0), None);
            assert_eq!(skipped.add_years(1), None);
        }
        assert_eq!(date(1582, 10, 4).add_days(0), Some(date(1582, 10, 4)));
        assert_eq!(date(1582, 10, 15).add_days(0), Some(date(1582, 10, 15)));
    }

    /// 跨改历天数差：改历两侧相邻日期只差 1 天；同时核对儒略历闰年和
    /// 公元 1 年到 2000 年的累计天数。
    #[test]
    fn test_days_until_across_reform() {
        assert_eq!(date(1582, 10, 4).days_until(date(1582, 10, 15)), 1);
        assert_eq!(date(1582, 10, 15).days_until(date(1582, 10, 4)), -1);
        assert_eq!(date(1582, 9, 30).days_until(date(1582, 10, 20)), 10);
        assert_eq!(date(1500, 2, 28).days_until(date(1500, 3, 1)), 2);
        assert_eq!(date(1, 1, 1).days_until(date(2000, 1, 1)), 730_121);
    }

    /// 年份 0 非法：0 年的日期不能作为输入，也不能成为运算结果；从 1-01-01
    /// 回退 1 天/1 个月/1 年都会返回 `None`，而 -1 年与 1 年边界日期合法。
    #[test]
    fn test_year_zero_is_invalid() {
        for invalid in [date(0, 1, 1), date(0, 2, 29), date(0, 12, 31)] {
            assert_eq!(invalid.add_days(0), None);
            assert_eq!(invalid.add_days(1), None);
            assert_eq!(invalid.add_weeks(-1), None);
            assert_eq!(invalid.add_months(0), None);
            assert_eq!(invalid.add_years(0), None);
        }

        assert_eq!(date(1, 1, 1).add_days(-1), None);
        assert_eq!(date(1, 1, 1).add_days(-366), None);
        assert_eq!(date(1, 1, 1).add_days(-367), Some(date(-1, 12, 31)));
        assert_eq!(date(-1, 12, 31).add_days(1), None);
        assert_eq!(date(1, 1, 1).add_weeks(-1), None);

        assert_eq!(date(1, 1, 1).add_months(-1), None);
        assert_eq!(date(1, 1, 1).add_months(-12), None);
        assert_eq!(date(1, 1, 1).add_months(-13), Some(date(-1, 12, 1)));
        assert_eq!(date(-1, 1, 1).add_months(12), None);

        assert_eq!(date(1, 1, 1).add_years(-1), None);
        assert_eq!(date(-1, 1, 1).add_years(1), None);
        assert_eq!(date(1, 1, 1).add_years(-2), Some(date(-1, 1, 1)));
    }
}

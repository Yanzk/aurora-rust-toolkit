//! 通用公历日期模块。
//!
//! 本模块提供公历（格里高利历）日期类型 [`Date`]，支持日期加减、日期比较
//! 以及计算两个日期之间的天数差。加减方法在输入非法或结果超出 `Date`
//! 可表示范围时返回 `None`。
//! [`Date`] 按 `year`、`month`、`day` 的字典序实现比较。

use crate::calendar::civil;

/// 公历（格里高利历）日期。
///
/// 字段均为 `pub`，可以自由构造；日期是否合法由具体运算接口负责校验。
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
    /// 年份（公历）
    pub year: i32,
    /// 月份，取值 1–12
    pub month: u8,
    /// 日期，取值 1–31（具体上限取决于年份和月份）
    pub day: u8,
}

impl Date {
    /// 返回当前日期加上 `days` 天后的日期；`days` 为负数表示向前减。
    ///
    /// 结果非法或超出可表示范围时返回 `None`。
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

    /// 返回当前日期加上 `weeks` 周（7 天）后的日期；`weeks` 为负数表示向前减。
    ///
    /// 结果非法或超出可表示范围时返回 `None`。
    pub fn add_weeks(self, weeks: i64) -> Option<Self> {
        // 一周固定按 7 天换算
        self.add_days(weeks.checked_mul(7)?)
    }

    /// 返回当前日期加上 `months` 个月后的日期；`months` 为负数表示向前减。
    ///
    /// 当月没有对应日期时，按目标月份的最后一天处理。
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

        // 默认取余不支持负数，取余也使用欧几里得余数
        let month = zero_based.rem_euclid(12) as u8 + 1;

        // 目标月份没有当前日期时，截断到目标月份的最后一天
        // 例如 1 月 31 日加 1 个月，平年得到 2 月 28 日，闰年得到 2 月 29 日
        let days_in_month = civil::days_in_solar_month(year, month);
        let day = self.day.min(days_in_month);

        Some(Self { year, month, day })
    }

    /// 返回当前日期加上 `years` 年后的日期；`years` 为负数表示向前减。
    ///
    /// 目标年份没有对应日期时（例如 2 月 29 日加到平年），按目标月份的最后一天处理。
    pub fn add_years(self, years: i32) -> Option<Self> {
        if !civil::is_valid_solar(self.year, self.month, self.day) {
            return None;
        }
        let year = self.year.checked_add(years)?;
        // 年份变化后只有 2 月的天数可能改变，需要按目标年份的闰年规则截断
        let day = if self.month == 2 {
            let days_in_month = civil::days_in_solar_month(year, self.month);
            self.day.min(days_in_month)
        } else {
            self.day
        };

        Some(Self {
            year,
            month: self.month,
            day,
        })
    }

    /// 计算从当前日期到 `other` 的天数差，即 `other - self`。
    ///
    /// 返回值正数表示 `other` 在当前日期之后，负数表示在之前。
    /// 调用方应保证两个日期均为合法的公历日期。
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

    #[test]
    fn test_date_ordering() {
        assert!(date(2023, 12, 31) < date(2024, 1, 1));
        assert!(date(2024, 1, 1) < date(2024, 1, 2));
        assert!(date(2024, 1, 31) < date(2024, 2, 1));
        assert_eq!(date(2024, 1, 1), date(2024, 1, 1));
    }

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
    }

    #[test]
    fn test_add_days_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_days(1), None);
        assert_eq!(date(2024, 13, 1).add_days(1), None);
        assert_eq!(date(2024, 1, 0).add_days(1), None);
        assert_eq!(date(2024, 1, 32).add_days(1), None);
        assert_eq!(date(2024, 2, 30).add_days(1), None);
        assert_eq!(date(2023, 2, 29).add_days(1), None);
    }

    #[test]
    fn test_add_days_out_of_range_returns_none() {
        assert_eq!(date(1970, 1, 1).add_days(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_days(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_days(i64::MIN), None);
        assert_eq!(date(2024, 1, 1).add_days(1_000_000_000_000), None);
    }

    #[test]
    fn test_add_weeks() {
        assert_eq!(date(2024, 1, 1).add_weeks(0), Some(date(2024, 1, 1)));
        assert_eq!(date(2024, 1, 1).add_weeks(1), Some(date(2024, 1, 8)));
        assert_eq!(date(2024, 1, 1).add_weeks(-1), Some(date(2023, 12, 25)));
        assert_eq!(date(2024, 2, 25).add_weeks(1), Some(date(2024, 3, 3)));
    }

    #[test]
    fn test_add_weeks_out_of_range_returns_none() {
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MAX), None);
        assert_eq!(date(2024, 1, 1).add_weeks(i64::MIN), None);
    }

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

    #[test]
    fn test_add_months_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_months(1), None);
        assert_eq!(date(2024, 13, 1).add_months(0), None);
        assert_eq!(date(2024, 1, 0).add_months(1), None);
        assert_eq!(date(2024, 1, 32).add_months(0), None);
        assert_eq!(date(2024, 2, 30).add_months(1), None);
        assert_eq!(date(2024, 4, 31).add_months(0), None);
    }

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

    #[test]
    fn test_add_years_invalid_input() {
        assert_eq!(date(2024, 0, 1).add_years(1), None);
        assert_eq!(date(2024, 13, 1).add_years(0), None);
        assert_eq!(date(2024, 1, 0).add_years(1), None);
        assert_eq!(date(2024, 2, 30).add_years(1), None);
        assert_eq!(date(2024, 4, 31).add_years(0), None);
    }

    #[test]
    fn test_add_years_out_of_range_returns_none() {
        assert_eq!(date(i32::MAX, 1, 1).add_years(1), None);
        assert_eq!(date(i32::MIN, 12, 31).add_years(-1), None);
        assert_eq!(date(2024, 1, 1).add_years(i32::MAX), None);
    }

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
}

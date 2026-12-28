//! 农历日历工具模块。
//!
//! 本模块基于 1900–2100 年（共 201 年）的农历数据表，提供公历日期与农历日期的相互换算：
//!
//! - [`Date`]：公历（阳历）日期；
//! - [`LunarDate`]：农历（阴历）日期，包含闰月标记；
//! - [`solar_to_lunar`]：公历转农历；
//! - [`lunar_to_solar`]：农历转公历；
//! - [`lunar_day_cn_name`]：农历日期转中文名称；
//! - [`lunar_month_cn_name`]：农历月份转中文名称；
//! - [`lunar_year_animal`]：农历年份转十二生肖。
//!
//! [`LunarDate`] 还提供 [`LunarDate::as_month_chinese`] 和
//! [`LunarDate::as_day_chinese`]，直接返回该日期对应的中文月份（含“闰”字）
//! 与中文日期名称。
//!
//! 公历转农历支持的输入范围为公历 1900-01-31（农历 1900 年正月初一）至
//! 2100-12-31；农历转公历要求农历年份在 1900–2100 之间，且换算结果不能超出
//! 2100-12-31。
//!
//! 所有可能失败的接口均返回 [`CalendarResult`]，错误类型为
//! [`CalendarError`]：
//!
//! - 公历日期年、月、日不合法：年份为 0 返回 [`CalendarError::InvalidYear`]，
//!   其余返回 [`CalendarError::InvalidDate`]；
//! - 公历年份不在 1900–2100 或农历年份不在 1900–2100：
//!   返回 [`CalendarError::YearOutOfRange`]；
//! - 公历日期早于 1900-01-31，或农历换算结果晚于 2100-12-31：
//!   返回 [`CalendarError::DateOutOfRange`]；
//! - 农历月份、日号或闰月标记不存在：返回 [`CalendarError::InvalidLunarDate`]；
//! - 农历月份、日号中文名称查询的参数越界：
//!   返回 [`CalendarError::ValueOutOfRange`]。
//!
//! # 示例
//!
//! ```
//! use aurora_toolkit_core::calendar::date::Date;
//! use aurora_toolkit_core::calendar::lunar_calendar::{solar_to_lunar, LunarDate};
//!
//! let lunar = solar_to_lunar(Date { year: 2024, month: 2, day: 10 }).unwrap();
//! assert_eq!(
//!     lunar,
//!     LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false }
//! );
//! ```

use super::civil::{civil_from_days, days_from_civil, days_in_solar_month};
use super::date::Date;
use super::error::{CalendarError, CalendarResult};
use std::fmt::{Display, Formatter};

/// 农历（阴历）日期。
///
/// - `year`：农历年份（1900–2100）；
/// - `month`：农历月份（1–12），闰月时表示被闰的月份，
///   例如“闰二月”用 `month = 2, is_leap_month = true` 表示；
/// - `day`：农历日（1–30）；
/// - `is_leap_month`：是否闰月。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::lunar_calendar::LunarDate;
///
/// let leap_month = LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true };
/// assert!(leap_month.is_leap_month);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    /// 农历年份
    pub year: i32,
    /// 农历月份，取值 1-12；闰月时表示被闰的月份
    pub month: u8,
    /// 农历日期，取值 1-30
    pub day: u8,
    /// 是否闰月
    pub is_leap_month: bool,
}

impl LunarDate {
    /// 返回农历月份的中文名称。
    ///
    /// 调用 [`lunar_month_cn_name`] 获取月份名称；若 `is_leap_month` 为 `true`，
    /// 会在名称前加上“闰”字。`month` 不在 1–12 范围内时返回
    /// [`CalendarError::ValueOutOfRange`]（`name` 为 `"lunar month"`）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::CalendarError;
    /// use aurora_toolkit_core::calendar::lunar_calendar::LunarDate;
    ///
    /// let normal = LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false };
    /// assert_eq!(normal.as_month_chinese().unwrap(), "正月");
    ///
    /// let leap = LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true };
    /// assert_eq!(leap.as_month_chinese().unwrap(), "闰二月");
    ///
    /// let invalid = LunarDate { year: 2024, month: 13, day: 1, is_leap_month: false };
    /// assert_eq!(
    ///     invalid.as_month_chinese(),
    ///     Err(CalendarError::ValueOutOfRange {
    ///         name: "lunar month",
    ///         value: 13,
    ///         min: 1,
    ///         max: 12,
    ///     })
    /// );
    /// ```
    pub fn as_month_chinese(&self) -> CalendarResult<String> {
        let name = lunar_month_cn_name(self.month)?;
        if self.is_leap_month {
            Ok(format!("闰{name}"))
        } else {
            Ok(name)
        }
    }

    /// 返回农历日期的中文名称。
    ///
    /// 调用 [`lunar_day_cn_name`] 将 `day` 转为“初一”“初二”……“三十”；
    /// `day` 不在 1–30 范围内时返回 [`CalendarError::ValueOutOfRange`]
    /// （`name` 为 `"lunar day"`）。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::CalendarError;
    /// use aurora_toolkit_core::calendar::lunar_calendar::LunarDate;
    ///
    /// let date = LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false };
    /// assert_eq!(date.as_day_chinese().unwrap(), "初一");
    ///
    /// let invalid = LunarDate { year: 2024, month: 1, day: 31, is_leap_month: false };
    /// assert_eq!(
    ///     invalid.as_day_chinese(),
    ///     Err(CalendarError::ValueOutOfRange {
    ///         name: "lunar day",
    ///         value: 31,
    ///         min: 1,
    ///         max: 30,
    ///     })
    /// );
    /// ```
    pub fn as_day_chinese(&self) -> CalendarResult<String> {
        lunar_day_cn_name(self.day)
    }
}

/// 以中文输出农历日期，例如 `2024年正月初一`、`2023年闰二月初一`。
///
/// 月份和日号能取到中文名时使用中文（闰月自动带“闰”前缀）；取不到时回退为
/// 数字加单位（如 `13月`、`31日`），便于调试非法字段。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::lunar_calendar::LunarDate;
///
/// let normal = LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false };
/// assert_eq!(normal.to_string(), "2024年正月初一");
///
/// let leap = LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true };
/// assert_eq!(leap.to_string(), "2023年闰二月初一");
/// ```
impl Display for LunarDate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        let month = self
            .as_month_chinese()
            .unwrap_or_else(|_| format!("{}月", self.month));
        let day = self
            .as_day_chinese()
            .unwrap_or_else(|_| format!("{}日", self.day));
        write!(formatter, "{}年{}{}", self.year, month, day)
    }
}

/// 农历信息表，采用二进制位存储，每年一个编码值，共 201 年（1900-2100）。
///
/// 位布局（从低位到高位）：
///
/// ```text
/// 位:  16      15 ................. 4   3 ... 0
///      |        |                   |   |
///      |        |                   |    └── 4位：闰月月份（0 表示无闰月）
///      |        └───────────────────┘
///      |        1-12 月天数：每位对应一个月，0=29天，1=30天
///      └── 闰月天数：1=30天，0=29天
/// ```
///
/// 示例：`0x04bd8`（1900年）
/// - 低 4 位 `0x8` → 闰八月
/// - 第 16 位 → 闰月天数
/// - 第 4~15 位 → 1-12 月各自的大小月
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2,
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977,
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970,
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950,
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557,
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0,
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0,
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6,
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570,
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x05ac0, 0x0ab60, 0x096d5, 0x092e0,
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5,
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930,
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530,
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45,
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0,
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0,
    0x092e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4,
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0,
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160,
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252,
    0x0d520,
];
const DAY_CN_FIRST: &[&str] = &["初", "十", "廿", "三"];
const DAY_CN_LAST: &[&str] = &["十", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
const MONTH_CN: &[&str] = &[
    "正月",
    "二月",
    "三月",
    "四月",
    "五月",
    "六月",
    "七月",
    "八月",
    "九月",
    "十月",
    "十一月",
    "十二月",
];
const ANIMALS: &[&str] = &[
    "鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪",
];

/// 计算农历偏移量时使用的基准日：公历 1900-01-30。
///
/// 农历 1900 年正月初一是公历 1900-01-31，因此以 01-30 为基准日时，
/// 偏移量是从正月初一（01-31）开始按 1 计数的：01-31 对应偏移量 1。
const BASE_DATE: Date = Date {
    year: 1900,
    month: 1,
    day: 30,
};

/// 农历表覆盖的起始年份（含）
const YEAR_START: i32 = 1900;

/// 农历表覆盖的结束年份（含），对应 `LUNAR_INFO` 的最后一个下标
const YEAR_END: i32 = 2100;

/// 校验公历日期的年、月、日是否在合法范围内。
///
/// 年份限制在 `YEAR_START..=YEAR_END`（1900–2100），月份限制在 1–12，
/// 日期不能超过该年该月的实际天数。
fn is_valid_solar(solar: Date) -> bool {
    if solar.year < YEAR_START || solar.year > YEAR_END {
        return false;
    }
    if !(1..=12).contains(&solar.month) {
        return false;
    }
    let max_day = days_in_solar_month(solar.year, solar.month);
    solar.day >= 1 && solar.day <= max_day
}

/// 计算公历日期相对基准日 1900-01-30 的天数偏移。
///
/// 农历 1900 年正月初一是公历 1900-01-31，所以返回值从 1 开始：
/// 1900-01-31 返回 `Some(1)`（对应农历 1900 年正月初一），此后逐日递增。
///
/// # 返回值
///
/// - `Some(n)`：距离基准日的天数；
/// - `None`：公历日期非法、早于基准日，或年份超出 1900–2100 范围。
fn solar_day_offset(solar: Date) -> Option<u32> {
    if !is_valid_solar(solar) {
        return None;
    }

    let target = days_from_civil(solar.year, solar.month as u32, solar.day as u32);
    let base = days_from_civil(BASE_DATE.year, BASE_DATE.month as u32, BASE_DATE.day as u32);
    let delta = target - base;
    if delta <= 0 { None } else { Some(delta as u32) }
}

/// 获取农历某年的闰月月份，`0` 表示该年没有闰月。
///
/// `lunar_year` 必须在 `YEAR_START..=YEAR_END` 范围内。
fn lunar_leap_month(lunar_year: i32) -> u8 {
    let idx = (lunar_year - YEAR_START) as usize;
    (LUNAR_INFO[idx] & 0xf) as u8
}

/// 计算农历某年闰月的天数。
///
/// 该年没有闰月时返回 0；有闰月时由数据表第 16 位（`0x10000`）决定是 30 天还是 29 天。
fn lunar_leap_month_days(lunar_year: i32) -> u32 {
    if lunar_leap_month(lunar_year) == 0 {
        return 0;
    }
    let idx = (lunar_year - YEAR_START) as usize;
    if (LUNAR_INFO[idx] & 0x10000) != 0 {
        30
    } else {
        29
    }
}

/// 计算农历某年某个常规月（非闰月）的天数。
///
/// 数据表中该月对应的位为 `0x10000 >> lunar_month`：
/// 该位为 1 表示 30 天，为 0 表示 29 天。`lunar_month` 取值为 1–12。
fn lunar_days_in_month(lunar_year: i32, lunar_month: u8) -> u32 {
    let idx = (lunar_year - YEAR_START) as usize;
    if (LUNAR_INFO[idx] & (0x10000 >> lunar_month)) == 0 {
        29
    } else {
        30
    }
}
/// 计算农历某年的总天数。
///
/// 由 12 个常规月（每月 29 或 30 天）加上可能存在的闰月天数组成。
/// 实现上以 348 天（12 × 29 天）为基数，再逐位统计 30 天的月份。
fn lunar_days_in_year(lunar_year: i32) -> u32 {
    let idx = (lunar_year - YEAR_START) as usize;
    let mut sum = 348u32;
    let mut i = 0x8000u32;
    while i > 0x8 {
        if LUNAR_INFO[idx] & i != 0 {
            sum += 1;
        }
        i >>= 1;
    }
    sum + lunar_leap_month_days(lunar_year)
}

/// 将公历日期转换为农历日期。
///
/// 支持的输入范围为农历表覆盖的 1900–2100 年，且公历日期不能早于
/// 农历 1900 年正月初一对应的公历 1900-01-31。
///
/// # 参数
///
/// - `solar`：要转换的公历日期。
///
/// # 返回值
///
/// - `Ok(LunarDate)`：转换成功；
/// - `Err(CalendarError::InvalidYear)`：公历年份为 0；
/// - `Err(CalendarError::InvalidDate)`：公历月、日不合法；
/// - `Err(CalendarError::YearOutOfRange)`：公历年份不在 1900–2100 范围内；
/// - `Err(CalendarError::DateOutOfRange)`：公历日期早于 1900-01-31；
/// - `Err(CalendarError::DataError)`：内部日偏移计算异常。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::date::Date;
/// use aurora_toolkit_core::calendar::lunar_calendar::{solar_to_lunar, LunarDate};
///
/// let lunar = solar_to_lunar(Date { year: 2021, month: 12, day: 1 }).unwrap();
/// assert_eq!(
///     lunar,
///     LunarDate { year: 2021, month: 10, day: 27, is_leap_month: false }
/// );
///
/// let error = solar_to_lunar(Date { year: 2024, month: 1, day: 32 }).unwrap_err();
/// assert_eq!(
///     error,
///     CalendarError::InvalidDate { year: 2024, month: 1, day: 32 }
/// );
/// ```
pub fn solar_to_lunar(solar: Date) -> CalendarResult<LunarDate> {
    // 0. 先校验公历日期本身：年份 0 非法，其余按公历规则校验月、日
    if solar.year == 0 {
        return Err(CalendarError::InvalidYear { year: 0 });
    }
    if !solar.is_valid() {
        return Err(CalendarError::InvalidDate {
            year: solar.year,
            month: solar.month,
            day: solar.day,
        });
    }
    if solar.year < YEAR_START || solar.year > YEAR_END {
        return Err(CalendarError::YearOutOfRange {
            year: i64::from(solar.year),
            min: i64::from(YEAR_START),
            max: i64::from(YEAR_END),
        });
    }
    // 年份已确定在 1900–2100 内，此时早于 1900-01-31 的只可能是 1900 年 1 月
    if (solar.year, solar.month, solar.day) < (YEAR_START, 1u8, 31u8) {
        return Err(CalendarError::DateOutOfRange {
            year: solar.year,
            month: solar.month,
            day: solar.day,
        });
    }

    // 1. 先把公历日期换算成相对基准日的天数偏移（1-based）
    let mut off_set = solar_day_offset(solar).ok_or(CalendarError::DataError {
        context: "lunar calendar solar offset",
    })?;
    let mut lunar_year = YEAR_START;
    // 2. 逐年减去农历年的总天数，定位目标日期所属的农历年
    for year in YEAR_START..=YEAR_END {
        let day_of_year = lunar_days_in_year(year);
        if day_of_year >= off_set {
            lunar_year = year;
            break;
        }
        off_set -= day_of_year;
    }

    let leap_month = lunar_leap_month(lunar_year);

    // 3. 逐月减去月天数，定位所属的农历月；
    //    有闰月的年份共 13 个月，闰月紧跟在同名的常规月之后
    let mut month_of_year = 1;
    let month_total = if leap_month == 0 { 12u8 } else { 13u8 };
    for month in 1..=month_total {
        month_of_year = month;
        let days = if leap_month == 0 || month <= leap_month {
            // 无农闰月，或者还没到闰月
            lunar_days_in_month(lunar_year, month)
        } else if month == (leap_month + 1) {
            lunar_leap_month_days(lunar_year)
        } else {
            lunar_days_in_month(lunar_year, month - 1)
        };
        if days >= off_set {
            break;
        }
        off_set -= days;
    }

    // 4. 把“该年的第几个月”换算成真实的农历月份和闰月标记：
    //    第 leap_month + 1 个月是闰月（月份取 leap_month），
    //    再往后的常规月需要把月份减 1
    let (is_leap, month_of_year) = if leap_month != 0 {
        if month_of_year == (leap_month + 1) {
            (true, month_of_year - 1)
        } else if month_of_year > (leap_month + 1) {
            (false, month_of_year - 1)
        } else {
            (false, month_of_year)
        }
    } else {
        (false, month_of_year)
    };

    // 5. 此时 off_set 即该月内的第几天
    let x = LunarDate {
        year: lunar_year,
        month: month_of_year,
        day: off_set as u8,
        is_leap_month: is_leap,
    };
    Ok(x)
}

/// 计算农历日期相对基准日 1900-01-30 的天数偏移。
///
/// 农历 1900 年正月初一（公历 1900-01-31）对应偏移量 1，此后逐日递增；
/// 对同一个日期，本函数的返回值与 [`solar_day_offset`] 一致。
///
/// # 返回值
///
/// - `Some(n)`：农历日期合法时相对基准日的天数偏移；
/// - `None`：年份不在 `YEAR_START..=YEAR_END` 范围内、月份不在 1–12 范围内、
///   日期不在该农历月实际天数内，或者 `is_leap_month` 为 `true` 但该月不是
///   对应年份的闰月。
fn lunar_day_offset(lunar: LunarDate) -> Option<u32> {
    if lunar.year < YEAR_START || lunar.year > YEAR_END {
        return None;
    }
    if !(1..=12).contains(&lunar.month) {
        return None;
    }

    let leap_month = lunar_leap_month(lunar.year);
    if lunar.is_leap_month && leap_month != lunar.month {
        return None;
    }
    let days_in_month = if lunar.is_leap_month {
        lunar_leap_month_days(lunar.year)
    } else {
        lunar_days_in_month(lunar.year, lunar.month)
    };
    if lunar.day == 0 || lunar.day as u32 > days_in_month {
        return None;
    }

    let mut off_set = 0u32;
    for year in YEAR_START..lunar.year {
        off_set += lunar_days_in_year(year);
    }

    for month in 1..lunar.month {
        off_set += lunar_days_in_month(lunar.year, month);
    }

    if leap_month > 0 {
        if leap_month < lunar.month {
            off_set += lunar_leap_month_days(lunar.year);
        } else if leap_month == lunar.month && lunar.is_leap_month {
            off_set += lunar_days_in_month(lunar.year, lunar.month);
        }
    }

    off_set += lunar.day as u32;
    Some(off_set)
}

/// 将农历日期转换为公历日期。
///
/// 支持的农历年份范围为 1900–2100；输入的月份、日期以及闰月标记必须对应
/// 一个真实存在的农历日期，换算后的公历日期也不能晚于 2100-12-31。
///
/// # 参数
///
/// - `lunar`：要转换的农历日期。
///
/// # 返回值
///
/// - `Ok(Date)`：转换成功；
/// - `Err(CalendarError::YearOutOfRange)`：农历年份不在 1900–2100 范围内；
/// - `Err(CalendarError::InvalidLunarDate)`：农历月、日或闰月标记不对应
///   真实存在的农历日期；
/// - `Err(CalendarError::DateOutOfRange)`：换算出的公历日期晚于 2100-12-31，
///   错误字段为换算所得的 `(year, month, day)`；
/// - `Err(CalendarError::DataError)`：内部日期换算异常。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::date::Date;
/// use aurora_toolkit_core::calendar::lunar_calendar::{lunar_to_solar, LunarDate};
///
/// let solar = lunar_to_solar(LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false }).unwrap();
/// assert_eq!(
///     solar,
///     Date { year: 2024, month: 2, day: 10 }
/// );
///
/// // 闰月日期也可以往返转换
/// let solar = lunar_to_solar(LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true }).unwrap();
/// assert_eq!(
///     solar,
///     Date { year: 2023, month: 3, day: 22 }
/// );
///
/// // 不存在的农历日期返回错误
/// let error = lunar_to_solar(LunarDate { year: 2024, month: 1, day: 30, is_leap_month: false }).unwrap_err();
/// assert_eq!(
///     error,
///     CalendarError::InvalidLunarDate { year: 2024, month: 1, day: 30, is_leap_month: false }
/// );
/// ```
pub fn lunar_to_solar(lunar: LunarDate) -> CalendarResult<Date> {
    if lunar.year < YEAR_START || lunar.year > YEAR_END {
        return Err(CalendarError::YearOutOfRange {
            year: i64::from(lunar.year),
            min: i64::from(YEAR_START),
            max: i64::from(YEAR_END),
        });
    }

    let off_set = lunar_day_offset(lunar).ok_or(CalendarError::InvalidLunarDate {
        year: lunar.year,
        month: lunar.month,
        day: lunar.day,
        is_leap_month: lunar.is_leap_month,
    })?;
    let base_days = days_from_civil(BASE_DATE.year, BASE_DATE.month as u32, BASE_DATE.day as u32);

    let (year, month, day) =
        civil_from_days(base_days + off_set as i64).ok_or(CalendarError::DataError {
            context: "lunar calendar conversion",
        })?;
    if (year, month, day) > (YEAR_END, 12u8, 31u8) {
        return Err(CalendarError::DateOutOfRange { year, month, day });
    }

    Ok(Date { year, month, day })
}

/// 将农历日期（1–30）转换为中文名称。
///
/// 返回“初一”“初二”……“初十”……“二十”……“三十”；日期不在 1–30 范围内时
/// 返回 [`CalendarError::ValueOutOfRange`]（`name` 为 `"lunar day"`）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::lunar_calendar::lunar_day_cn_name;
///
/// assert_eq!(lunar_day_cn_name(1).unwrap(), "初一");
/// assert_eq!(lunar_day_cn_name(15).unwrap(), "十五");
/// assert_eq!(lunar_day_cn_name(20).unwrap(), "二十");
/// assert_eq!(
///     lunar_day_cn_name(0),
///     Err(CalendarError::ValueOutOfRange {
///         name: "lunar day",
///         value: 0,
///         min: 1,
///         max: 30,
///     })
/// );
/// ```
pub fn lunar_day_cn_name(day: u8) -> CalendarResult<String> {
    match day {
        10 => Ok("初十".to_string()),
        20 => Ok("二十".to_string()),
        30 => Ok("三十".to_string()),
        1..=29 => Ok(format!(
            "{}{}",
            DAY_CN_FIRST[(day / 10) as usize],
            DAY_CN_LAST[(day % 10) as usize]
        )),
        _ => Err(CalendarError::ValueOutOfRange {
            name: "lunar day",
            value: i64::from(day),
            min: 1,
            max: 30,
        }),
    }
}

/// 将农历月份（1–12）转换为中文名称。
///
/// 返回“正月”“二月”……“十二月”；月份不在 1–12 范围内时返回
/// [`CalendarError::ValueOutOfRange`]（`name` 为 `"lunar month"`）。
/// 本函数只返回常规月份名称，不包含闰月前缀；闰月可结合
/// [`LunarDate::is_leap_month`] 自行添加“闰”字。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::lunar_calendar::lunar_month_cn_name;
///
/// assert_eq!(lunar_month_cn_name(1).unwrap(), "正月");
/// assert_eq!(lunar_month_cn_name(12).unwrap(), "十二月");
/// assert_eq!(
///     lunar_month_cn_name(13),
///     Err(CalendarError::ValueOutOfRange {
///         name: "lunar month",
///         value: 13,
///         min: 1,
///         max: 12,
///     })
/// );
/// ```
pub fn lunar_month_cn_name(month: u8) -> CalendarResult<String> {
    match month {
        1..=12 => Ok(MONTH_CN[month as usize - 1].to_string()),
        _ => Err(CalendarError::ValueOutOfRange {
            name: "lunar month",
            value: i64::from(month),
            min: 1,
            max: 12,
        }),
    }
}

/// 返回农历年份对应的十二生肖。
///
/// 生肖按年份循环计算，支持任意 `i32` 年份。例如 1900 年、1984 年为鼠年，
/// 2024 年为龙年。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::lunar_calendar::lunar_year_animal;
///
/// assert_eq!(lunar_year_animal(2024), "龙");
/// assert_eq!(lunar_year_animal(1984), "鼠");
/// ```
pub fn lunar_year_animal(year: i32) -> &'static str {
    // 使用 i64 计算，避免 i32::MIN - 4 溢出
    let idx = (i64::from(year) - 4).rem_euclid(12) as usize;
    ANIMALS[idx]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date::Date;

    /// Display 输出中文农历日期；非法月份或日号回退为数字加单位。
    #[test]
    fn test_display() {
        assert_eq!(lunar(2024, 1, 1, false).to_string(), "2024年正月初一");
        assert_eq!(lunar(2023, 2, 1, true).to_string(), "2023年闰二月初一");
        assert_eq!(lunar(2024, 12, 30, false).to_string(), "2024年十二月三十");
        // 非法字段回退为数字加单位
        assert_eq!(
            LunarDate {
                year: 2024,
                month: 13,
                day: 1,
                is_leap_month: false
            }
            .to_string(),
            "2024年13月初一"
        );
        assert_eq!(
            LunarDate {
                year: 2024,
                month: 1,
                day: 31,
                is_leap_month: false
            }
            .to_string(),
            "2024年正月31日"
        );
    }

    fn solar(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    fn lunar(year: i32, month: u8, day: u8, is_leap_month: bool) -> LunarDate {
        LunarDate {
            year,
            month,
            day,
            is_leap_month,
        }
    }

    fn assert_solar_to_lunar(solar_date: Date, expected: LunarDate) {
        let actual = solar_to_lunar(solar_date).unwrap();
        assert_eq!(
            actual, expected,
            "{:04}-{:02}-{:02} 转换结果不符合预期",
            solar_date.year, solar_date.month, solar_date.day
        );
    }

    fn assert_lunar_to_solar(lunar_date: LunarDate, expected: Date) {
        let actual = lunar_to_solar(lunar_date).unwrap();
        assert_eq!(
            actual, expected,
            "{:04}-{:02}-{:02}（闰月: {}）转换结果不符合预期",
            lunar_date.year, lunar_date.month, lunar_date.day, lunar_date.is_leap_month
        );
    }

    #[test]
    fn test_is_valid_solar() {
        assert!(is_valid_solar(solar(1900, 1, 31)));
        assert!(is_valid_solar(solar(2000, 2, 29)));
        assert!(is_valid_solar(solar(2024, 2, 29)));
        assert!(is_valid_solar(solar(2100, 12, 31)));

        // 年份越界
        assert!(!is_valid_solar(solar(1899, 12, 31)));
        assert!(!is_valid_solar(solar(2101, 1, 1)));

        // 月份越界
        assert!(!is_valid_solar(solar(2024, 0, 1)));
        assert!(!is_valid_solar(solar(2024, 13, 1)));

        // 日期越界
        assert!(!is_valid_solar(solar(2024, 1, 0)));
        assert!(!is_valid_solar(solar(2024, 1, 32)));
        assert!(!is_valid_solar(solar(2023, 2, 29)));
        assert!(!is_valid_solar(solar(1900, 2, 29)));
        assert!(!is_valid_solar(solar(2100, 2, 29)));
        assert!(!is_valid_solar(solar(2024, 4, 31)));
    }

    #[test]
    fn test_lunar_day_total() {
        assert!(solar_day_offset(solar(1900, 1, 31)).is_some());
        assert_eq!(
            solar_day_offset(solar(1900, 2, 1)).unwrap()
                - solar_day_offset(solar(1900, 1, 31)).unwrap(),
            1
        );
        assert!(solar_day_offset(solar(2100, 12, 31)).is_some());

        // 农历 1900 年正月初一（公历 1900-01-31）之前没有数据
        for day in 1..=29 {
            assert_eq!(solar_day_offset(solar(1900, 1, day)), None);
        }

        // 非法日期
        assert_eq!(solar_day_offset(solar(1900, 2, 29)), None);
        assert_eq!(solar_day_offset(solar(1899, 12, 31)), None);
        assert_eq!(solar_day_offset(solar(2101, 1, 1)), None);
        assert_eq!(solar_day_offset(solar(2024, 13, 1)), None);
        assert_eq!(solar_day_offset(solar(2024, 1, 0)), None);
    }

    #[test]
    fn test_lunar_leap_month() {
        assert_eq!(lunar_leap_month(1900), 8);
        assert_eq!(lunar_leap_month(2017), 6);
        assert_eq!(lunar_leap_month(2020), 4);
        assert_eq!(lunar_leap_month(2023), 2);
        assert_eq!(lunar_leap_month(2024), 0);
        assert_eq!(lunar_leap_month(2025), 6);
        assert_eq!(lunar_leap_month(2033), 11);
        assert_eq!(lunar_leap_month(2100), 0);
    }

    #[test]
    fn test_lunar_leap_month_total() {
        // 有闰月，闰月为 29 天
        assert_eq!(lunar_leap_month_days(1900), 29);
        assert_eq!(lunar_leap_month_days(2020), 29);
        assert_eq!(lunar_leap_month_days(2023), 29);
        assert_eq!(lunar_leap_month_days(2033), 29);

        // 有闰月，闰月为 30 天
        assert_eq!(lunar_leap_month_days(2017), 30);

        // 没有闰月
        assert_eq!(lunar_leap_month_days(2024), 0);
        assert_eq!(lunar_leap_month_days(2100), 0);
    }

    #[test]
    fn test_lunar_month_day_total() {
        let year_2023 = [29, 30, 29, 30, 30, 29, 30, 30, 29, 30, 29, 30];
        for (index, expected) in year_2023.iter().enumerate() {
            assert_eq!(lunar_days_in_month(2023, (index + 1) as u8), *expected);
        }

        let year_2024 = [29, 30, 29, 29, 30, 29, 30, 30, 29, 30, 30, 29];
        for (index, expected) in year_2024.iter().enumerate() {
            assert_eq!(lunar_days_in_month(2024, (index + 1) as u8), *expected);
        }

        assert_eq!(lunar_days_in_month(1900, 1), 29);
        assert_eq!(lunar_days_in_month(1900, 2), 30);
        assert_eq!(lunar_days_in_month(2100, 1), 30);
        assert_eq!(lunar_days_in_month(2100, 12), 29);
    }

    #[test]
    fn test_lunar_year_day_total() {
        assert_eq!(lunar_days_in_year(1900), 384);
        assert_eq!(lunar_days_in_year(2017), 384);
        assert_eq!(lunar_days_in_year(2020), 384);
        assert_eq!(lunar_days_in_year(2023), 384);
        assert_eq!(lunar_days_in_year(2024), 354);
        assert_eq!(lunar_days_in_year(2025), 384);
        assert_eq!(lunar_days_in_year(2100), 354);
    }

    #[test]
    fn test_solar_to_lunar_known_dates() {
        // 农历正月初一（春节）
        assert_solar_to_lunar(solar(1900, 1, 31), lunar(1900, 1, 1, false));
        assert_solar_to_lunar(solar(1950, 2, 17), lunar(1950, 1, 1, false));
        assert_solar_to_lunar(solar(1984, 2, 2), lunar(1984, 1, 1, false));
        assert_solar_to_lunar(solar(2000, 2, 5), lunar(2000, 1, 1, false));
        assert_solar_to_lunar(solar(2020, 1, 25), lunar(2020, 1, 1, false));
        assert_solar_to_lunar(solar(2023, 1, 22), lunar(2023, 1, 1, false));
        assert_solar_to_lunar(solar(2024, 2, 10), lunar(2024, 1, 1, false));
        assert_solar_to_lunar(solar(2025, 1, 29), lunar(2025, 1, 1, false));
        assert_solar_to_lunar(solar(2033, 1, 31), lunar(2033, 1, 1, false));
        assert_solar_to_lunar(solar(2049, 2, 2), lunar(2049, 1, 1, false));

        // 普通日期
        assert_solar_to_lunar(solar(1901, 1, 1), lunar(1900, 11, 11, false));
        assert_solar_to_lunar(solar(2021, 12, 1), lunar(2021, 10, 27, false));
        assert_solar_to_lunar(solar(2024, 2, 20), lunar(2024, 1, 11, false));
        assert_solar_to_lunar(solar(2024, 6, 1), lunar(2024, 4, 25, false));
        assert_solar_to_lunar(solar(2099, 12, 31), lunar(2099, 11, 20, false));
        assert_solar_to_lunar(solar(2100, 1, 1), lunar(2099, 11, 21, false));
    }

    #[test]
    fn test_solar_to_lunar_leap_month_start() {
        assert_solar_to_lunar(solar(2017, 7, 23), lunar(2017, 6, 1, true));
        assert_solar_to_lunar(solar(2020, 4, 23), lunar(2020, 4, 1, false));
        assert_solar_to_lunar(solar(2020, 5, 23), lunar(2020, 4, 1, true));
        assert_solar_to_lunar(solar(2023, 3, 22), lunar(2023, 2, 1, true));
        assert_solar_to_lunar(solar(2023, 4, 1), lunar(2023, 2, 11, true));
        assert_solar_to_lunar(solar(2023, 4, 20), lunar(2023, 3, 1, false));
        assert_solar_to_lunar(solar(2033, 12, 31), lunar(2033, 11, 10, true));
    }

    #[test]
    fn test_solar_to_lunar_lunar_month_last_day() {
        // 农历每月的最后一天不能变成下个月 0 日
        assert_solar_to_lunar(solar(1900, 2, 28), lunar(1900, 1, 29, false));
        assert_solar_to_lunar(solar(2017, 7, 22), lunar(2017, 6, 29, false));
        assert_solar_to_lunar(solar(2017, 8, 21), lunar(2017, 6, 30, true));
        assert_solar_to_lunar(solar(2020, 6, 20), lunar(2020, 4, 29, true));
        assert_solar_to_lunar(solar(2023, 3, 21), lunar(2023, 2, 30, false));
        assert_solar_to_lunar(solar(2023, 4, 19), lunar(2023, 2, 29, true));
        assert_solar_to_lunar(solar(2024, 2, 9), lunar(2023, 12, 30, false));
        assert_solar_to_lunar(solar(2100, 2, 8), lunar(2099, 12, 30, false));
        assert_solar_to_lunar(solar(2100, 12, 30), lunar(2100, 11, 30, false));
    }

    #[test]
    fn test_solar_to_lunar_range_end() {
        // 农历表最后一年 2100 年必须能够正常转换
        assert_solar_to_lunar(solar(2100, 2, 9), lunar(2100, 1, 1, false));
        assert_solar_to_lunar(solar(2100, 12, 31), lunar(2100, 12, 1, false));
    }

    #[test]
    fn test_solar_to_lunar_base_date_boundary() {
        // 1900-01-30 早于农历 1900 年正月初一（公历 1900-01-31），返回日期越界
        assert_eq!(
            solar_to_lunar(solar(1900, 1, 30)),
            Err(CalendarError::DateOutOfRange {
                year: 1900,
                month: 1,
                day: 30,
            })
        );
        assert_solar_to_lunar(solar(1900, 1, 31), lunar(1900, 1, 1, false));
    }

    #[test]
    fn test_solar_to_lunar_invalid_input() {
        // 年份越界
        assert_eq!(
            solar_to_lunar(solar(1899, 12, 31)),
            Err(CalendarError::YearOutOfRange {
                year: 1899,
                min: 1900,
                max: 2100,
            })
        );
        assert_eq!(
            solar_to_lunar(solar(2101, 1, 1)),
            Err(CalendarError::YearOutOfRange {
                year: 2101,
                min: 1900,
                max: 2100,
            })
        );

        // 年份 0 非法
        assert_eq!(
            solar_to_lunar(solar(0, 1, 1)),
            Err(CalendarError::InvalidYear { year: 0 })
        );

        // 月份越界
        assert_eq!(
            solar_to_lunar(solar(2024, 0, 1)),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 0,
                day: 1,
            })
        );
        assert_eq!(
            solar_to_lunar(solar(2024, 13, 1)),
            Err(CalendarError::InvalidDate {
                year: 2024,
                month: 13,
                day: 1,
            })
        );

        // 日期越界
        for (year, month, day) in [
            (2024, 1, 0),
            (2024, 1, 32),
            (2023, 2, 29),
            (1900, 2, 29),
            (2100, 2, 29),
            (2024, 4, 31),
        ] {
            assert_eq!(
                solar_to_lunar(solar(year, month, day)),
                Err(CalendarError::InvalidDate { year, month, day })
            );
        }

        // 在农历数据表覆盖范围之前
        assert_eq!(
            solar_to_lunar(solar(1900, 1, 1)),
            Err(CalendarError::DateOutOfRange {
                year: 1900,
                month: 1,
                day: 1,
            })
        );
        assert_eq!(
            solar_to_lunar(solar(1900, 1, 29)),
            Err(CalendarError::DateOutOfRange {
                year: 1900,
                month: 1,
                day: 29,
            })
        );
    }

    #[test]
    fn test_all_supported_dates_convert_to_valid_lunar_date() {
        let mut checked = 0usize;
        for year in 1900..=2100 {
            for month in 1..=12u8 {
                for day in 1..=days_in_solar_month(year, month) {
                    // 起点为农历 1900 年正月初一对应的公历 1900-01-31
                    if (year, month, day) < (1900, 1, 31) {
                        continue;
                    }
                    let result = solar_to_lunar(solar(year, month, day)).unwrap_or_else(|error| {
                        panic!("{year:04}-{month:02}-{day:02} 应能转换: {error}")
                    });
                    // 公历 year 年对应的农历年份只能是 year（春节后）或 year - 1（春节前）
                    assert!(
                        (result.year == year || result.year == year - 1)
                            && (1..=12).contains(&result.month)
                            && (1..=30).contains(&result.day),
                        "{year:04}-{month:02}-{day:02} 的转换结果非法: {result:?}"
                    );
                    let round_trip = lunar_to_solar(result).unwrap_or_else(|error| {
                        panic!("{year:04}-{month:02}-{day:02} 无法转换回公历: {error}")
                    });
                    assert_eq!(
                        round_trip,
                        solar(year, month, day),
                        "{year:04}-{month:02}-{day:02} 往返转换结果不一致"
                    );
                    checked += 1;
                }
            }
        }
        // 1900-01-31 至 2100-12-31 共 73384 天
        assert_eq!(checked, 73384);
    }

    #[test]
    fn test_lunar_day_offset() {
        assert_eq!(lunar_day_offset(lunar(1900, 1, 1, false)), Some(1));
        assert_eq!(lunar_day_offset(lunar(1900, 1, 2, false)), Some(2));
        assert_eq!(lunar_day_offset(lunar(2024, 1, 1, false)), Some(45301));
        assert_eq!(lunar_day_offset(lunar(2023, 2, 1, false)), Some(44946));
        assert_eq!(lunar_day_offset(lunar(2023, 2, 1, true)), Some(44976));
        assert_eq!(lunar_day_offset(lunar(2023, 3, 1, false)), Some(45005));
        assert_eq!(lunar_day_offset(lunar(2017, 6, 1, true)), Some(42908));
        assert_eq!(lunar_day_offset(lunar(2017, 6, 30, true)), Some(42937));
        assert_eq!(lunar_day_offset(lunar(2020, 4, 1, true)), Some(43943));
        assert_eq!(lunar_day_offset(lunar(2100, 12, 1, false)), Some(73384));

        // 连续的农历日期，偏移量逐日递增 1
        assert_eq!(
            lunar_day_offset(lunar(2024, 1, 2, false)),
            lunar_day_offset(lunar(2024, 1, 1, false)).map(|offset| offset + 1)
        );
        assert_eq!(
            lunar_day_offset(lunar(2023, 2, 2, true)),
            lunar_day_offset(lunar(2023, 2, 1, true)).map(|offset| offset + 1)
        );

        // 年、月、日越界
        assert_eq!(lunar_day_offset(lunar(1899, 1, 1, false)), None);
        assert_eq!(lunar_day_offset(lunar(2101, 1, 1, false)), None);
        assert_eq!(lunar_day_offset(lunar(2024, 0, 1, false)), None);
        assert_eq!(lunar_day_offset(lunar(2024, 13, 1, false)), None);
        assert_eq!(lunar_day_offset(lunar(2024, 1, 0, false)), None);
        assert_eq!(lunar_day_offset(lunar(2024, 1, 30, false)), None);
        assert_eq!(lunar_day_offset(lunar(2023, 2, 30, true)), None);

        // 闰月标记与年份不匹配
        assert_eq!(lunar_day_offset(lunar(2024, 1, 1, true)), None);
        assert_eq!(lunar_day_offset(lunar(2023, 3, 1, true)), None);
    }

    #[test]
    fn test_lunar_to_solar_known_dates() {
        assert_lunar_to_solar(lunar(1900, 1, 1, false), solar(1900, 1, 31));
        assert_lunar_to_solar(lunar(1950, 1, 1, false), solar(1950, 2, 17));
        assert_lunar_to_solar(lunar(1984, 1, 1, false), solar(1984, 2, 2));
        assert_lunar_to_solar(lunar(2000, 1, 1, false), solar(2000, 2, 5));
        assert_lunar_to_solar(lunar(2020, 1, 1, false), solar(2020, 1, 25));
        assert_lunar_to_solar(lunar(2023, 1, 1, false), solar(2023, 1, 22));
        assert_lunar_to_solar(lunar(2024, 1, 1, false), solar(2024, 2, 10));

        assert_lunar_to_solar(lunar(1900, 11, 11, false), solar(1901, 1, 1));
        assert_lunar_to_solar(lunar(2021, 10, 27, false), solar(2021, 12, 1));
        assert_lunar_to_solar(lunar(2024, 1, 11, false), solar(2024, 2, 20));
        assert_lunar_to_solar(lunar(2024, 4, 25, false), solar(2024, 6, 1));
        assert_lunar_to_solar(lunar(2099, 11, 20, false), solar(2099, 12, 31));
        assert_lunar_to_solar(lunar(2099, 11, 21, false), solar(2100, 1, 1));
        assert_lunar_to_solar(lunar(2100, 1, 1, false), solar(2100, 2, 9));
        assert_lunar_to_solar(lunar(2100, 11, 30, false), solar(2100, 12, 30));
        assert_lunar_to_solar(lunar(2100, 12, 1, false), solar(2100, 12, 31));
    }

    #[test]
    fn test_lunar_to_solar_leap_month() {
        assert_lunar_to_solar(lunar(2017, 6, 1, true), solar(2017, 7, 23));
        assert_lunar_to_solar(lunar(2017, 6, 30, true), solar(2017, 8, 21));
        assert_lunar_to_solar(lunar(2017, 6, 29, false), solar(2017, 7, 22));

        assert_lunar_to_solar(lunar(2020, 4, 1, false), solar(2020, 4, 23));
        assert_lunar_to_solar(lunar(2020, 4, 1, true), solar(2020, 5, 23));
        assert_lunar_to_solar(lunar(2020, 4, 29, true), solar(2020, 6, 20));
        assert_lunar_to_solar(lunar(2020, 5, 1, false), solar(2020, 6, 21));

        assert_lunar_to_solar(lunar(2023, 2, 1, false), solar(2023, 2, 20));
        assert_lunar_to_solar(lunar(2023, 2, 1, true), solar(2023, 3, 22));
        assert_lunar_to_solar(lunar(2023, 2, 11, true), solar(2023, 4, 1));
        assert_lunar_to_solar(lunar(2023, 2, 29, true), solar(2023, 4, 19));
        assert_lunar_to_solar(lunar(2023, 3, 1, false), solar(2023, 4, 20));

        assert_lunar_to_solar(lunar(2033, 11, 10, true), solar(2033, 12, 31));
    }

    #[test]
    fn test_lunar_to_solar_month_last_day() {
        assert_lunar_to_solar(lunar(1900, 1, 29, false), solar(1900, 2, 28));
        assert_lunar_to_solar(lunar(2023, 2, 30, false), solar(2023, 3, 21));
        assert_lunar_to_solar(lunar(2023, 2, 29, true), solar(2023, 4, 19));
        assert_lunar_to_solar(lunar(2023, 12, 30, false), solar(2024, 2, 9));
        assert_lunar_to_solar(lunar(2099, 12, 30, false), solar(2100, 2, 8));
        assert_lunar_to_solar(lunar(2100, 11, 30, false), solar(2100, 12, 30));
        assert_lunar_to_solar(lunar(2100, 12, 1, false), solar(2100, 12, 31));
    }

    #[test]
    fn test_lunar_to_solar_invalid_input() {
        // 年份越界
        assert_eq!(
            lunar_to_solar(lunar(1899, 1, 1, false)),
            Err(CalendarError::YearOutOfRange {
                year: 1899,
                min: 1900,
                max: 2100,
            })
        );
        assert_eq!(
            lunar_to_solar(lunar(2101, 1, 1, false)),
            Err(CalendarError::YearOutOfRange {
                year: 2101,
                min: 1900,
                max: 2100,
            })
        );

        // 月份越界
        assert_eq!(
            lunar_to_solar(lunar(2024, 0, 1, false)),
            Err(CalendarError::InvalidLunarDate {
                year: 2024,
                month: 0,
                day: 1,
                is_leap_month: false,
            })
        );
        assert_eq!(
            lunar_to_solar(lunar(2024, 13, 1, false)),
            Err(CalendarError::InvalidLunarDate {
                year: 2024,
                month: 13,
                day: 1,
                is_leap_month: false,
            })
        );

        // 日期越界
        assert_eq!(
            lunar_to_solar(lunar(2024, 1, 0, false)),
            Err(CalendarError::InvalidLunarDate {
                year: 2024,
                month: 1,
                day: 0,
                is_leap_month: false,
            })
        );
        assert_eq!(
            lunar_to_solar(lunar(2024, 1, 30, false)),
            Err(CalendarError::InvalidLunarDate {
                year: 2024,
                month: 1,
                day: 30,
                is_leap_month: false,
            })
        );
        assert_eq!(
            lunar_to_solar(lunar(2023, 2, 30, true)),
            Err(CalendarError::InvalidLunarDate {
                year: 2023,
                month: 2,
                day: 30,
                is_leap_month: true,
            })
        );

        // 闰月标记与年份不匹配
        for (year, month, day) in [(2024, 1, 1), (2023, 3, 1), (2020, 5, 1)] {
            assert_eq!(
                lunar_to_solar(lunar(year, month, day, true)),
                Err(CalendarError::InvalidLunarDate {
                    year,
                    month,
                    day,
                    is_leap_month: true,
                })
            );
        }

        // 换算结果超出公历 2100-12-31
        assert_eq!(
            lunar_to_solar(lunar(2100, 12, 2, false)),
            Err(CalendarError::DateOutOfRange {
                year: 2101,
                month: 1,
                day: 1,
            })
        );
    }

    #[test]
    fn test_lunar_day_cn_name() {
        let expected = [
            "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一",
            "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二",
            "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
        ];
        for day in 1..=30 {
            assert_eq!(
                lunar_day_cn_name(day).unwrap(),
                expected[(day - 1) as usize],
                "农历日期 {} 的中文名称不符合预期",
                day
            );
        }
        for day in [0, 31, u8::MAX] {
            assert_eq!(
                lunar_day_cn_name(day),
                Err(CalendarError::ValueOutOfRange {
                    name: "lunar day",
                    value: i64::from(day),
                    min: 1,
                    max: 30,
                })
            );
        }
    }

    #[test]
    fn test_lunar_month_cn_name() {
        let expected = [
            "正月",
            "二月",
            "三月",
            "四月",
            "五月",
            "六月",
            "七月",
            "八月",
            "九月",
            "十月",
            "十一月",
            "十二月",
        ];
        for month in 1..=12 {
            assert_eq!(
                lunar_month_cn_name(month).unwrap(),
                expected[(month - 1) as usize],
                "农历月份 {} 的中文名称不符合预期",
                month
            );
        }
        for month in [0, 13, u8::MAX] {
            assert_eq!(
                lunar_month_cn_name(month),
                Err(CalendarError::ValueOutOfRange {
                    name: "lunar month",
                    value: i64::from(month),
                    min: 1,
                    max: 12,
                })
            );
        }
    }

    #[test]
    fn test_lunar_date_as_month_chinese() {
        for month in 1..=12 {
            let normal = LunarDate {
                year: 2024,
                month,
                day: 1,
                is_leap_month: false,
            };
            assert_eq!(normal.as_month_chinese(), lunar_month_cn_name(month));

            let leap = LunarDate {
                is_leap_month: true,
                ..normal
            };
            let expected = lunar_month_cn_name(month).map(|name| format!("闰{name}"));
            assert_eq!(leap.as_month_chinese(), expected);
        }

        assert_eq!(
            LunarDate {
                year: 2023,
                month: 2,
                day: 1,
                is_leap_month: true,
            }
            .as_month_chinese()
            .unwrap(),
            "闰二月"
        );
        for month in [0, 13, u8::MAX] {
            let date = LunarDate {
                year: 2024,
                month,
                day: 1,
                is_leap_month: false,
            };
            let expected_error = Err(CalendarError::ValueOutOfRange {
                name: "lunar month",
                value: i64::from(month),
                min: 1,
                max: 12,
            });
            assert_eq!(date.as_month_chinese(), expected_error);
            assert_eq!(
                LunarDate {
                    is_leap_month: true,
                    ..date
                }
                .as_month_chinese(),
                expected_error
            );
        }
    }

    #[test]
    fn test_lunar_date_as_day_chinese() {
        let expected = [
            "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一",
            "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二",
            "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
        ];
        for day in 1..=30 {
            let date = LunarDate {
                year: 2024,
                month: 1,
                day,
                is_leap_month: false,
            };
            assert_eq!(date.as_day_chinese(), lunar_day_cn_name(day));
            assert_eq!(date.as_day_chinese().unwrap(), expected[(day - 1) as usize]);
        }
        for day in [0, 31, u8::MAX] {
            let date = LunarDate {
                year: 2024,
                month: 1,
                day,
                is_leap_month: false,
            };
            assert_eq!(
                date.as_day_chinese(),
                Err(CalendarError::ValueOutOfRange {
                    name: "lunar day",
                    value: i64::from(day),
                    min: 1,
                    max: 30,
                })
            );
        }
    }

    #[test]
    fn test_lunar_year_animal() {
        let expected = [
            "鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪",
        ];
        for year in 1984..=1995 {
            assert_eq!(
                lunar_year_animal(year),
                expected[(year - 1984) as usize],
                "年份 {} 的生肖不符合预期",
                year
            );
        }
        assert_eq!(lunar_year_animal(1900), "鼠");
        assert_eq!(lunar_year_animal(2024), "龙");
        assert_eq!(lunar_year_animal(i32::MIN), "鼠");
        assert_eq!(lunar_year_animal(i32::MAX), "兔");
    }
}

//! 天干地支与时辰工具。
//!
//! 提供：
//!
//! - 天干 [`HeavenlyStem`] 与地支 [`EarthlyBranch`] 的索引、中文名称和拼音转换；
//! - 六十甲子组合 [`GanZhi`]；
//! - 干支纪年 [`year`]、干支纪月 [`month`]、干支纪日 [`day`] 与干支纪时 [`hour`]；
//! - 时辰 [`hour_branch`]、刻 [`Quarter`]、分钟到刻的换算 [`minute_quarter`] 与时刻
//!   [`Moment`]。
//!
//! 干支纪月以节气月为分界，并与 1900–3000 年的节气数据保持一致；干支纪年接收的是
//! 年份数字，不会自动处理立春或春节交界。

use super::error::{CalendarError, CalendarResult};
use crate::calendar::date::Date;
use crate::calendar::lunar_calendar;
use crate::calendar::solar_term;
use std::fmt::{Display, Formatter};

/// 天干：甲、乙、丙、丁、戊、己、庚、辛、壬、癸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeavenlyStem {
    /// 甲
    Jia,
    /// 乙
    Yi,
    /// 丙
    Bing,
    /// 丁
    Ding,
    /// 戊
    Wu,
    /// 己
    Ji,
    /// 庚
    Geng,
    /// 辛
    Xin,
    /// 壬
    Ren,
    /// 癸
    Gui,
}

impl HeavenlyStem {
    /// 按索引循环取天干。
    ///
    /// `0` 对应甲，`1` 对应乙，……，`9` 对应癸；负数或越界索引按模 10 取余。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::HeavenlyStem;
    ///
    /// assert_eq!(HeavenlyStem::from_index(0).as_chinese(), "甲");
    /// assert_eq!(HeavenlyStem::from_index(-1).as_chinese(), "癸");
    /// assert_eq!(HeavenlyStem::from_index(10), HeavenlyStem::Jia);
    /// ```
    pub fn from_index(index: i32) -> Self {
        match index.rem_euclid(10) {
            0 => Self::Jia,
            1 => Self::Yi,
            2 => Self::Bing,
            3 => Self::Ding,
            4 => Self::Wu,
            5 => Self::Ji,
            6 => Self::Geng,
            7 => Self::Xin,
            8 => Self::Ren,
            _ => Self::Gui,
        }
    }

    /// 返回天干索引（甲=0、乙=1、……、癸=9）。
    pub fn as_index(&self) -> u8 {
        match self {
            Self::Jia => 0,
            Self::Yi => 1,
            Self::Bing => 2,
            Self::Ding => 3,
            Self::Wu => 4,
            Self::Ji => 5,
            Self::Geng => 6,
            Self::Xin => 7,
            Self::Ren => 8,
            Self::Gui => 9,
        }
    }

    /// 返回中文名称，如 `"甲"`。
    pub fn as_chinese(&self) -> &'static str {
        match self {
            Self::Jia => "甲",
            Self::Yi => "乙",
            Self::Bing => "丙",
            Self::Ding => "丁",
            Self::Wu => "戊",
            Self::Ji => "己",
            Self::Geng => "庚",
            Self::Xin => "辛",
            Self::Ren => "壬",
            Self::Gui => "癸",
        }
    }

    /// 返回拼音，如 `"jia"`。
    pub fn as_pinyin(&self) -> &'static str {
        match self {
            Self::Jia => "jia",
            Self::Yi => "yi",
            Self::Bing => "bing",
            Self::Ding => "ding",
            Self::Wu => "wu",
            Self::Ji => "ji",
            Self::Geng => "geng",
            Self::Xin => "xin",
            Self::Ren => "ren",
            Self::Gui => "gui",
        }
    }
}

/// 返回中文名称，如 `"甲"`。
impl Display for HeavenlyStem {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.as_chinese())
    }
}

/// 地支：子、丑、寅、卯、辰、巳、午、未、申、酉、戌、亥。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarthlyBranch {
    /// 子
    Zi,
    /// 丑
    Chou,
    /// 寅
    Yin,
    /// 卯
    Mao,
    /// 辰
    Chen,
    /// 巳
    Si,
    /// 午
    Wu,
    /// 未
    Wei,
    /// 申
    Shen,
    /// 酉
    You,
    /// 戌
    Xu,
    /// 亥
    Hai,
}

impl EarthlyBranch {
    /// 按索引循环取地支。
    ///
    /// `0` 对应子，`1` 对应丑，……，`11` 对应亥；负数或越界索引按模 12 取余。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::EarthlyBranch;
    ///
    /// assert_eq!(EarthlyBranch::from_index(0).as_chinese(), "子");
    /// assert_eq!(EarthlyBranch::from_index(-1).as_chinese(), "亥");
    /// assert_eq!(EarthlyBranch::from_index(12), EarthlyBranch::Zi);
    /// ```
    pub fn from_index(index: i32) -> Self {
        match index.rem_euclid(12) {
            0 => Self::Zi,
            1 => Self::Chou,
            2 => Self::Yin,
            3 => Self::Mao,
            4 => Self::Chen,
            5 => Self::Si,
            6 => Self::Wu,
            7 => Self::Wei,
            8 => Self::Shen,
            9 => Self::You,
            10 => Self::Xu,
            _ => Self::Hai,
        }
    }

    /// 返回地支索引（子=0、丑=1、……、亥=11）。
    pub fn as_index(&self) -> u8 {
        match self {
            Self::Zi => 0,
            Self::Chou => 1,
            Self::Yin => 2,
            Self::Mao => 3,
            Self::Chen => 4,
            Self::Si => 5,
            Self::Wu => 6,
            Self::Wei => 7,
            Self::Shen => 8,
            Self::You => 9,
            Self::Xu => 10,
            Self::Hai => 11,
        }
    }

    /// 返回中文名称，如 `"子"`。
    pub fn as_chinese(&self) -> &'static str {
        match self {
            Self::Zi => "子",
            Self::Chou => "丑",
            Self::Yin => "寅",
            Self::Mao => "卯",
            Self::Chen => "辰",
            Self::Si => "巳",
            Self::Wu => "午",
            Self::Wei => "未",
            Self::Shen => "申",
            Self::You => "酉",
            Self::Xu => "戌",
            Self::Hai => "亥",
        }
    }

    /// 返回拼音，如 `"zi"`。
    pub fn as_pinyin(&self) -> &'static str {
        match self {
            Self::Zi => "zi",
            Self::Chou => "chou",
            Self::Yin => "yin",
            Self::Mao => "mao",
            Self::Chen => "chen",
            Self::Si => "si",
            Self::Wu => "wu",
            Self::Wei => "wei",
            Self::Shen => "shen",
            Self::You => "you",
            Self::Xu => "xu",
            Self::Hai => "hai",
        }
    }
}

/// 返回中文名称，如 `"子"`。
impl Display for EarthlyBranch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.as_chinese())
    }
}

/// 干支组合（六十甲子）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GanZhi {
    /// 天干
    pub stem: HeavenlyStem,
    /// 地支
    pub branch: EarthlyBranch,
}

impl GanZhi {
    /// 使用指定的天干和地支构造干支组合。
    ///
    /// 注意：本方法不校验两者能否组成六十甲子中的合法组合。例如
    /// [`HeavenlyStem::Jia`] 与 [`EarthlyBranch::Chou`] 可以构造成功，但不在六十甲子中。
    /// 通过 [`year`]、[`month`]、[`day`]、[`hour`] 获取的组合一定合法。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::{EarthlyBranch, GanZhi, HeavenlyStem};
    ///
    /// let gz = GanZhi::new(HeavenlyStem::Jia, EarthlyBranch::Zi);
    /// assert_eq!(gz.as_chinese(), "甲子");
    /// assert_eq!(gz.as_pinyin(), "jiazi");
    /// ```
    pub fn new(stem: HeavenlyStem, branch: EarthlyBranch) -> Self {
        Self { stem, branch }
    }

    /// 返回干支在六十甲子中的索引（甲子=0、乙丑=1、……、癸亥=59）。
    ///
    /// 天干与地支不能组成六十甲子中的合法组合时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::{EarthlyBranch, GanZhi, HeavenlyStem};
    ///
    /// let gz = GanZhi::new(HeavenlyStem::Jia, EarthlyBranch::Zi);
    /// assert_eq!(gz.as_index(), Some(0));
    /// let invalid = GanZhi::new(HeavenlyStem::Jia, EarthlyBranch::Chou);
    /// assert_eq!(invalid.as_index(), None);
    /// ```
    pub fn as_index(&self) -> Option<u8> {
        let stem = self.stem.as_index();
        let branch = self.branch.as_index();
        (0..60u8).find(|&index| index % 10 == stem && index % 12 == branch)
    }

    /// 返回中文干支，如 `"甲子"`。
    pub fn as_chinese(&self) -> String {
        format!("{}{}", self.stem.as_chinese(), self.branch.as_chinese())
    }

    /// 返回拼音干支，如 `"jiazi"`。
    pub fn as_pinyin(&self) -> String {
        format!("{}{}", self.stem.as_pinyin(), self.branch.as_pinyin())
    }
}

/// 返回中文干支，如 `"甲子"`。
impl Display for GanZhi {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}{}", self.stem, self.branch)
    }
}

/// 时辰内的刻。
///
/// 现代口径下 1 刻 = 15 分钟，1 个时辰（2 小时）= 8 刻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quarter {
    /// 一刻
    Q1,
    /// 二刻
    Q2,
    /// 三刻
    Q3,
    /// 四刻
    Q4,
    /// 五刻
    Q5,
    /// 六刻
    Q6,
    /// 七刻
    Q7,
    /// 八刻
    Q8,
}

impl Quarter {
    /// 按索引循环取刻。
    ///
    /// `0` 对应一刻，`1` 对应二刻，……，`7` 对应八刻；负数和越界索引按模 8 取余。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::Quarter;
    ///
    /// assert_eq!(Quarter::from_index(0), Quarter::Q1);
    /// assert_eq!(Quarter::from_index(7), Quarter::Q8);
    /// assert_eq!(Quarter::from_index(8), Quarter::Q1);
    /// ```
    pub fn from_index(index: i32) -> Self {
        match index.rem_euclid(8) {
            0 => Self::Q1,
            1 => Self::Q2,
            2 => Self::Q3,
            3 => Self::Q4,
            4 => Self::Q5,
            5 => Self::Q6,
            6 => Self::Q7,
            _ => Self::Q8,
        }
    }

    /// 返回刻的索引（一刻=0、二刻=1、……、八刻=7）。
    pub fn as_index(&self) -> u8 {
        match self {
            Self::Q1 => 0,
            Self::Q2 => 1,
            Self::Q3 => 2,
            Self::Q4 => 3,
            Self::Q5 => 4,
            Self::Q6 => 5,
            Self::Q7 => 6,
            Self::Q8 => 7,
        }
    }

    /// 返回中文名称，如 `"一刻"`。
    pub fn as_chinese(&self) -> &'static str {
        match self {
            Self::Q1 => "一刻",
            Self::Q2 => "二刻",
            Self::Q3 => "三刻",
            Self::Q4 => "四刻",
            Self::Q5 => "五刻",
            Self::Q6 => "六刻",
            Self::Q7 => "七刻",
            Self::Q8 => "八刻",
        }
    }

    /// 返回拼音，如 `"yike"`。
    pub fn as_pinyin(&self) -> &'static str {
        match self {
            Self::Q1 => "yike",
            Self::Q2 => "erke",
            Self::Q3 => "sanke",
            Self::Q4 => "sike",
            Self::Q5 => "wuke",
            Self::Q6 => "liuke",
            Self::Q7 => "qike",
            Self::Q8 => "bake",
        }
    }
}

/// 时辰与刻组成的时刻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// 时辰地支
    pub earthly_branch: EarthlyBranch,
    /// 时辰内的刻
    pub quarter: Quarter,
}

impl Moment {
    /// 使用时辰地支和刻构造时刻。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::ganzhi::{EarthlyBranch, Moment, Quarter};
    ///
    /// let moment = Moment::new(EarthlyBranch::Zi, Quarter::Q3);
    /// assert_eq!(moment.as_chinese(), "子时三刻");
    /// assert_eq!(moment.as_pinyin(), "zishi sanke");
    /// ```
    pub fn new(earthly_branch: EarthlyBranch, quarter: Quarter) -> Self {
        Self {
            earthly_branch,
            quarter,
        }
    }

    /// 返回中文时刻，如 `"子时三刻"`。
    pub fn as_chinese(&self) -> String {
        format!(
            "{}时{}",
            self.earthly_branch.as_chinese(),
            self.quarter.as_chinese()
        )
    }

    /// 返回拼音时刻，如 `"zishi sanke"`。
    pub fn as_pinyin(&self) -> String {
        format!(
            "{}shi {}",
            self.earthly_branch.as_pinyin(),
            self.quarter.as_pinyin()
        )
    }
}

/// 根据六十甲子索引构造干支组合。
fn ganzhi(index: i64) -> GanZhi {
    let index = index.rem_euclid(60) as i32;
    GanZhi::new(
        HeavenlyStem::from_index(index),
        EarthlyBranch::from_index(index),
    )
}

/// 根据农历年份数字计算干支纪年。
///
/// 参数 `year` 视为农历年份数字，支持任意 `i32` 年份，结果以 60 年为一个周期；
/// 例如 1900 年对应庚子、2024 年对应甲辰。本函数只根据年份数字计算，不处理
/// 具体日期边界，也不校验农历数据支持范围。
///
/// 已知公历日期时，请按所需年界选择：
///
/// - [`year_by_chinese_new_year`]：按农历年界（春节）切换；
/// - [`year_by_lichun`]：按立春切换（八字、命理、风水所用的年柱）。
///
/// 基准：1900 年为庚子年，对应六十甲子索引 36，因此索引等价于
/// `(year - 1900 + 36) mod 60 = (year + 56) mod 60`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::ganzhi::year;
///
/// assert_eq!(year(1900).as_chinese(), "庚子");
/// assert_eq!(year(1984).as_chinese(), "甲子");
/// assert_eq!(year(2024).as_chinese(), "甲辰");
/// assert_eq!(year(2024), year(2024 + 60));
/// ```
pub fn year(year: i32) -> GanZhi {
    // 1900 年为庚子年，对应六十甲子索引 36：
    // (year - 1900 + 36) mod 60 = (year + 56) mod 60
    let index = i64::from(year) + 56;
    ganzhi(index)
}

/// 根据公历日期计算以立春换年的干支纪年——即八字、命理、风水所用的年柱。
///
/// 干支年以立春为岁首切换：立春当天起算入新的干支年，立春之前仍属上一干支年。
/// 这与按农历年界（春节）切换的 [`year_by_chinese_new_year`] 相对；
/// [`year`] 只按农历年份数字换算，不处理日期边界。
/// 立春早于春节的年份里，两套年界在年初若干天内结果不同（例如 2024 年立春为
/// 2 月 4 日、春节为 2 月 10 日，2 月 4–9 日按本函数已是甲辰年，
/// 按农历年界仍属癸卯年）。
///
/// 本函数只按日期分界：立春当天即视为进入新的干支年，不区分交节的具体时刻。
///
/// - `year`：公历年份，支持 1900–3000；
/// - `month`：公历月份，取值 1–12；
/// - `day`：公历日期，需为当月合法日期。
///
/// 年份越界（超出 1900–3000）时返回
/// [`CalendarError::YearOutOfRange`](crate::calendar::CalendarError::YearOutOfRange)，
/// 日期非法时返回
/// [`CalendarError::InvalidDate`](crate::calendar::CalendarError::InvalidDate)。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::ganzhi::year_by_lichun;
///
/// // 2024 年立春为 2 月 4 日：立春前属癸卯年，立春起为甲辰年
/// assert_eq!(year_by_lichun(2024, 2, 3).unwrap().as_chinese(), "癸卯");
/// assert_eq!(year_by_lichun(2024, 2, 4).unwrap().as_chinese(), "甲辰");
/// // 2025 年立春为 2 月 3 日
/// assert_eq!(year_by_lichun(2025, 2, 2).unwrap().as_chinese(), "甲辰");
/// assert_eq!(year_by_lichun(2025, 2, 3).unwrap().as_chinese(), "乙巳");
/// assert!(matches!(
///     year_by_lichun(2024, 2, 30),
///     Err(CalendarError::InvalidDate { .. })
/// ));
/// ```
pub fn year_by_lichun(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi> {
    let term_month = solar_term::get_term_month(year, month, day)?;

    // 立春之前仍属上一干支年：公历 1 月以及立春前的 2 月（仍为丑月）需要把
    // 年份减 1。12 月的子月同样属于子，但它仍属于当年的干支年。
    let solar_year = if month == 1 || (month == 2 && term_month == EarthlyBranch::Chou) {
        year - 1
    } else {
        year
    };

    Ok(self::year(solar_year))
}

/// 根据公历日期计算所属农历年的干支纪年——即农历年界（春节换年）的日期入参版本。
///
/// 先把公历日期换算为所属农历年（春节前属上一农历年、春节起属当年农历年），
/// 再按 [`year`] 取该农历年的干支，用于黄历、生肖等日常民俗、官方农历
/// 与国民认知场景中「这个日期属于哪个农历年」的判断。
///
/// 与按立春换年的 [`year_by_lichun`] 相对：立春早于春节的年份里，两套结果
/// 在春节前的若干天内不同（例如 1984 年春节为 2 月 2 日、立春为 2 月 4 日，
/// 2 月 3 日按农历年界已是甲子年，按立春年界仍属癸亥年）。
///
/// 农历换算依赖 1900–2100 年数据表：
///
/// - `year`：公历年份；
/// - `month`：公历月份，取值 1–12；
/// - `day`：公历日期，需为当月合法日期。
///
/// 日期非法、早于 1900-01-31（农历 1900 年正月初一）或超出 2100-12-31 时返回
/// [`CalendarError`](crate::calendar::CalendarError)：年份为 0 返回 `InvalidYear`，
/// 其他非法日期返回 `InvalidDate`，早于农历表起点或换算结果超出支持范围返回
/// `DateOutOfRange`，年份超出农历表返回 `YearOutOfRange`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::ganzhi::year_by_chinese_new_year;
///
/// // 2024 年春节为 2 月 10 日：此前属 2023 癸卯年，当日起属 2024 甲辰年
/// assert_eq!(year_by_chinese_new_year(2024, 2, 9).unwrap().as_chinese(), "癸卯");
/// assert_eq!(year_by_chinese_new_year(2024, 2, 10).unwrap().as_chinese(), "甲辰");
/// // 1900-01-31 之前没有农历数据
/// assert!(matches!(
///     year_by_chinese_new_year(1900, 1, 1),
///     Err(CalendarError::DateOutOfRange { .. })
/// ));
/// assert!(matches!(
///     year_by_chinese_new_year(2024, 2, 30),
///     Err(CalendarError::InvalidDate { .. })
/// ));
/// ```
pub fn year_by_chinese_new_year(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi> {
    let date = Date::try_new(year, month, day)?;
    let lunar = lunar_calendar::solar_to_lunar(date)?;
    Ok(self::year(lunar.year))
}

/// 根据公历日期计算干支月。
///
/// 干支纪月以节气为界，从每个公历月的第一个节气（节）当天开始：
///
/// - 立春至惊蛰（不含）为寅月；
/// - 惊蛰至清明（不含）为卯月；
/// - ……
/// - 大雪至小寒（不含）为子月；
/// - 小寒至立春（不含）为丑月。
///
/// 月天干依据该节气月所属干支年的年干（以立春为界）按五虎遁推算，因此能够正确处理
/// 立春与农历春节不在同一天的年份。
///
/// 注意：不要直接按农历年的年干套用速算口诀。干支月以节气划分，而立春与农历春节
/// 不一定在同一天；例如 2005 年立春为 2 月 4 日、春节为 2 月 9 日，两者之间的
/// 干支月应按乙酉年的年干推算，不能沿用农历甲申年的年干。
///
/// 本函数只按日期分界：节气当天即视为进入新的节气月，不区分交节的具体时刻。
///
/// - `year`：公历年份，支持 1900–3000；
/// - `month`：公历月份，取值 1–12；
/// - `day`：公历日期，需为当月合法日期。
///
/// 年份越界（超出 1900–3000）时返回
/// [`CalendarError::YearOutOfRange`](crate::calendar::CalendarError::YearOutOfRange)，
/// 日期非法时返回
/// [`CalendarError::InvalidDate`](crate::calendar::CalendarError::InvalidDate)。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::ganzhi::month;
///
/// // 2003-12-07 大雪，为甲子月
/// let gz = month(2003, 12, 7).unwrap();
/// assert_eq!(gz.as_chinese(), "甲子");
/// // 2024-02-04 立春当天起为丙寅月
/// let gz = month(2024, 2, 4).unwrap();
/// assert_eq!(gz.as_chinese(), "丙寅");
/// assert!(matches!(
///     month(2024, 2, 30),
///     Err(CalendarError::InvalidDate { .. })
/// ));
/// ```
pub fn month(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi> {
    let term_month = solar_term::get_term_month(year, month, day)?;

    // 立春之前仍属于上一干支年：公历 1 月以及立春前的 2 月（仍为丑月）需要把
    // 年份减 1。12 月的子月同样属于子，但它仍属于当年的干支年。
    let solar_year = if month == 1 || (month == 2 && term_month == EarthlyBranch::Chou) {
        i64::from(year) - 1
    } else {
        i64::from(year)
    };

    // 地支索引为子=0……亥=11；以寅月为偏移 0 按五虎遁计算月干。
    let branch_index = i64::from(term_month.as_index());
    let branch_offset = (branch_index - 2).rem_euclid(12);
    let year_stem = (solar_year - 4).rem_euclid(10);
    let month_stem = (year_stem * 2 + 2 + branch_offset).rem_euclid(10);
    Ok(GanZhi::new(
        HeavenlyStem::from_index(month_stem as i32),
        term_month,
    ))
}

/// 根据公历日期计算日干支。
///
/// 六十天为一个周期，以公元 1 年 1 月 1 日（儒略历，索引 13 / 丁丑）为基准计算。
///
/// 日期与日数差按历史上实际施行的混合历换算：1582-10-04 的下一天是
/// 1582-10-15，日期与该日的干支都顺延一天；1582-10-05 至 1582-10-14
/// 不是合法日期。
///
/// - `year`：公历年份，支持任意非 0 的 `i32` 年份（1582 年改历前按儒略历）；
/// - `month`：公历月份，取值 1–12；
/// - `day`：公历日期，需为当月合法日期。
///
/// 日期非法（包括年份为 0）时返回错误：年份为 0 返回
/// [`CalendarError::InvalidYear`](crate::calendar::CalendarError::InvalidYear)，
/// 其他非法日期返回
/// [`CalendarError::InvalidDate`](crate::calendar::CalendarError::InvalidDate)。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::ganzhi::day;
///
/// assert_eq!(day(2000, 1, 1).unwrap().as_chinese(), "戊午");
/// assert_eq!(day(2024, 2, 10).unwrap().as_chinese(), "甲辰");
/// assert!(matches!(
///     day(2024, 2, 30),
///     Err(CalendarError::InvalidDate { .. })
/// ));
/// assert!(matches!(day(0, 1, 1), Err(CalendarError::InvalidYear { .. })));
/// ```
pub fn day(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi> {
    let date = Date::try_new(year, month, day)?;
    let base_date = Date {
        year: 1,
        month: 1,
        day: 1,
    };
    // 2000-01-01 为戊午（六十甲子索引 54）。
    // 按儒略历/格里高利历混合历法，从 1-01-01 到该日共 730121 天，且 730121 ≡ 41 (mod 60)，
    // 所以 1-01-01 的索引为 (54 - 41) mod 60 = 13。于是
    // index = (days_until(1-01-01) + 13) mod 60 = (days_until - 47) mod 60。
    let index = base_date.days_until(date)? - 47;
    Ok(ganzhi(index))
}

/// 根据公历日期和小时计算干支时（时柱）。
///
/// # 算法
///
/// 1. 按 [`day`] 的混合历日序求日干支，取日干作为起时依据；
/// 2. 按 [`hour_branch`] 把小时换算为十二时辰地支：23:00–00:59 为子时，
///    01:00–02:59 为丑时，……，21:00–22:59 为亥时；
/// 3. 按“五鼠遁”由日干推时干：甲己日甲子时、乙庚日丙子时、丙辛日戊子时、
///    丁壬日庚子时、戊癸日壬子时，此后每个时辰天干依次加 1。等价公式为
///    `时干索引 = (2 × 日干索引 + 时支索引) mod 10`，其中天干索引以甲为 0、
///    乙为 1、……、癸为 9，地支索引以子为 0、丑为 1、……、亥为 11；
/// 4. 时干与时支组合为干支；由于两式奇偶一致，结果必为六十甲子中的合法组合。
///
/// # 子时换日
///
/// 本方法采用“子时换日”：23:00 的晚子时起按次日日干起时，因此
/// `hour(y, m, d, 23)` 与次日 `hour(y, m, d + 1, 0)` 的时柱相同；
/// 00:00–00:59 的早子时使用当日日干。这样同一子时（23:00–00:59）跨越午夜时
/// 使用相同的日干，十二时辰的时柱连续循环。
///
/// # 参数与错误
///
/// - `year`：公历年份，支持任意非 0 的 `i32` 年份（1582 年改历前按儒略历）；
/// - `month`：公历月份，取值 1–12；
/// - `day`：公历日期，需为当月合法日期；
/// - `hour`：小时，取值 0–23。
///
/// 日期校验规则与 [`day`] 相同：年份为 0 返回
/// [`CalendarError::InvalidYear`](crate::calendar::CalendarError::InvalidYear)，
/// 其他非法日期返回
/// [`CalendarError::InvalidDate`](crate::calendar::CalendarError::InvalidDate)；
/// `hour` 超出 0–23 返回
/// [`CalendarError::InvalidTime`](crate::calendar::CalendarError::InvalidTime)，
/// 其中分钟、秒和毫秒为 0。23:00 换日后的日期若超出可表示范围或落入 0 年，
/// 返回对应错误。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::CalendarError;
/// use aurora_toolkit_core::calendar::ganzhi::hour;
///
/// // 2024-02-10 为甲辰日：子时为甲子，未时为辛未
/// assert_eq!(hour(2024, 2, 10, 0).unwrap().as_chinese(), "甲子");
/// assert_eq!(hour(2024, 2, 10, 13).unwrap().as_chinese(), "辛未");
/// // 23:00 起按次日乙巳日的日干起时，与次日 00:00 相同
/// assert_eq!(hour(2024, 2, 10, 23).unwrap().as_chinese(), "丙子");
/// assert_eq!(hour(2024, 2, 10, 23), hour(2024, 2, 11, 0));
/// assert!(matches!(
///     hour(2024, 2, 10, 24),
///     Err(CalendarError::InvalidTime { hour: 24, .. })
/// ));
/// ```
pub fn hour(year: i32, month: u8, day: u8, hour: u8) -> CalendarResult<GanZhi> {
    let date = Date::try_new(year, month, day)?;
    if hour >= 24 {
        return Err(CalendarError::InvalidTime {
            hour,
            minute: 0,
            second: 0,
            millisecond: 0,
        });
    }

    // 子时换日：23:00 起按次日日干起时。
    let day_date = if hour == 23 { date.add_days(1)? } else { date };
    let day_ganzhi = self::day(day_date.year, day_date.month, day_date.day)?;
    let branch = hour_branch(hour);
    let hour_stem =
        (i64::from(day_ganzhi.stem.as_index()) * 2 + i64::from(branch.as_index())).rem_euclid(10);
    Ok(GanZhi::new(
        HeavenlyStem::from_index(hour_stem as i32),
        branch,
    ))
}

/// 根据小时计算时辰地支。
///
/// `hour` 取值 0–23，按两小时一个时辰换算：23:00–00:59 为子时，
/// 01:00–02:59 为丑时，依次类推，21:00–22:59 为亥时。超出 0–23 的值按 24 取模。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::ganzhi::{EarthlyBranch, hour_branch};
///
/// assert_eq!(hour_branch(23), EarthlyBranch::Zi);
/// assert_eq!(hour_branch(0), EarthlyBranch::Zi);
/// assert_eq!(hour_branch(1), EarthlyBranch::Chou);
/// assert_eq!(hour_branch(24), hour_branch(0));
/// ```
pub fn hour_branch(hour: u8) -> EarthlyBranch {
    let hour = hour % 24;
    let index = hour.div_ceil(2) % 12;
    EarthlyBranch::from_index(i32::from(index))
}

/// 根据小时和分钟计算当前时辰内的刻。
///
/// 每 15 分钟为一刻，每个时辰共 8 刻。例如：
///
/// - 23:00–23:14 为子时一刻，23:15–23:29 为子时二刻；
/// - 00:00–00:14 为子时五刻，00:45–00:59 为子时八刻。
///
/// `hour` 超出 0–23 按 24 取模，`minute` 超出 0–59 按 60 取模。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::ganzhi::{minute_quarter, Quarter};
///
/// assert_eq!(minute_quarter(23, 0), Quarter::Q1);
/// assert_eq!(minute_quarter(23, 15), Quarter::Q2);
/// assert_eq!(minute_quarter(23, 45), Quarter::Q4);
/// assert_eq!(minute_quarter(0, 0), Quarter::Q5);
/// assert_eq!(minute_quarter(0, 45), Quarter::Q8);
/// ```
pub fn minute_quarter(hour: u8, minute: u8) -> Quarter {
    let hour = hour % 24;
    let minute = minute % 60;
    let segment = if (hour & 1) == 1 { 0 } else { 4 };
    let index = (minute / 15) + segment;
    Quarter::from_index(i32::from(index))
}

/// 根据小时和分钟计算时刻（时辰地支和刻）。
///
/// 小时、分钟的范围以及越界取模规则见 [`hour_branch`] 和 [`minute_quarter`]。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::ganzhi::{EarthlyBranch, Quarter, time_moment};
///
/// let moment = time_moment(23, 0);
/// assert_eq!(moment.earthly_branch, EarthlyBranch::Zi);
/// assert_eq!(moment.quarter, Quarter::Q1);
/// assert_eq!(moment.as_chinese(), "子时一刻");
/// assert_eq!(moment.as_pinyin(), "zishi yike");
/// ```
pub fn time_moment(hour: u8, minute: u8) -> Moment {
    let h = hour_branch(hour);
    let quarter = minute_quarter(hour, minute);
    Moment::new(h, quarter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::civil::days_in_solar_month;
    use crate::calendar::solar_term::{SolarTerm, get_term_month, get_term_solar_date};

    /// 用独立于 `month` 的经典五虎遁公式计算期望值。
    fn expected_month(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi> {
        let term_month = get_term_month(year, month, day)?;
        // 立春之前仍属于上一干支年
        let solar_year = if month == 1 || (month == 2 && term_month == EarthlyBranch::Chou) {
            year.checked_sub(1).ok_or(CalendarError::Overflow {
                operation: "expected_month",
            })?
        } else {
            year
        };
        let year_stem = (i64::from(solar_year) - 4).rem_euclid(10);
        let branch_index = i64::from(term_month.as_index()); // 子=0、丑=1、寅=2……
        let branch_offset = (branch_index - 2).rem_euclid(12); // 寅月为 0
        let month_stem = (year_stem * 2 + 2 + branch_offset).rem_euclid(10);
        Ok(GanZhi::new(
            HeavenlyStem::from_index(month_stem as i32),
            term_month,
        ))
    }

    /// 干支枚举基础：十干、十二支的循环索引（含负数和越界取模）与
    /// 中文名称、拼音一一对应。
    #[test]
    fn test_heavenly_stem_and_earthly_branch() {
        let stems = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
        let stem_pinyin = [
            "jia", "yi", "bing", "ding", "wu", "ji", "geng", "xin", "ren", "gui",
        ];
        for (index, (&chinese, &pinyin)) in stems.iter().zip(stem_pinyin.iter()).enumerate() {
            let stem = HeavenlyStem::from_index(index as i32);
            assert_eq!(stem.as_chinese(), chinese);
            assert_eq!(stem.as_pinyin(), pinyin);
            assert_eq!(stem.as_index(), index as u8);
        }
        assert_eq!(HeavenlyStem::from_index(-1), HeavenlyStem::Gui);
        assert_eq!(HeavenlyStem::from_index(10), HeavenlyStem::Jia);

        let branches = [
            "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
        ];
        let branch_pinyin = [
            "zi", "chou", "yin", "mao", "chen", "si", "wu", "wei", "shen", "you", "xu", "hai",
        ];
        for (index, (&chinese, &pinyin)) in branches.iter().zip(branch_pinyin.iter()).enumerate() {
            let branch = EarthlyBranch::from_index(index as i32);
            assert_eq!(branch.as_chinese(), chinese);
            assert_eq!(branch.as_pinyin(), pinyin);
            assert_eq!(branch.as_index(), index as u8);
        }
        assert_eq!(EarthlyBranch::from_index(-1), EarthlyBranch::Hai);
        assert_eq!(EarthlyBranch::from_index(12), EarthlyBranch::Zi);
    }

    /// 六十甲子格式化：确认 `GanZhi` 的中文与拼音输出按“干+支”拼接。
    #[test]
    fn test_ganzhi_formatting() {
        let gz = GanZhi::new(HeavenlyStem::Jia, EarthlyBranch::Zi);
        assert_eq!(gz.as_chinese(), "甲子");
        assert_eq!(gz.as_pinyin(), "jiazi");
        assert_eq!(gz.as_index(), Some(0));

        let gz = GanZhi::new(HeavenlyStem::Gui, EarthlyBranch::Hai);
        assert_eq!(gz.as_chinese(), "癸亥");
        assert_eq!(gz.as_pinyin(), "guihai");
        assert_eq!(gz.as_index(), Some(59));
        assert_eq!(
            GanZhi::new(HeavenlyStem::Jia, EarthlyBranch::Chou).as_index(),
            None
        );
        for index in 0..60 {
            assert_eq!(ganzhi(index).as_index(), Some(index as u8));
        }
    }

    /// 年干支：已知年份结果正确，60 年为一个周期，并覆盖 i32 最大值取模不溢出。
    #[test]
    fn test_year() {
        let cases = [
            (1900, "庚子"),
            (1984, "甲子"),
            (2000, "庚辰"),
            (2023, "癸卯"),
            (2024, "甲辰"),
            (2025, "乙巳"),
        ];
        for (year, expected) in cases {
            assert_eq!(super::year(year).as_chinese(), expected);
        }
        assert_eq!(super::year(2024).as_pinyin(), "jiachen");
        assert_eq!(super::year(2024), super::year(2024 + 60));
        assert_eq!(super::year(2024), super::year(2024 - 60));
        assert_eq!(super::year(i32::MAX), super::year(i32::MAX - 60));
    }

    /// 立春年界：立春当天换岁、立春前属上一干支年，与农历年界的差异，
    /// 以及非法日期、越界年份返回错误。
    #[test]
    fn test_year_by_lichun() {
        // 2024 年立春 2 月 4 日：立春前属癸卯年，立春起为甲辰年
        assert_eq!(year_by_lichun(2024, 2, 3).unwrap().as_chinese(), "癸卯");
        assert_eq!(year_by_lichun(2024, 2, 4).unwrap().as_chinese(), "甲辰");
        // 2025 年立春 2 月 3 日
        assert_eq!(year_by_lichun(2025, 2, 2).unwrap().as_chinese(), "甲辰");
        assert_eq!(year_by_lichun(2025, 2, 3).unwrap().as_chinese(), "乙巳");
        // 1 月恒在立春前，属上一干支年；12 月的子月仍属当年干支年
        assert_eq!(year_by_lichun(2024, 1, 15).unwrap().as_chinese(), "癸卯");
        assert_eq!(year_by_lichun(2024, 12, 27).unwrap().as_chinese(), "甲辰");
        // 1984 年春节 2 月 2 日、立春 2 月 4 日：2 月 3 日按农历年界已入甲子年，
        // 按立春年界仍属癸亥年
        assert_eq!(year(1984).as_chinese(), "甲子");
        assert_eq!(year_by_lichun(1984, 2, 3).unwrap().as_chinese(), "癸亥");
        assert_eq!(year_by_lichun(1984, 2, 4).unwrap().as_chinese(), "甲子");
        // 非法日期与越界年份返回错误
        assert!(matches!(
            year_by_lichun(2024, 2, 30),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            year_by_lichun(0, 1, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
        assert!(matches!(
            year_by_lichun(1899, 6, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
        assert!(matches!(
            year_by_lichun(3001, 6, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
    }

    /// 农历年界（春节换年）：公历日期所属农历年的干支，春节前后分属不同农历年，
    /// 与立春年界在年初的差异，以及非法日期、数据范围之外返回错误。
    #[test]
    fn test_year_by_chinese_new_year() {
        // 2024 年春节 2 月 10 日：此前属 2023 癸卯年，当日起属 2024 甲辰年
        assert_eq!(
            year_by_chinese_new_year(2024, 2, 9).unwrap().as_chinese(),
            "癸卯"
        );
        assert_eq!(
            year_by_chinese_new_year(2024, 2, 10).unwrap().as_chinese(),
            "甲辰"
        );
        // 1 月恒在春节前属上一农历年，12 月属当年农历年
        assert_eq!(
            year_by_chinese_new_year(2024, 1, 15).unwrap().as_chinese(),
            "癸卯"
        );
        assert_eq!(
            year_by_chinese_new_year(2024, 12, 27).unwrap().as_chinese(),
            "甲辰"
        );
        // 1984 年春节 2 月 2 日：2 月 1 日属癸亥年，2 月 2 日起属甲子年
        assert_eq!(
            year_by_chinese_new_year(1984, 2, 1).unwrap().as_chinese(),
            "癸亥"
        );
        assert_eq!(
            year_by_chinese_new_year(1984, 2, 2).unwrap().as_chinese(),
            "甲子"
        );
        // 与立春年界的差异：1984-02-03 农历已入甲子年，立春年界仍属癸亥年
        assert_eq!(
            year_by_chinese_new_year(1984, 2, 3).unwrap().as_chinese(),
            "甲子"
        );
        assert_eq!(year_by_lichun(1984, 2, 3).unwrap().as_chinese(), "癸亥");
        // 农历表起点当天可用：1900-01-31 即农历 1900 年正月初一
        assert_eq!(
            year_by_chinese_new_year(1900, 1, 31).unwrap().as_chinese(),
            "庚子"
        );
        // 非法日期与农历数据范围之外返回错误
        assert!(matches!(
            year_by_chinese_new_year(2024, 2, 30),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            year_by_chinese_new_year(0, 1, 1),
            Err(CalendarError::InvalidYear { .. })
        ));
        assert!(matches!(
            year_by_chinese_new_year(1900, 1, 1),
            Err(CalendarError::DateOutOfRange { .. })
        ));
        assert!(matches!(
            year_by_chinese_new_year(2101, 6, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
    }

    /// 月干支分界：用节气交接日前后的已知日期验证干支月切换，
    /// 并检查非法日期及 1900–3000 年范围之外的输入返回错误。
    #[test]
    fn test_month_known_dates() {
        let cases = [
            (2003, 12, 6, "癸亥"),
            (2003, 12, 7, "甲子"),
            (2024, 1, 5, "甲子"),
            (2024, 1, 6, "乙丑"),
            (2024, 1, 20, "乙丑"),
            (2024, 2, 3, "乙丑"),
            (2024, 2, 4, "丙寅"),
            (2024, 2, 19, "丙寅"),
            (2025, 2, 2, "丁丑"),
            (2025, 2, 3, "戊寅"),
        ];
        for (year, month, day, expected) in cases {
            assert_eq!(
                super::month(year, month, day).map(|gz| gz.as_chinese()),
                Ok(expected.to_string()),
                "{}-{:02}-{:02} 干支月错误",
                year,
                month,
                day
            );
        }

        assert!(matches!(
            month(2024, 0, 1),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            month(2024, 13, 1),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            month(2024, 2, 30),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            month(2023, 2, 29),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            month(1899, 1, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
        assert!(matches!(
            month(3001, 1, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
    }

    /// 全范围月干支：遍历 1900–3000 年每个月，在月初、月末、节气交接日
    /// 及其前一日，与独立的节气月期望值交叉验证。
    #[test]
    fn test_month_all_supported_years() {
        for year in 1900..=3000 {
            for month in 1..=12u8 {
                let first_term_index = month * 2 - 1;
                let first_term = get_term_solar_date(
                    year,
                    SolarTerm::from_index(first_term_index)
                        .expect("公历月份对应的节气序号应在 1–24 内"),
                )
                .unwrap_or_else(|_| panic!("{} 年 {} 月的节气日期不存在", year, month));
                let last_day = days_in_solar_month(year, month);
                let mut days = vec![1, last_day, first_term.day];
                if first_term.day > 1 {
                    days.push(first_term.day - 1);
                }

                for day in days {
                    let expected = expected_month(year, month, day).unwrap_or_else(|error| {
                        panic!(
                            "{} 年 {} 月 {} 日无法计算期望干支月：{error}",
                            year, month, day
                        )
                    });
                    assert_eq!(
                        super::month(year, month, day),
                        Ok(expected),
                        "{} 年 {} 月 {} 日干支月不一致",
                        year,
                        month,
                        day
                    );
                }
            }
        }
    }

    /// 日干支：已知日期结果、60 日周期、跨 1582 年改历的连贯性（10-04 癸酉、
    /// 10-15 甲戌、缺失日为非法日期）、非法日期及 i32 极值不 panic。
    #[test]
    fn test_day() {
        // 1-01-01 是丁丑（索引 13）；到 2000-01-01 的 730121 天 ≡ 41 mod 60，
        // 13 + 41 = 54，即戊午。
        assert_eq!(day(1, 1, 1).unwrap().as_chinese(), "丁丑");
        assert_eq!(day(2000, 1, 1).unwrap().as_chinese(), "戊午");
        assert_eq!(day(2024, 2, 9).unwrap().as_chinese(), "癸卯");
        assert_eq!(day(2024, 2, 10).unwrap().as_chinese(), "甲辰");

        // 1582-10-04 的下一天是 1582-10-15，日干支随之连续：
        // 2000-01-01 为戊午（索引 54），向前 152385 天（≡ 45 mod 60）
        // 得 1582-10-04 为癸酉（索引 9），1582-10-15 为甲戌（索引 10）。
        assert_eq!(day(1582, 10, 4).unwrap().as_chinese(), "癸酉");
        assert_eq!(day(1582, 10, 15).unwrap().as_chinese(), "甲戌");
        for day in 5..=14 {
            assert!(matches!(
                super::day(1582, 10, day),
                Err(CalendarError::InvalidDate { .. })
            ));
        }

        // 60 天为一个周期；2000 年是闰年，1 月 1 日到 3 月 1 日相差 60 天
        assert_eq!(day(2000, 1, 1), day(2000, 3, 1));

        assert!(matches!(
            day(2024, 0, 1),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            day(2024, 13, 1),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            day(2024, 2, 0),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            day(2024, 2, 30),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            day(2023, 2, 29),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            day(2024, 4, 31),
            Err(CalendarError::InvalidDate { .. })
        ));

        // 极端年份也不能因 i32 截断或计算溢出导致 panic
        assert!(day(i32::MAX, 12, 31).is_ok());
        assert!(day(i32::MIN, 1, 1).is_ok());
    }

    /// 干支时：用已知日期验证五鼠遁、23:00 子时换日、60 时辰周期，
    /// 并覆盖 60 天内全部小时、改历跳日及非法输入。
    #[test]
    fn test_hour() {
        // 2024-02-10 为甲辰日：甲日甲子时起，13:00 为未时辛未
        assert_eq!(hour(2024, 2, 10, 0).unwrap().as_chinese(), "甲子");
        assert_eq!(hour(2024, 2, 10, 1).unwrap().as_chinese(), "乙丑");
        assert_eq!(hour(2024, 2, 10, 13).unwrap().as_chinese(), "辛未");

        // 23:00 晚子时按次日乙巳日的日干起时，与次日 00:00 相同
        assert_eq!(hour(2024, 2, 10, 23).unwrap().as_chinese(), "丙子");
        assert_eq!(hour(2024, 2, 10, 23), hour(2024, 2, 11, 0));

        // 六十时辰（五天）为干支时的一个周期
        assert_eq!(hour(2024, 2, 10, 13), hour(2024, 2, 15, 13));

        // 遍历 60 天内的全部小时，核实地支对应关系与五鼠遁公式
        let start = Date::try_new(2024, 1, 1).unwrap();
        for offset in 0..60 {
            let date = start.add_days(offset).unwrap();
            for hour_value in 0..24u8 {
                let actual = hour(date.year, date.month, date.day, hour_value).unwrap();
                let expected_branch = hour_branch(hour_value);
                assert_eq!(actual.branch, expected_branch);

                let effective_date = if hour_value == 23 {
                    date.add_days(1).unwrap()
                } else {
                    date
                };
                let day_ganzhi = day(
                    effective_date.year,
                    effective_date.month,
                    effective_date.day,
                )
                .unwrap();
                let expected_stem = (i64::from(day_ganzhi.stem.as_index()) * 2
                    + i64::from(expected_branch.as_index()))
                    % 10;
                assert_eq!(actual.stem.as_index(), expected_stem as u8);
            }
        }

        // 1582-10-04 的下一天是 1582-10-15，时柱同样按连续日序衔接
        assert_eq!(hour(1582, 10, 4, 23), hour(1582, 10, 15, 0));

        assert!(matches!(
            hour(2024, 2, 30, 0),
            Err(CalendarError::InvalidDate { .. })
        ));
        assert!(matches!(
            hour(0, 1, 1, 0),
            Err(CalendarError::InvalidYear { .. })
        ));
        assert!(matches!(
            hour(2024, 2, 10, 24),
            Err(CalendarError::InvalidTime {
                hour: 24,
                minute: 0,
                second: 0,
                millisecond: 0,
            })
        ));
        assert!(matches!(
            hour(i32::MAX, 12, 31, 23),
            Err(CalendarError::Overflow { .. })
        ));
        assert!(hour(i32::MIN, 1, 1, 23).is_ok());
    }

    /// 刻的索引与名称：每时辰八刻，索引 0–7 及负数/越界循环取模，
    /// 中文名称和拼音一一对应。
    #[test]
    fn test_quarter_indices_and_names() {
        let names = [
            "一刻", "二刻", "三刻", "四刻", "五刻", "六刻", "七刻", "八刻",
        ];
        let pinyins = [
            "yike", "erke", "sanke", "sike", "wuke", "liuke", "qike", "bake",
        ];
        for (index, (&chinese, &pinyin)) in names.iter().zip(pinyins.iter()).enumerate() {
            let quarter = Quarter::from_index(index as i32);
            assert_eq!(quarter.as_chinese(), chinese);
            assert_eq!(quarter.as_pinyin(), pinyin);
            assert_eq!(quarter.as_index(), index as u8);
        }
        assert_eq!(Quarter::from_index(0), Quarter::Q1);
        assert_eq!(Quarter::from_index(7), Quarter::Q8);
        assert_eq!(Quarter::from_index(-1), Quarter::Q8);
        assert_eq!(Quarter::from_index(8), Quarter::Q1);
    }

    /// 时辰地支：0–23 时各时辰的对应关系（两小时一支，子时跨 23 点和 0 点），
    /// 以及小时数按 24 取模。
    #[test]
    fn test_hour_branch() {
        let cases = [
            (0, EarthlyBranch::Zi),
            (1, EarthlyBranch::Chou),
            (2, EarthlyBranch::Chou),
            (3, EarthlyBranch::Yin),
            (4, EarthlyBranch::Yin),
            (5, EarthlyBranch::Mao),
            (6, EarthlyBranch::Mao),
            (7, EarthlyBranch::Chen),
            (8, EarthlyBranch::Chen),
            (9, EarthlyBranch::Si),
            (10, EarthlyBranch::Si),
            (11, EarthlyBranch::Wu),
            (12, EarthlyBranch::Wu),
            (13, EarthlyBranch::Wei),
            (14, EarthlyBranch::Wei),
            (15, EarthlyBranch::Shen),
            (16, EarthlyBranch::Shen),
            (17, EarthlyBranch::You),
            (18, EarthlyBranch::You),
            (19, EarthlyBranch::Xu),
            (20, EarthlyBranch::Xu),
            (21, EarthlyBranch::Hai),
            (22, EarthlyBranch::Hai),
            (23, EarthlyBranch::Zi),
        ];
        for (hour, expected) in cases {
            assert_eq!(hour_branch(hour), expected, "{} 时对应的时辰错误", hour);
        }
        assert_eq!(hour_branch(24), hour_branch(0));
        assert_eq!(hour_branch(255), hour_branch(15));
    }

    /// 时辰内的刻：0–59 分钟按每 15 分钟一刻分成八刻，
    /// 并验证跨时辰的小时对应 Q1/Q5 以及分钟、小时越界取模。
    #[test]
    fn test_minute_quarter() {
        assert_eq!(minute_quarter(23, 0), Quarter::Q1);
        assert_eq!(minute_quarter(23, 14), Quarter::Q1);
        assert_eq!(minute_quarter(23, 15), Quarter::Q2);
        assert_eq!(minute_quarter(23, 30), Quarter::Q3);
        assert_eq!(minute_quarter(23, 45), Quarter::Q4);
        assert_eq!(minute_quarter(23, 59), Quarter::Q4);

        assert_eq!(minute_quarter(0, 0), Quarter::Q5);
        assert_eq!(minute_quarter(0, 14), Quarter::Q5);
        assert_eq!(minute_quarter(0, 15), Quarter::Q6);
        assert_eq!(minute_quarter(0, 30), Quarter::Q7);
        assert_eq!(minute_quarter(0, 45), Quarter::Q8);
        assert_eq!(minute_quarter(0, 59), Quarter::Q8);

        assert_eq!(minute_quarter(1, 0), Quarter::Q1);
        assert_eq!(minute_quarter(2, 0), Quarter::Q5);
        assert_eq!(minute_quarter(2, 59), Quarter::Q8);
        assert_eq!(minute_quarter(0, 60), Quarter::Q5);
    }

    /// 时刻组合：小时和分钟组合为地支+刻，并验证中文/拼音格式与 24 时归一化。
    #[test]
    fn test_time_moment() {
        assert_eq!(
            time_moment(23, 0),
            Moment::new(EarthlyBranch::Zi, Quarter::Q1)
        );
        assert_eq!(time_moment(23, 0).as_chinese(), "子时一刻");
        assert_eq!(time_moment(23, 45).as_chinese(), "子时四刻");
        assert_eq!(time_moment(0, 0).as_chinese(), "子时五刻");
        assert_eq!(time_moment(0, 45).as_chinese(), "子时八刻");
        assert_eq!(time_moment(13, 30).as_chinese(), "未时三刻");
        assert_eq!(time_moment(13, 30).as_pinyin(), "weishi sanke");
        assert_eq!(time_moment(24, 0), time_moment(0, 0));
    }

    /// 年份 0 非法：月份干支受 1900–3000 年范围限制，日干支的合法性校验
    /// 也不能接受 0 年（包括儒略历闰日 0-02-29）。
    #[test]
    fn test_year_zero_is_invalid() {
        assert!(matches!(
            month(0, 1, 1),
            Err(CalendarError::YearOutOfRange { .. })
        ));
        assert!(matches!(
            day(0, 1, 1),
            Err(CalendarError::InvalidYear { .. })
        ));
        assert!(matches!(
            day(0, 2, 29),
            Err(CalendarError::InvalidYear { .. })
        ));
    }
}

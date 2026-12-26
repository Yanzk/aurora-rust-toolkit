//! 日历工具模块。
//!
//! 当前提供：
//!
//! - [`date`]：通用公历日期类型 [`Date`](date::Date)，采用历史上实际施行的
//!   儒略历/格里高利历混合历：1582-10-04 及以前按儒略历，1582-10-15 及以后
//!   按格里高利历；1582-10-05 至 1582-10-14 是改历跳过的非法日期。日期加减
//!   按该历法下的真实连续天数计算，年份 0 非法；支持 ISO 8601 扩展格式的解析
//!   与格式化；
//! - [`time`]：一天内的民用时刻 [`Time`](time::Time)，提供合法校验、ISO 8601
//!   解析与格式化、时分秒毫秒与日内毫秒的转换，以及同一天内的时间差；
//! - [`datetime`]：混合历日期时间 [`DateTime`](datetime::DateTime)，组合
//!   [`Date`](date::Date) 与 [`Time`](time::Time)，提供合法性校验、带进位的
//!   日期时间加减、ISO 8601 解析与格式化、精确毫秒差与按 UTC 解释的 Unix
//!   时间戳转换；
//! - [`lunar_calendar`]：基于 1900–2100 年农历数据表的公历与农历相互转换
//!   [`solar_to_lunar`](lunar_calendar::solar_to_lunar)、
//!   [`lunar_to_solar`](lunar_calendar::lunar_to_solar)；
//! - [`solar_term`]：基于 1900–3000 年节气数据表查询二十四节气，
//!   包含节气枚举 [`SolarTerm`](solar_term::SolarTerm)、日期查询
//!   [`get_solar_term`](solar_term::get_solar_term) 与名称查询
//!   [`get_solar_term_name`](solar_term::get_solar_term_name)、节气公历日期
//!   [`get_term_solar_date`](solar_term::get_term_solar_date) 与节气月序
//!   [`get_term_month`](solar_term::get_term_month)。
//! - [`ganzhi`]：天干地支、六十甲子、干支纪年/月/日与时辰刻数工具；日干支
//!   按与 [`date`] 相同的混合历连续日序计算。
//!
//! `Date`、`Time` 和 `DateTime` 的 ISO 8601 解析错误统一使用 [`IsoError`]。
//!
//! [`lunar_calendar`]: lunar_calendar
//! [`ganzhi`]: ganzhi

mod civil;
pub mod date;
pub mod datetime;
pub mod ganzhi;
mod iso;
pub mod lunar_calendar;
pub mod solar_term;
pub mod time;

pub use iso::IsoError;

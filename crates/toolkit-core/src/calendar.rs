//! 日历工具模块。
//!
//! 当前提供：
//!
//! - [`date`]：通用公历日期类型 [`Date`](date::Date)；
//! - [`lunar_calendar`]：基于 1900–2100 年农历数据表的公历与农历相互转换
//!   [`solar_to_lunar`](lunar_calendar::solar_to_lunar)、
//!   [`lunar_to_solar`](lunar_calendar::lunar_to_solar)；
//! - [`solar_term`]：基于 1900–3000 年节气数据表查询二十四节气名称
//!   [`get_solar_term_name`](solar_term::get_solar_term_name)、节气公历日期
//!   [`get_term_solar_date`](solar_term::get_term_solar_date) 与节气月序
//!   [`get_term_month`](solar_term::get_term_month)。
//!
//! [`lunar_calendar`]: lunar_calendar

mod civil;
pub mod date;
pub mod lunar_calendar;
pub mod solar_term;

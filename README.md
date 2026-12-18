# RUST基础工具包

| 路径               | package name        | 描述       |
|--------------------|---------------------|------------|
| crates/toolkit-core | aurora-toolkit-core | 核心工具包 |
| crates/toolkit-core-ffi | aurora-toolkit-core-ffi | 供 Java FFM 调用的 C ABI 动态库（不发布到 crates.io） |

## 工具包内容

### aurora-toolkit-core

核心工具库，包含以下模块：

- `map::bit_map`：定长二进制位图，支持按位读写、翻转、批量设置/清空、统计，以及向前/向后查找置位位与清零位。
- `number::double_arith`：基于 `rust_decimal` 的 `f64` 精度运算，提供加、减、乘、除、舍入、取余、乘方、比较等操作，避免二进制浮点误差。
- `id::system_uuid`：获取当前计算机的系统 UUID，支持 Windows、Linux 和 macOS。
- `id::machine_serial`：按硬件来源分别获取整机、主板、机箱序列号，各接口独立回退且支持占位值识别。
- `id::snowflake`：Twitter Snowflake 分布式 ID 生成器，支持节点配置、批量生成与 ID 解析。
- `calendar::date`：公历日期 `Date`，支持日期比较、日期加减（天/周/月/年）以及计算两个日期之间的天数差。
- `calendar::lunar_calendar`：基于 1900–2100 年农历数据表的公历与农历互转，提供农历日期/月份中文名称（闰月自动带“闰”前缀）、农历日期名称以及十二生肖。
- `calendar::solar_term`：基于 1900–3000 年节气数据表的二十四节气查询，提供 `SolarTerm` 枚举（中文名/拼音）、节气名称、节气日期以及节气月序查询。
- `calendar::ganzhi`：天干地支、六十甲子、干支纪年/月/日，以及时辰和刻数工具。

详细 API 说明见 [crates/toolkit-core/README.md](crates/toolkit-core/README.md)。

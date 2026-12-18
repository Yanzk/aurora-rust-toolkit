# RUST基础工具包

| 路径               | package name        | 描述       |
|--------------------|---------------------|------------|
| crates/toolkit-core | aurora-toolkit-core | 核心工具包 |
| crates/toolkit-core-ffi | aurora-toolkit-core-ffi | 供 Java FFM 调用的 C ABI 动态库（不发布到 crates.io） |

# 工具包内有人

* aurora-toolkit-core
    * bit_map: 二进制按位工具
    * double_arith: f64精度运算工具，内部使用rust_decimal 实现
    * calendar: 公历与农历日期互转、农历日期/月份/生肖的中文名称以及二十四节气查询

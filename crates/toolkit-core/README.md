# aurora-toolkit-core

Aurora Toolkit 的核心工具库（Rust）：提供**定长二进制位图**和**基于 `rust_decimal` 的高精度 `f64` 运算**。

## 安装

```toml
[dependencies]
aurora-toolkit-core = "0.1"
```

或使用 cargo：

```bash
cargo add aurora-toolkit-core
```

## 模块

### `map::bit_map` — 定长二进制位图

按 64 位一行（`u64`）存储的固定长度位图，适合密集表示布尔状态并支持快速位查找。

- 创建：`BitMap::try_new(len)`，长度必须大于 0；
- 按位读写：`set` / `clear` / `get` / `flip`；
- 批量操作：`set_all` / `clear_all`；
- 统计：`cardinality`、`is_all_clear`；
- 查找：`next_set_bit` / `next_clear_bit`（向后），`previous_set_bit` / `previous_clear_bit`（向前）；
- 调试打印：`print_binary` / `print_binary_range`。

```rust
use aurora_toolkit_core::map::bit_map::BitMap;

let mut bm = BitMap::try_new(64).unwrap();
bm.set(5).unwrap();
assert!(bm.get(5).unwrap());
assert_eq!(bm.next_set_bit(0).unwrap(), Some(5));
assert_eq!(bm.cardinality(), 1);
```

### `number::double_arith` — `f64` 精度运算

内部使用 `rust_decimal::Decimal` 做十进制运算，规避二进制浮点误差：

- 四则运算：`add`、`sub`、`mul`、`mul_scaled`、`div`、`div_scaled`；
- 大小与符号：`max`、`min`、`compare`、`abs`、`negate`、`sign_num`；
- 舍入：`scale` 以及 `round`、`ceiling`、`floor`、`up`、`down`、`half_even`；
- 其他：`modulus`、`power_int`、`power_f64`、`get_scale`。

```rust
use aurora_toolkit_core::number::double_arith::{add, div, round};

assert_eq!(add(0.1, 0.2), Some(0.3));
assert_eq!(div(1.0, 3.0), Some(0.3333333333));
assert_eq!(round(1.005, 2), Some(1.01));
```

精度说明：

- 入参通过 `Decimal::from_f64` 转换，`0.1` 会被当作精确的十进制 `0.1`；
- `Decimal` 最多支持约 28~29 位有效数字，默认除法保留 10 位小数（`DEF_DIV_SCALE`）；
- 除 `power_f64` 外，所有函数返回 `Option<f64>`：入参为 `NaN` / `±∞`、超出 `Decimal` 范围、除数为 0 或结果溢出时返回 `None`；
- `power_f64` 使用标准库 `f64::powf`，不是精确十进制运算。

## 许可证

MIT

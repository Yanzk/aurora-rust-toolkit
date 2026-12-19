# aurora-toolkit-core-ffi

`aurora-toolkit-core` 的 C ABI 动态库封装，供 Java FFM 或其他支持 C ABI 的运行时调用。

本 crate 是 workspace 内部构建层，**不发布到 crates.io**。

## 当前导出函数

| 函数 | 返回类型 | 说明 |
|---|---|---|
| `aurora_toolkit_ffi_version()` | `const char *` | 返回版本号静态 C 字符串，调用方无需释放 |
| `aurora_toolkit_system_uuid()` | `AuroraToolkitResult` | 返回系统 UUID 或失败信息 |
| `aurora_toolkit_machine_system_serial()` | `AuroraToolkitResult` | 返回整机/系统序列号或失败信息 |

### `AuroraToolkitResult`

字符串类接口统一返回下面的结构体（Rust 侧为 `#[repr(C)]`）：

```c
typedef struct {
    int32_t status;              /* 0 成功，非 0 失败 */
    const char *value;           /* 成功时为结果字符串，失败时为 NULL */
    const char *error_message;   /* 失败时为错误信息，成功时为 NULL */
} AuroraToolkitResult;
```

状态码：

| 状态码 | Rust 常量 | 含义 |
|---|---|---|
| `0` | `AURORA_TOOLKIT_STATUS_OK` | 成功，`value` 非空、`error_message` 为空指针 |
| `1` | `AURORA_TOOLKIT_STATUS_UNAVAILABLE` | 值不可用（无读取权限，或文件、系统 API 读取失败等） |
| `2` | `AURORA_TOOLKIT_STATUS_INVALID_VALUE` | 值无效（UUID 缺失、为占位值或格式非法，或结果包含 NUL 字节） |
| `3` | `AURORA_TOOLKIT_STATUS_PANIC` | FFI 边界捕获到 panic |
| `4` | `AURORA_TOOLKIT_STATUS_UNSUPPORTED` | 当前平台不支持该能力 |

上述 Rust 常量不会导出为 C 符号，C/Java 侧直接使用数值 `0` / `1` / `2` / `3` / `4`。
`status != 0` 时总是 `value == NULL` 且 `error_message` 非空，可以直接展示
`error_message`。

结构体按 C ABI 自然对齐：64 位平台下 `status` 后有 4 字节填充，字段偏移依次为
`0`、`8`、`16`，总大小 24 字节。Java FFM 布局示例：

```java
var AURORA_TOOLKIT_RESULT = MemoryLayout.structLayout(
    ValueLayout.JAVA_INT.withName("status"),
    MemoryLayout.paddingLayout(4),
    ValueLayout.ADDRESS.withName("value"),
    ValueLayout.ADDRESS.withName("error_message")
);
```

`value` 与 `error_message` 都指向进程生命周期内有效的只读静态内存，调用方不需要
也不能释放。每个接口的结果在首次调用时初始化并缓存，后续调用返回相同的指针与内容。

`aurora_toolkit_system_uuid()` 成功时 `value` 为小写、带连字符的 36 字符 UUID；
失败时 `error_message` 为底层 `SystemUuidError` 的具体错误信息，`status` 按错误类型
映射：`UnsupportedPlatform` → `4`，`Unavailable` → `1`，`InvalidFormat` → `2`。

`aurora_toolkit_machine_system_serial()` 封装
`aurora_toolkit_core::id::machine_serial::get_system_serial()`，成功时 `value`
为整机/系统（System / Product）序列号。序列号仅做 `trim`，不保证跨平台格式或
大小写一致；不可用时返回状态 `1`，`error_message` 为底层返回的错误信息。

## 目标平台与产物

需要按以下 Rust target 编译：

| 平台 | Rust target | 产物 |
|---|---|---|
| macOS Apple Silicon | `aarch64-apple-darwin` | `target/aarch64-apple-darwin/release/libaurora_toolkit_core_ffi.dylib` |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `target/x86_64-unknown-linux-gnu/release/libaurora_toolkit_core_ffi.so` |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | `target/aarch64-unknown-linux-gnu/release/libaurora_toolkit_core_ffi.so` |
| Windows x64 | `x86_64-pc-windows-msvc` | `target/x86_64-pc-windows-msvc/release/aurora_toolkit_core_ffi.dll` |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `target/aarch64-pc-windows-msvc/release/aurora_toolkit_core_ffi.dll` |

## 构建依赖

```bash
# Rust target
rustup target add \
  aarch64-apple-darwin \
  x86_64-unknown-linux-gnu \
  aarch64-unknown-linux-gnu \
  x86_64-pc-windows-msvc \
  aarch64-pc-windows-msvc

# Linux 交叉编译（Zig 提供 glibc sysroot）
cargo install cargo-zigbuild
# 另需安装 zig 放到 PATH 中，例如 macOS: brew install zig

# Windows 交叉编译
cargo install cargo-xwin
# macOS 上 cargo-xwin 会自动寻找 Xcode clang 和 rust-lld；
# 如果当前环境没有可用的 clang-cl/lld-link，需要安装 LLVM 并加入 PATH
```

## 构建

在仓库根目录执行：

```bash
# 全部目标
bash crates/toolkit-core-ffi/scripts/build-all.sh

# 单个目标示例
cargo build -p aurora-toolkit-core-ffi --release --target aarch64-apple-darwin
cargo zigbuild -p aurora-toolkit-core-ffi --release --target x86_64-unknown-linux-gnu.2.17
cargo zigbuild -p aurora-toolkit-core-ffi --release --target aarch64-unknown-linux-gnu.2.17
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/ignore:4099" \
  cargo xwin build -p aurora-toolkit-core-ffi --release --target x86_64-pc-windows-msvc
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/ignore:4099" \
  cargo xwin build -p aurora-toolkit-core-ffi --release --target aarch64-pc-windows-msvc
```

`build-all.sh` 会将产物复制到 `dist/ffi/<平台>/`，例如
`dist/ffi/linux-x86_64/libaurora_toolkit_core_ffi.so`。

Linux 产物使用 glibc 2.17 基线构建，便于在较旧的 Linux 发行版上加载；
目标路径仍是不带 `.2.17` 后缀的 Rust target 名称。
Windows 产物使用静态 CRT，不额外依赖 VC++ 运行库。

## 本地测试

```bash
cargo test -p aurora-toolkit-core-ffi
```

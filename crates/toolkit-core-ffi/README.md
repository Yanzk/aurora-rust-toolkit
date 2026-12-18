# aurora-toolkit-core-ffi

`aurora-toolkit-core` 的 C ABI 动态库封装，供 Java FFM 或其他支持 C ABI 的运行时调用。

本 crate 是 workspace 内部构建层，**不发布到 crates.io**。

## 当前导出函数

| 函数 | 说明 |
|---|---|
| `aurora_toolkit_ffi_version()` | 返回版本号静态 C 字符串，调用方无需释放 |
| `aurora_toolkit_double_add(a, b, out)` | 精确计算 `a + b` 并写入 `*out` |

状态码：

| 值 | 常量 | 含义 |
|---|---|---|
| `0` | `AURORA_FFI_OK` | 成功 |
| `1` | `AURORA_FFI_ERR_INVALID_ARGUMENT` | 参数无效或底层操作返回 `None` |
| `2` | `AURORA_FFI_ERR_NULL_POINTER` | 传入空指针 |
| `3` | `AURORA_FFI_ERR_PANIC` | FFI 边界捕获到 panic |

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

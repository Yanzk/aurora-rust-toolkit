//! Aurora Toolkit Core 的 C ABI 导出层。
//!
//! 本 crate 只负责把 `aurora-toolkit-core` 的能力包装成可供 Java FFM（以及
//! 其他支持 C ABI 的运行时）调用的动态库，不发布到 crates.io。
//!
//! 当前提供两个起始导出函数作为调用约定示例：
//!
//! - [`aurora_toolkit_ffi_version`]：返回 FFI 库版本号；
//! - [`aurora_toolkit_double_add`]：对 `double_arith::add` 的 C ABI 包装。
//!
//! 约定：
//! - 返回值使用 [`AURORA_FFI_OK`] / [`AURORA_FFI_ERR_*`] 状态码；
//! - 输出通过调用方提供的指针写入，调用前必须保证指针有效；
//! - 指针参数为 `NULL` 时返回 [`AURORA_FFI_ERR_NULL_POINTER`]；
//! - 导出函数用 `catch_unwind` 避免 Rust panic 越过 FFI 边界。

#![warn(missing_docs)]

use std::ffi::c_char;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// 操作成功。
pub const AURORA_FFI_OK: i32 = 0;
/// 参数不合法或底层操作返回 `None`。
pub const AURORA_FFI_ERR_INVALID_ARGUMENT: i32 = 1;
/// 调用方传入了空指针。
pub const AURORA_FFI_ERR_NULL_POINTER: i32 = 2;
/// 导出边界内部捕获到 panic。
pub const AURORA_FFI_ERR_PANIC: i32 = 3;

const VERSION_CSTR: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");

/// 返回 FFI 库版本号的静态 C 字符串。
///
/// 返回的指针指向只读静态内存，调用方不需要释放，也不能修改。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_ffi_version() -> *const c_char {
    VERSION_CSTR.as_ptr().cast()
}

/// 计算两个 `f64` 的精确和，结果写入 `out`。
///
/// 返回 [`AURORA_FFI_OK`] 时 `out` 的值有效；返回其他状态码时 `out`
/// 不会被修改。`out` 不得为空指针。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_double_add(a: f64, b: f64, out: *mut f64) -> i32 {
    if out.is_null() {
        return AURORA_FFI_ERR_NULL_POINTER;
    }

    match catch_unwind(AssertUnwindSafe(|| {
        aurora_toolkit_core::number::double_arith::add(a, b)
    })) {
        Ok(Some(value)) => {
            // SAFETY: out 已检查非空，调用方保证其指向可写的 f64。
            unsafe {
                *out = value;
            }
            AURORA_FFI_OK
        }
        Ok(None) => AURORA_FFI_ERR_INVALID_ARGUMENT,
        Err(_) => AURORA_FFI_ERR_PANIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn version_returns_c_string() {
        let ptr = aurora_toolkit_ffi_version();
        assert!(!ptr.is_null());
        // SAFETY: 函数返回指向静态 NUL 结尾字符串的指针。
        let version = unsafe { CStr::from_ptr(ptr) }
            .to_str()
            .expect("版本号应为 UTF-8");
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn double_add_writes_result() {
        let mut result = 0.0;
        let status = aurora_toolkit_double_add(0.1, 0.2, &mut result);
        assert_eq!(status, AURORA_FFI_OK);
        assert!((result - 0.3).abs() < 1e-15);
    }

    #[test]
    fn double_add_rejects_null_pointer() {
        let status = aurora_toolkit_double_add(1.0, 2.0, std::ptr::null_mut());
        assert_eq!(status, AURORA_FFI_ERR_NULL_POINTER);
    }

    #[test]
    fn double_add_rejects_invalid_input() {
        let mut result = 42.0;
        let status = aurora_toolkit_double_add(f64::NAN, 1.0, &mut result);
        assert_eq!(status, AURORA_FFI_ERR_INVALID_ARGUMENT);
        assert_eq!(result, 42.0);
    }
}

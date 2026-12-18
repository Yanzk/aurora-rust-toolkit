//! Aurora Toolkit Core 的 C ABI 导出层。
//!
//! 本 crate 只负责把 `aurora-toolkit-core` 的能力包装成可供 Java FFM（以及
//! 其他支持 C ABI 的运行时）调用的动态库，不发布到 crates.io。
//!
//! 当前提供：
//!
//! - [`aurora_toolkit_ffi_version`]：返回 FFI 库版本号；
//! - [`aurora_toolkit_system_uuid`]：返回当前计算机的系统 UUID。
//!
//! 约定：
//! - 返回的字符串指针指向进程生命周期内有效的只读静态内存，调用方无需释放；
//! - 系统 UUID 不可用或边界捕获到 panic 时返回空指针；
//! - 导出函数用 `catch_unwind` 避免 Rust panic 越过 FFI 边界。

#![warn(missing_docs)]

use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::OnceLock;

const VERSION_CSTR: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
static SYSTEM_UUID_CSTR: OnceLock<Option<CString>> = OnceLock::new();

/// 返回 FFI 库版本号的静态 C 字符串。
///
/// 返回的指针指向只读静态内存，调用方不需要释放，也不能修改。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_ffi_version() -> *const c_char {
    VERSION_CSTR.as_ptr().cast()
}

/// 返回当前计算机系统 UUID 的静态 C 字符串。
///
/// UUID 为小写、带连字符的 36 字符格式。返回值在首次调用时初始化，
/// 指针指向进程生命周期内有效的只读静态内存，调用方不需要释放，也不能修改。
///
/// 系统 UUID 不可用（例如平台不支持、没有读取权限、缺少有效 UUID）或
/// FFI 边界捕获到 panic 时返回空指针。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_system_uuid() -> *const c_char {
    SYSTEM_UUID_CSTR
        .get_or_init(|| {
            catch_unwind(AssertUnwindSafe(|| {
                aurora_toolkit_core::id::system_uuid::get_system_uuid()
            }))
            .ok()
            .flatten()
            .and_then(|uuid| CString::new(uuid).ok())
        })
        .as_ref()
        .map_or(ptr::null(), |uuid| uuid.as_ptr())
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
    fn system_uuid_returns_stable_c_string() {
        let first = aurora_toolkit_system_uuid();
        let second = aurora_toolkit_system_uuid();
        assert_eq!(first, second);

        if first.is_null() {
            return;
        }

        // SAFETY: 函数返回指向静态 NUL 结尾字符串的指针。
        let uuid = unsafe { CStr::from_ptr(first) }
            .to_str()
            .expect("系统 UUID 应为 UTF-8");
        assert_eq!(uuid.len(), 36);
        assert_eq!(uuid, uuid.to_ascii_lowercase());
        assert_eq!(
            uuid.as_bytes().iter().filter(|byte| **byte == b'-').count(),
            4
        );
        assert!(
            uuid.bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        );
    }
}

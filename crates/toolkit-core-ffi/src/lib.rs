//! Aurora Toolkit Core 的 C ABI 导出层。
//!
//! 本 crate 只负责把 `aurora-toolkit-core` 的能力包装成可供 Java FFM（以及
//! 其他支持 C ABI 的运行时）调用的动态库，不发布到 crates.io。
//!
//! 当前提供：
//!
//! - [`aurora_toolkit_ffi_version`]：返回 FFI 库版本号；
//! - [`aurora_toolkit_system_uuid`]：返回当前计算机的系统 UUID；
//! - [`aurora_toolkit_machine_system_serial`]：返回当前计算机的整机/系统序列号。
//!
//! 约定：
//! - [`aurora_toolkit_system_uuid`] 与 [`aurora_toolkit_machine_system_serial`]
//!   返回 [`AuroraToolkitResult`]。`status == 0` 表示成功，此时 `value` 为结果字符串、
//!   `error_message` 为空指针；`status != 0` 表示失败，此时 `value` 为空指针、
//!   `error_message` 为错误信息；
//! - 返回的字符串指针指向进程生命周期内有效的只读静态内存，调用方无需释放；
//! - 导出函数用 `catch_unwind` 避免 Rust panic 越过 FFI 边界。

#![warn(missing_docs)]

use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::OnceLock;

use aurora_toolkit_core::id::system_uuid::SystemUuidError;

/// 调用成功。
pub const AURORA_TOOLKIT_STATUS_OK: i32 = 0;
/// 请求的值不可用（例如没有读取权限，或文件、系统 API 读取失败）。
pub const AURORA_TOOLKIT_STATUS_UNAVAILABLE: i32 = 1;
/// 请求的值无效（例如 UUID 缺失、为占位值或格式非法，或结果包含 NUL 字节）。
pub const AURORA_TOOLKIT_STATUS_INVALID_VALUE: i32 = 2;
/// FFI 边界捕获到 panic。
pub const AURORA_TOOLKIT_STATUS_PANIC: i32 = 3;
/// 当前平台不支持该能力。
pub const AURORA_TOOLKIT_STATUS_UNSUPPORTED: i32 = 4;

const VERSION_CSTR: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");

/// 字符串类 FFI 接口的统一返回值。
///
/// C 侧布局等价于：
///
/// ```c
/// typedef struct {
///     int32_t status;
///     const char *value;
///     const char *error_message;
/// } AuroraToolkitResult;
/// ```
///
/// - `status == 0`（[`AURORA_TOOLKIT_STATUS_OK`]）：调用成功，`value` 非空且
///   `error_message` 为空指针；
/// - `status != 0`：调用失败，`value` 为空指针且 `error_message` 非空。
///
/// `value` 与 `error_message` 都指向进程生命周期内有效的只读静态内存，
/// 调用方不需要也不能释放。结果在首次调用时初始化并缓存，同一接口后续调用返回
/// 相同的指针与内容。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuroraToolkitResult {
    /// 状态码：`0` 成功，非 `0` 失败，取值见 `AURORA_TOOLKIT_STATUS_*` 常量。
    pub status: i32,
    /// 成功时的结果字符串（UTF-8、NUL 结尾）；失败时为空指针。
    pub value: *const c_char,
    /// 失败时的错误信息（UTF-8、NUL 结尾）；成功时为空指针。
    pub error_message: *const c_char,
}

/// 缓存的、同时持有结果值或错误信息的内部结果。
struct CachedResult {
    status: i32,
    value: Option<CString>,
    error_message: Option<CString>,
}

impl CachedResult {
    fn success(value: String) -> Self {
        match CString::new(value) {
            Ok(value) => Self {
                status: AURORA_TOOLKIT_STATUS_OK,
                value: Some(value),
                error_message: None,
            },
            Err(_) => Self::failure(
                AURORA_TOOLKIT_STATUS_INVALID_VALUE,
                "result contains a NUL byte and cannot be converted to a C string",
            ),
        }
    }

    fn failure(status: i32, message: impl AsRef<str>) -> Self {
        let error_message = CString::new(message.as_ref()).unwrap_or_else(|_| {
            CString::new("error message contains a NUL byte")
                .expect("static error message must not contain NUL")
        });
        Self {
            status,
            value: None,
            error_message: Some(error_message),
        }
    }

    fn as_ffi(&self) -> AuroraToolkitResult {
        AuroraToolkitResult {
            status: self.status,
            value: self
                .value
                .as_ref()
                .map_or(ptr::null(), |value| value.as_ptr()),
            error_message: self
                .error_message
                .as_ref()
                .map_or(ptr::null(), |message| message.as_ptr()),
        }
    }
}

static SYSTEM_UUID_RESULT: OnceLock<CachedResult> = OnceLock::new();
static MACHINE_SYSTEM_SERIAL_RESULT: OnceLock<CachedResult> = OnceLock::new();

/// 返回 FFI 库版本号的静态 C 字符串。
///
/// 返回的指针指向只读静态内存，调用方不需要释放，也不能修改。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_ffi_version() -> *const c_char {
    VERSION_CSTR.as_ptr().cast()
}

/// 返回当前计算机系统 UUID 的结果。
///
/// 成功时 `value` 为小写、带连字符的 36 字符 UUID。失败时 `error_message`
/// 为底层 [`SystemUuidError`] 的具体错误信息，`status` 按错误类型映射为：
///
/// - [`SystemUuidError::UnsupportedPlatform`]：
///   [`AURORA_TOOLKIT_STATUS_UNSUPPORTED`]；
/// - [`SystemUuidError::Unavailable`]：[`AURORA_TOOLKIT_STATUS_UNAVAILABLE`]；
/// - [`SystemUuidError::InvalidFormat`]：[`AURORA_TOOLKIT_STATUS_INVALID_VALUE`]。
///
/// FFI 边界捕获到 panic 时 `status` 为 [`AURORA_TOOLKIT_STATUS_PANIC`]。
///
/// 返回的字符串指针指向进程生命周期内有效的只读静态内存，调用方不需要释放，
/// 也不能修改。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_system_uuid() -> AuroraToolkitResult {
    SYSTEM_UUID_RESULT
        .get_or_init(|| {
            match catch_unwind(AssertUnwindSafe(|| {
                aurora_toolkit_core::id::system_uuid::get_system_uuid()
            })) {
                Ok(Ok(uuid)) => CachedResult::success(uuid),
                Ok(Err(error)) => {
                    CachedResult::failure(system_uuid_error_status(&error), error.to_string())
                }
                Err(_) => CachedResult::failure(
                    AURORA_TOOLKIT_STATUS_PANIC,
                    "panicked while obtaining system UUID",
                ),
            }
        })
        .as_ffi()
}

/// 把系统 UUID 错误映射为 FFI 状态码。
fn system_uuid_error_status(error: &SystemUuidError) -> i32 {
    match error {
        SystemUuidError::UnsupportedPlatform => AURORA_TOOLKIT_STATUS_UNSUPPORTED,
        SystemUuidError::Unavailable(_) => AURORA_TOOLKIT_STATUS_UNAVAILABLE,
        SystemUuidError::InvalidFormat => AURORA_TOOLKIT_STATUS_INVALID_VALUE,
        // SystemUuidError 标记为 non_exhaustive，新增变体时按不可用处理。
        _ => AURORA_TOOLKIT_STATUS_UNAVAILABLE,
    }
}

/// 返回当前计算机整机/系统（System / Product）序列号的结果。
///
/// 成功时 `value` 为去除首尾空白的序列号，不保证不同平台的格式或大小写一致；
/// 序列号不可用（例如平台不支持、没有读取权限、缺少有效序列号）时 `status` 为
/// [`AURORA_TOOLKIT_STATUS_UNAVAILABLE`]，`error_message` 为底层返回的错误信息；
/// FFI 边界捕获到 panic 时 `status` 为 [`AURORA_TOOLKIT_STATUS_PANIC`]。
///
/// 返回的字符串指针指向进程生命周期内有效的只读静态内存，调用方不需要释放，
/// 也不能修改。
#[unsafe(no_mangle)]
pub extern "C" fn aurora_toolkit_machine_system_serial() -> AuroraToolkitResult {
    MACHINE_SYSTEM_SERIAL_RESULT
        .get_or_init(|| {
            match catch_unwind(AssertUnwindSafe(|| {
                aurora_toolkit_core::id::machine_serial::get_system_serial()
            })) {
                Ok(Ok(serial)) => CachedResult::success(serial),
                Ok(Err(error)) => {
                    CachedResult::failure(AURORA_TOOLKIT_STATUS_UNAVAILABLE, error.to_string())
                }
                Err(_) => CachedResult::failure(
                    AURORA_TOOLKIT_STATUS_PANIC,
                    "panicked while obtaining system serial number",
                ),
            }
        })
        .as_ffi()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    /// 校验结果结构体字段的一致性，成功时返回结果字符串。
    fn check_result(result: AuroraToolkitResult) -> Option<String> {
        if result.status == AURORA_TOOLKIT_STATUS_OK {
            assert!(!result.value.is_null());
            assert!(result.error_message.is_null());
            // SAFETY: 成功时 value 指向静态 NUL 结尾字符串。
            let value = unsafe { CStr::from_ptr(result.value) }
                .to_str()
                .expect("结果应为 UTF-8")
                .to_owned();
            assert!(!value.is_empty());
            Some(value)
        } else {
            assert!(result.value.is_null());
            assert!(!result.error_message.is_null());
            // SAFETY: 失败时 error_message 指向静态 NUL 结尾字符串。
            let message = unsafe { CStr::from_ptr(result.error_message) }
                .to_str()
                .expect("错误信息应为 UTF-8");
            assert!(!message.is_empty());
            None
        }
    }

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
    fn system_uuid_returns_stable_result() {
        let first = aurora_toolkit_system_uuid();
        let second = aurora_toolkit_system_uuid();
        assert_eq!(first, second);

        let Some(uuid) = check_result(first) else {
            return;
        };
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

    #[test]
    fn machine_system_serial_returns_stable_result() {
        let first = aurora_toolkit_machine_system_serial();
        let second = aurora_toolkit_machine_system_serial();
        assert_eq!(first, second);

        let Some(serial) = check_result(first) else {
            return;
        };
        assert_eq!(serial, serial.trim());
    }

    #[test]
    fn value_with_nul_reports_invalid_value() {
        let result = CachedResult::success("bad\0value".to_owned()).as_ffi();
        assert_eq!(result.status, AURORA_TOOLKIT_STATUS_INVALID_VALUE);
        assert!(result.value.is_null());
        assert!(!result.error_message.is_null());
    }

    #[test]
    fn system_uuid_errors_map_to_ffi_statuses() {
        assert_eq!(
            system_uuid_error_status(&SystemUuidError::UnsupportedPlatform),
            AURORA_TOOLKIT_STATUS_UNSUPPORTED
        );
        assert_eq!(
            system_uuid_error_status(&SystemUuidError::Unavailable("read failed".to_owned())),
            AURORA_TOOLKIT_STATUS_UNAVAILABLE
        );
        assert_eq!(
            system_uuid_error_status(&SystemUuidError::InvalidFormat),
            AURORA_TOOLKIT_STATUS_INVALID_VALUE
        );
    }
}

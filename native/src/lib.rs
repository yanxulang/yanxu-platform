//! 言台原生后端。
//!
//! 公开边界是言序 ABI v2；Rust 模块同时作为 `rlib` 构建，以便协议、资源与无显示
//! 模型能够由普通单元测试覆盖。

pub mod abi;
pub mod accessibility;
pub mod backend;
pub mod bridge;
#[cfg(test)]
mod contract_snapshot;
pub mod data;
pub mod draw;
#[cfg(test)]
mod error_snapshot;
pub mod event;
pub mod model;
mod native_accessibility;
pub mod protocol;
#[cfg(test)]
mod protocol_snapshot;
pub mod render;
pub mod sync;
pub mod text;
pub mod windowing;

use abi::{NativeError, NativeModule, Value};
use backend::{HostApi, Operation, Output};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use yanxu_native_sdk::{ModuleBuilder, OwnedResource, SdkValue, validate_raw_host};

static MODULE: OnceLock<usize> = OnceLock::new();
static MODULE_NAME: &str = "yanxu-platform";
static PANIC_CODE: &[u8] = b"PLATFORM_BACKEND_PANIC";
static PANIC_MESSAGE: &[u8] = b"panic isolated inside yanxu-platform backend";

static RESOURCE_TYPES: &[&str] = &[
    "yanxu.platform.application",
    "yanxu.platform.window",
    "yanxu.platform.timer",
    "yanxu.platform.image",
    "yanxu.platform.font",
];

static FUNCTIONS: &[(&str, Operation)] = &[
    ("协议查询", Operation::ProtocolInfo),
    ("能力查询", Operation::Capabilities),
    ("应用创建", Operation::ApplicationCreate),
    ("窗口创建", Operation::WindowCreate),
    ("窗口命令", Operation::WindowCommand),
    ("窗口查询", Operation::WindowQuery),
    ("事件冲刷", Operation::FlushEvents),
    ("帧提交", Operation::SubmitFrame),
    ("绘制解码", Operation::InspectDraw),
    ("单调时间", Operation::MonotonicTime),
    ("关闭", Operation::Close),
    ("调试快照", Operation::DebugSnapshot),
    ("字体枚举", Operation::FontFamilies),
    ("字体匹配", Operation::FontMatch),
    ("字体加载", Operation::FontLoad),
    ("文字整形", Operation::TextShape),
    ("文字测量", Operation::TextMeasure),
    ("文字命中", Operation::TextHitTest),
    ("计时器创建", Operation::TimerCreate),
    ("计时器取消", Operation::TimerCancel),
    ("剪贴板读取", Operation::ClipboardRead),
    ("剪贴板写入", Operation::ClipboardWrite),
    ("文件对话框", Operation::FileDialog),
    ("图片加载", Operation::ImageLoad),
    ("图片查询", Operation::ImageInfo),
    ("输入法配置", Operation::ImeConfigure),
    ("光标设置", Operation::CursorSet),
    ("显示器查询", Operation::Displays),
    ("主题查询", Operation::Theme),
    ("应用运行", Operation::ApplicationRun),
    ("应用退出", Operation::ApplicationExit),
    ("事件唤醒", Operation::Wake),
    ("计时器查询", Operation::TimerQuery),
    ("绘制编码", Operation::DrawEncode),
    ("剪贴板读取图片", Operation::ClipboardReadImage),
    ("剪贴板写入图片", Operation::ClipboardWriteImage),
    ("帧提交反馈", Operation::SubmitFrameFeedback),
    ("无障碍更新", Operation::AccessibilityUpdate),
    ("无障碍查询", Operation::AccessibilityQuery),
    ("配额查询", Operation::ResourceLimitsQuery),
    ("配额配置", Operation::ResourceLimitsConfigure),
];

#[unsafe(no_mangle)]
pub extern "C" fn yanxu_native_module_v2() -> *const NativeModule {
    *MODULE.get_or_init(|| {
        let mut builder = ModuleBuilder::new(MODULE_NAME).capabilities(0b1111_1111);
        for &(name, operation) in FUNCTIONS {
            builder =
                builder.function_with_context(name, (operation as usize) as *mut c_void, dispatch);
        }
        for &resource_type in RESOURCE_TYPES {
            builder = builder.resource_type(resource_type);
        }
        builder.build_leaked() as usize
    }) as *const NativeModule
}

unsafe extern "C" fn dispatch(
    context: *mut c_void,
    arguments: *const Value,
    count: usize,
    host: *const abi::NativeHost,
    output: *mut Value,
    error: *mut NativeError,
) -> i32 {
    if output.is_null() {
        return fail(error, "PLATFORM_HOST_ABI", "输出指针为空");
    }
    unsafe { *output = Value::default() };
    if let Some(error) = unsafe { error.as_mut() } {
        *error = NativeError::default();
    }
    let validated_host = match unsafe { validate_raw_host(host) } {
        Ok(host) => HostApi(host),
        Err(_) => {
            return fail(
                error,
                "PLATFORM_HOST_ABI",
                "宿主 ABI 版本或结构体大小不匹配",
            );
        }
    };
    let Some(operation) = Operation::from_context(context) else {
        return fail(error, "PLATFORM_FUNCTION", "未知平台函数");
    };
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        let arguments = bridge::decode_arguments(arguments, count)?;
        backend::call(operation, &arguments, validated_host)
    }));
    match result {
        Ok(Ok(Output::Value(value))) => {
            unsafe { *output = bridge::encode_data(value) };
            abi::OK
        }
        Ok(Ok(Output::Resource(resource))) => {
            let owned =
                OwnedResource::from_boxed(resource.type_name, resource.parent, resource.resource);
            unsafe { *output = SdkValue::Resource(owned).into_raw() };
            abi::OK
        }
        Ok(Err(code)) => fail(error, code, "ABI v2 参数无效"),
        Err(_) => {
            if let Some(error) = unsafe { error.as_mut() } {
                *error = NativeError {
                    code: PANIC_CODE.as_ptr(),
                    code_length: PANIC_CODE.len(),
                    message: PANIC_MESSAGE.as_ptr(),
                    message_length: PANIC_MESSAGE.len(),
                };
            }
            abi::ERROR
        }
    }
}

fn fail(error: *mut NativeError, code: &'static str, message: &'static str) -> i32 {
    if let Some(error) = unsafe { error.as_mut() } {
        *error = NativeError {
            code: code.as_ptr(),
            code_length: code.len(),
            message: message.as_ptr(),
            message_length: message.len(),
        };
    }
    abi::ERROR
}

#[cfg(test)]
mod ffi_tests {
    use super::*;
    use std::ptr;

    #[test]
    fn exports_stable_abi_v2_descriptor() {
        let first = yanxu_native_module_v2();
        let second = yanxu_native_module_v2();
        assert_eq!(first, second);
        let descriptor = unsafe { &*first };
        assert_eq!(descriptor.abi_version, 2);
        assert_eq!(descriptor.struct_size, std::mem::size_of::<NativeModule>());
        assert_eq!(descriptor.name_length, MODULE_NAME.len());
        assert_eq!(descriptor.function_count, FUNCTIONS.len());
        assert_eq!(descriptor.function_count, 41);
        assert_eq!(FUNCTIONS[39].0, "配额查询");
        assert_eq!(FUNCTIONS[40].0, "配额配置");
        assert_eq!(descriptor.resource_type_count, RESOURCE_TYPES.len());
        assert!(descriptor.free_value.is_some());
    }

    #[test]
    fn failed_dispatch_clears_stale_output_and_returns_stable_error() {
        let host = abi::NativeHost {
            abi_version: abi::ABI,
            struct_size: std::mem::size_of::<abi::NativeHost>(),
            context: ptr::null_mut(),
            callback_retain: None,
            callback_release: None,
            callback_post: None,
            wake: None,
            pump: None,
            has_permission: None,
            resource_get: None,
            event_loop_id: 0,
            owner_thread_token: 0,
        };
        let mut output = Value {
            kind: abi::STRING,
            length: 99,
            ..Value::default()
        };
        let mut error = NativeError::default();

        let status = unsafe {
            dispatch(
                usize::MAX as *mut c_void,
                ptr::null(),
                0,
                &host,
                &mut output,
                &mut error,
            )
        };

        assert_eq!(status, abi::ERROR);
        assert_eq!(output.kind, abi::NULL);
        assert_eq!(output.length, 0);
        assert_eq!(
            unsafe { std::slice::from_raw_parts(error.code, error.code_length) },
            b"PLATFORM_FUNCTION"
        );
    }

    #[test]
    fn host_table_is_not_read_past_an_undersized_prefix() {
        let prefix = abi::NativeHostPrefix {
            abi_version: abi::ABI,
            struct_size: std::mem::size_of::<abi::NativeHostPrefix>(),
        };
        let host = (&raw const prefix).cast::<abi::NativeHost>();
        let mut output = Value::default();
        let mut error = NativeError::default();

        let status = unsafe {
            dispatch(
                ptr::null_mut(),
                ptr::null(),
                0,
                host,
                &mut output,
                &mut error,
            )
        };
        assert_eq!(status, abi::ERROR);
        assert_eq!(
            unsafe { std::slice::from_raw_parts(error.code, error.code_length) },
            b"PLATFORM_HOST_ABI"
        );
    }
}

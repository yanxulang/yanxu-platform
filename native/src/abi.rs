//! 与言序 1.1.7 `YanxuNative*V2` 一致的 C ABI 布局（复用官方 `yanxu-native-sdk` 定义）。

pub use yanxu_native_sdk::{
    ABI_VERSION as ABI, CallbackPostFn as CallbackPost, CallbackReleaseFn as CallbackRelease,
    CallbackRetainFn as CallbackRetain, DropResourceFn as DropResource, FLAG_RESOURCE_HANDLE,
    FLAG_TRUE, KIND_ARRAY as ARRAY, KIND_BOOL as BOOL, KIND_BYTES as BYTES,
    KIND_CALLBACK as CALLBACK, KIND_ERROR_VALUE as ERROR_VALUE, KIND_INTEGER as INTEGER,
    KIND_MAP as MAP, KIND_NULL as NULL, KIND_NUMBER as NUMBER, KIND_RESOURCE as RESOURCE,
    KIND_STRING as STRING, RawNativeCall as NativeCall, RawNativeConstant as NativeConstant,
    RawNativeError as NativeError, RawNativeFunction as NativeFunction,
    RawNativeHost as NativeHost, RawNativeHostPrefix as NativeHostPrefix,
    RawNativeModule as NativeModule, RawNativeResource as NativeResource, RawValue as Value,
    RawValueData as ValueData, STATUS_ERROR as ERROR, STATUS_OK as OK,
};

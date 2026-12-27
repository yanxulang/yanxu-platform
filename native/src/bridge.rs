//! ABI v2 值与内部 `Data` 的有界转换和所有权回收。

use crate::abi::*;
use crate::data::Data;
use std::collections::BTreeMap;

const MAX_ARGUMENTS: usize = 65_536;
const MAX_DEPTH: usize = 64;
const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;
const MAX_BINARY_BYTES: usize = 16 * 1024 * 1024;

/// 深拷贝一次 ABI v2 调用的借用参数。
///
/// # Safety
///
/// `arguments` 在 `count` 非零时必须指向至少 `count` 个调用期有效的 ABI v2 值；
/// 递归指针也必须满足 ABI v2 的借用约定。
pub unsafe fn decode_arguments(
    arguments: *const Value,
    count: usize,
) -> Result<Vec<Data>, &'static str> {
    if count > MAX_ARGUMENTS || (count > 0 && arguments.is_null()) {
        return Err("PLATFORM_VALUE_LIMIT");
    }
    let arguments = if count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(arguments, count) }
    };
    arguments
        .iter()
        .map(|value| unsafe { decode_value(value, 0) })
        .collect()
}

unsafe fn decode_value(value: &Value, depth: usize) -> Result<Data, &'static str> {
    if depth > MAX_DEPTH {
        return Err("PLATFORM_VALUE_LIMIT");
    }
    Ok(match value.kind {
        NULL => Data::Nil,
        BOOL => Data::Bool(value.flags & FLAG_TRUE != 0),
        INTEGER => Data::Integer(unsafe { value.data.integer }),
        NUMBER => {
            let number = unsafe { value.data.number };
            if !number.is_finite() {
                return Err("PLATFORM_VALUE_TYPE");
            }
            Data::Number(number)
        }
        STRING => Data::String(
            String::from_utf8(unsafe { copy_bytes(value, MAX_TEXT_BYTES) }?)
                .map_err(|_| "PLATFORM_VALUE_UTF8")?,
        ),
        BYTES => Data::Bytes(unsafe { copy_bytes(value, MAX_BINARY_BYTES) }?),
        ARRAY => {
            let count = usize::try_from(value.length).map_err(|_| "PLATFORM_VALUE_LIMIT")?;
            let values = unsafe { value_slice(value.data.items, count) }?;
            Data::Array(
                values
                    .iter()
                    .map(|value| unsafe { decode_value(value, depth + 1) })
                    .collect::<Result<Vec<_>, _>>()?,
            )
        }
        MAP => {
            let count = usize::try_from(value.length).map_err(|_| "PLATFORM_VALUE_LIMIT")?;
            let item_count = count.checked_mul(2).ok_or("PLATFORM_VALUE_LIMIT")?;
            let values = unsafe { value_slice(value.data.items, item_count) }?;
            let mut map = BTreeMap::new();
            for pair in values.as_chunks::<2>().0 {
                let Data::String(key) = (unsafe { decode_value(&pair[0], depth + 1) })? else {
                    return Err("PLATFORM_VALUE_TYPE");
                };
                let value = unsafe { decode_value(&pair[1], depth + 1) }?;
                if map.insert(key, value).is_some() {
                    return Err("PLATFORM_VALUE_TYPE");
                }
            }
            Data::Map(map)
        }
        RESOURCE if value.flags & FLAG_RESOURCE_HANDLE != 0 => {
            Data::Resource(unsafe { value.data.handle })
        }
        CALLBACK => Data::Callback(unsafe { value.data.handle }),
        _ => return Err("PLATFORM_VALUE_TYPE"),
    })
}

unsafe fn copy_bytes(value: &Value, limit: usize) -> Result<Vec<u8>, &'static str> {
    let length = usize::try_from(value.length).map_err(|_| "PLATFORM_VALUE_LIMIT")?;
    if length > limit {
        return Err("PLATFORM_VALUE_LIMIT");
    }
    if length == 0 {
        return Ok(Vec::new());
    }
    let pointer = unsafe { value.data.bytes };
    if pointer.is_null() {
        return Err("PLATFORM_VALUE_TYPE");
    }
    Ok(unsafe { std::slice::from_raw_parts(pointer, length) }.to_vec())
}

unsafe fn value_slice<'a>(
    pointer: *const Value,
    length: usize,
) -> Result<&'a [Value], &'static str> {
    if length > MAX_ARGUMENTS {
        return Err("PLATFORM_VALUE_LIMIT");
    }
    if length == 0 {
        return Ok(&[]);
    }
    if pointer.is_null() {
        return Err("PLATFORM_VALUE_TYPE");
    }
    Ok(unsafe { std::slice::from_raw_parts(pointer, length) })
}

fn data_to_sdk_value(data: Data) -> yanxu_native_sdk::SdkValue {
    use yanxu_native_sdk::SdkValue;

    match data {
        Data::Nil => SdkValue::Null,
        Data::Bool(value) => SdkValue::Bool(value),
        Data::Integer(value) => SdkValue::Integer(value),
        Data::Number(value) => SdkValue::Number(value),
        Data::String(value) => SdkValue::String(value),
        Data::Bytes(value) => SdkValue::Bytes(value),
        Data::Array(values) => SdkValue::Array(values.into_iter().map(data_to_sdk_value).collect()),
        Data::Map(values) => SdkValue::Map(
            values
                .into_iter()
                .map(|(key, value)| (SdkValue::String(key), data_to_sdk_value(value)))
                .collect(),
        ),
        Data::Resource(handle) => SdkValue::ResourceHandle(handle),
        Data::Callback(handle) => SdkValue::Callback(handle),
    }
}

#[must_use]
pub fn encode_data(data: Data) -> Value {
    data_to_sdk_value(data).into_raw()
}

/// 释放由本模块 `encode_data` 或资源输出创建的完整 ABI v2 值树。
pub use yanxu_native_sdk::free_raw_value as free_value;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn recursive_value_round_trips_and_frees_once() {
        let expected = Data::map([
            ("空", Data::Nil),
            ("逻辑", Data::Bool(true)),
            ("整数", Data::Integer(42)),
            ("小数", Data::Number(3.5)),
            ("文字", Data::String("中文".to_owned())),
            ("字节", Data::Bytes(vec![0, 255, 7])),
            (
                "列",
                Data::Array(vec![Data::Resource(8), Data::Callback(9)]),
            ),
        ]);
        let mut encoded = encode_data(expected.clone());
        let decoded = unsafe { decode_arguments(&encoded, 1) }.unwrap();
        assert_eq!(decoded, vec![expected]);
        unsafe { free_value(&mut encoded) };
        assert_eq!(encoded.kind, NULL);
        unsafe { free_value(&mut encoded) };
        assert_eq!(encoded.kind, NULL);
    }

    #[test]
    fn rejects_non_finite_number() {
        let value = Value {
            kind: NUMBER,
            data: ValueData { number: f64::NAN },
            ..Value::default()
        };
        assert_eq!(
            unsafe { decode_arguments(&value, 1) },
            Err("PLATFORM_VALUE_TYPE")
        );
    }

    #[test]
    fn rejects_null_non_empty_bytes() {
        let value = Value {
            kind: BYTES,
            length: 1,
            data: ValueData { bytes: ptr::null() },
            ..Value::default()
        };
        assert_eq!(
            unsafe { decode_arguments(&value, 1) },
            Err("PLATFORM_VALUE_TYPE")
        );
    }
}

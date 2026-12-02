use crate::NativePlugin;
use serde_json::{json, Value};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::OnceLock,
};
const MAX_REQUEST_BYTES: usize = 1024 * 1024;

fn dispatch(bytes: &[u8]) -> Value {
    static PLUGIN: OnceLock<NativePlugin> = OnceLock::new();
    match serde_json::from_slice(bytes) {
        Ok(input) => PLUGIN.get_or_init(NativePlugin::default).invoke(input),
        Err(_) => json!({"ok":false,"error":"Invalid native JSON request."}),
    }
}

#[no_mangle]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub extern "C" fn otools_plugin_invoke(
    input: *const u8,
    length: usize,
    output_length: *mut usize,
) -> *mut u8 {
    if output_length.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        *output_length = 0;
    }
    if input.is_null() {
        return std::ptr::null_mut();
    }
    let result = if length > MAX_REQUEST_BYTES {
        json!({"ok":false,"error":"Native request is too large."})
    } else {
        catch_unwind(AssertUnwindSafe(|| {
            dispatch(unsafe { std::slice::from_raw_parts(input, length) })
        }))
        .unwrap_or_else(|_| json!({"ok":false,"error":"Native signing command failed."}))
    };
    let bytes = serde_json::to_vec(&result)
        .unwrap_or_else(|_| br#"{"ok":false,"error":"Cannot serialize native response."}"#.to_vec())
        .into_boxed_slice();
    unsafe {
        *output_length = bytes.len();
    }
    Box::into_raw(bytes) as *mut u8
}

#[no_mangle]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub extern "C" fn otools_plugin_free(pointer: *mut u8, length: usize) {
    if !pointer.is_null() {
        unsafe {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                pointer, length,
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_json_is_an_error_and_owned_buffers_can_be_freed() {
        let input = b"not-json";
        let mut length = 0;
        let output = otools_plugin_invoke(input.as_ptr(), input.len(), &mut length);
        assert!(!output.is_null());
        let value: Value =
            serde_json::from_slice(unsafe { std::slice::from_raw_parts(output, length) }).unwrap();
        assert_eq!(value["ok"], false);
        otools_plugin_free(output, length);
        assert!(otools_plugin_invoke(std::ptr::null(), 0, &mut length).is_null());
        assert_eq!(length, 0);
    }
}

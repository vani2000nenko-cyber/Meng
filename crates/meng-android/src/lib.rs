//! Minimal Android bridge for Meng Core.
//!
//! The C ABI in this crate is intentionally small. The Android C++ layer
//! owns JNI conversion and the Java host owns the UI. No platform-specific
//! logic is added to `meng-core` itself.

use meng_core::{Manifest, CORE_API_VERSION};
use std::ffi::CString;
use std::os::raw::{c_char, c_int};

const DEMO_MANIFEST: &str = include_str!("../../../examples/demo-module/meng.module");

/// Return a newly allocated UTF-8 C string with the core API version.
/// The caller must release it with `meng_android_string_free`.
#[no_mangle]
pub extern "C" fn meng_android_core_api_version() -> *mut c_char {
    match CString::new(CORE_API_VERSION.to_string()) {
        Ok(value) => value.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Check the bundled example manifest against the running core API.
///
/// Returns 1 for compatible, 0 for incompatible and -1 for a parse error.
#[no_mangle]
pub extern "C" fn meng_android_check_demo_manifest() -> c_int {
    match Manifest::parse(DEMO_MANIFEST) {
        Ok(manifest) if manifest.core_api().matches(CORE_API_VERSION) => 1,
        Ok(_) => 0,
        Err(_) => -1,
    }
}

/// Release a string returned by `meng_android_core_api_version`.
///
/// # Safety
/// `value` must be null or a pointer returned by the allocation function
/// above, and it must not be freed more than once.
#[no_mangle]
pub unsafe extern "C" fn meng_android_string_free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: the caller guarantees that this is a live CString pointer.
        unsafe { drop(CString::from_raw(value)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn version_is_a_valid_owned_c_string() {
        let pointer = meng_android_core_api_version();
        assert!(!pointer.is_null());
        // SAFETY: the function returned a live CString allocation.
        let value = unsafe { CStr::from_ptr(pointer) }
            .to_str()
            .unwrap()
            .to_string();
        // SAFETY: this pointer was returned by the matching allocation function.
        unsafe { meng_android_string_free(pointer) };
        assert_eq!(value, CORE_API_VERSION.to_string());
    }

    #[test]
    fn bundled_manifest_is_accepted_by_current_core() {
        assert_eq!(meng_android_check_demo_manifest(), 1);
    }
}

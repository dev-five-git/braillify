use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr;

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn set_last_error(err: String) {
    LAST_ERROR.with(|e| {
        *e.borrow_mut() = Some(err);
    });
}

fn clear_last_error() {
    LAST_ERROR.with(|e| {
        *e.borrow_mut() = None;
    });
}

/// Convert a Rust `String` into a heap-allocated C string, recording any
/// embedded-NUL conversion failure on the thread-local error slot.
///
/// In practice `braillify::encode_to_unicode` and `encode_to_braille_font`
/// return only Braille Unicode codepoints (U+2800..=U+28FF) and printable
/// ASCII, never containing `'\0'`, so the `Err` arm is defensive. The helper
/// exists primarily so the failure path is directly unit-testable.
fn into_cstring_ptr_or_null(result: String) -> *mut c_char {
    match CString::new(result) {
        Ok(c_string) => c_string.into_raw(),
        Err(e) => {
            set_last_error(format!("CString conversion error: {}", e));
            ptr::null_mut()
        }
    }
}

/// 마지막 에러 메시지를 반환합니다. 호출자가 braillify_free_string으로 해제해야 합니다.
/// Returns the last error message. Caller must free with braillify_free_string.
#[unsafe(no_mangle)]
pub extern "C" fn braillify_get_last_error() -> *mut c_char {
    LAST_ERROR.with(|e| match e.borrow().as_ref() {
        Some(msg) => CString::new(msg.clone())
            .map(|s| s.into_raw())
            .unwrap_or(ptr::null_mut()),
        None => ptr::null_mut(),
    })
}

/// 텍스트를 점자 바이트 배열로 인코딩합니다.
/// Encodes text to braille byte array.
/// 성공 시 바이트 배열 포인터 반환, 실패 시 null 반환.
/// Returns byte array pointer on success, null on failure.
///
/// # Safety
/// `text` and `out_len` must be valid non-null pointers for the duration of the call.
/// `text` must point to a valid NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode(text: *const c_char, out_len: *mut usize) -> *mut u8 {
    clear_last_error();

    if text.is_null() || out_len.is_null() {
        set_last_error("Null pointer argument".to_string());
        return ptr::null_mut();
    }

    let c_str = unsafe { CStr::from_ptr(text) };
    let text_str = match c_str.to_str() {
        Ok(s) => s,
        Err(e) => {
            set_last_error(format!("Invalid UTF-8: {}", e));
            return ptr::null_mut();
        }
    };

    match braillify::encode(text_str) {
        Ok(result) => {
            unsafe { *out_len = result.len() };
            let boxed = result.into_boxed_slice();
            Box::into_raw(boxed) as *mut u8
        }
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// 텍스트를 점자 유니코드 문자열로 인코딩합니다.
/// Encodes text to braille unicode string.
///
/// # Safety
/// `text` must be a valid non-null pointer to a NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_to_unicode(text: *const c_char) -> *mut c_char {
    clear_last_error();

    if text.is_null() {
        set_last_error("Null pointer argument".to_string());
        return ptr::null_mut();
    }

    let c_str = unsafe { CStr::from_ptr(text) };
    let text_str = match c_str.to_str() {
        Ok(s) => s,
        Err(e) => {
            set_last_error(format!("Invalid UTF-8: {}", e));
            return ptr::null_mut();
        }
    };

    match braillify::encode_to_unicode(text_str) {
        Ok(result) => into_cstring_ptr_or_null(result),
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// 텍스트를 점자 폰트 문자열로 인코딩합니다.
/// Encodes text to braille font string.
///
/// # Safety
/// `text` must be a valid non-null pointer to a NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_to_braille_font(text: *const c_char) -> *mut c_char {
    clear_last_error();

    if text.is_null() {
        set_last_error("Null pointer argument".to_string());
        return ptr::null_mut();
    }

    let c_str = unsafe { CStr::from_ptr(text) };
    let text_str = match c_str.to_str() {
        Ok(s) => s,
        Err(e) => {
            set_last_error(format!("Invalid UTF-8: {}", e));
            return ptr::null_mut();
        }
    };

    match braillify::encode_to_braille_font(text_str) {
        Ok(result) => into_cstring_ptr_or_null(result),
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// # Safety
/// `value` must be null or a valid NUL-terminated string for the duration of the call.
unsafe fn read_str<'a>(value: *const c_char) -> Result<&'a str, String> {
    if value.is_null() {
        return Err("Null pointer argument".to_string());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map_err(|e| format!("Invalid UTF-8: {}", e))
}

/// 문맥("science", "math" 등)을 밝혀 텍스트를 점자 바이트 배열로 인코딩합니다.
/// Encodes text read in a named context to a braille byte array.
/// An unknown context is an error.
///
/// # Safety
/// `text`, `context` and `out_len` must be valid non-null pointers for the duration of the call.
/// `text` and `context` must point to valid NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_in_context(
    text: *const c_char,
    context: *const c_char,
    out_len: *mut usize,
) -> *mut u8 {
    clear_last_error();
    if out_len.is_null() {
        set_last_error("Null pointer argument".to_string());
        return ptr::null_mut();
    }
    let encoded = unsafe { read_str(text) }.and_then(|text| {
        let context = unsafe { read_str(context) }?;
        braillify::encode_in_context(text, context)
    });
    match encoded {
        Ok(result) => {
            unsafe { *out_len = result.len() };
            Box::into_raw(result.into_boxed_slice()) as *mut u8
        }
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// # Safety
/// `text` and `context` must be null or valid NUL-terminated strings for the duration of the call.
unsafe fn translate_in_context(
    text: *const c_char,
    context: *const c_char,
    translate: fn(&str, &str) -> Result<String, String>,
) -> *mut c_char {
    clear_last_error();
    let translated = unsafe { read_str(text) }.and_then(|text| {
        let context = unsafe { read_str(context) }?;
        translate(text, context)
    });
    match translated {
        Ok(result) => into_cstring_ptr_or_null(result),
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// 문맥을 밝혀 텍스트를 점자 유니코드 문자열로 인코딩합니다.
/// Encodes text read in a named context to a braille unicode string.
///
/// # Safety
/// `text` and `context` must be valid non-null pointers to NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_to_unicode_in_context(
    text: *const c_char,
    context: *const c_char,
) -> *mut c_char {
    unsafe { translate_in_context(text, context, braillify::encode_to_unicode_in_context) }
}

/// 문맥을 밝혀 텍스트를 점자 폰트 문자열로 인코딩합니다.
/// Encodes text read in a named context to a braille font string.
///
/// # Safety
/// `text` and `context` must be valid non-null pointers to NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_to_braille_font_in_context(
    text: *const c_char,
    context: *const c_char,
) -> *mut c_char {
    unsafe { translate_in_context(text, context, braillify::encode_to_braille_font_in_context) }
}

/// Rust에서 할당한 문자열을 해제합니다.
/// Frees a string allocated by Rust.
///
/// # Safety
/// `ptr` must be a pointer previously returned by this library from a string-returning FFI call,
/// and it must not be freed more than once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

/// Rust에서 할당한 바이트 배열을 해제합니다.
/// Frees a byte array allocated by Rust.
///
/// # Safety
/// `ptr` and `len` must come from `braillify_encode`, and `ptr` must not be freed more than once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_free_bytes(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        unsafe {
            let _ = Vec::from_raw_parts(ptr, len, len);
        }
    }
}

/// 플러그인 콜백이 결과를 남기는 자리. 호스트 언어에는 불투명한 포인터입니다.
/// Where a plugin callback leaves its result. Opaque to the host language.
pub use braillify::plugin::ffi::Output as BraillifyPluginOutput;

/// 언어 플러그인 콜백. 성공하면 `braillify_plugin_output_set` 을 부르고 0 을 돌려줍니다.
/// A language plugin callback: on success it calls `braillify_plugin_output_set`
/// and returns 0; on failure it returns nonzero, optionally after
/// `braillify_plugin_output_fail`.
pub use braillify::plugin::ffi::Encode as BraillifyPluginEncode;

/// Records the outcome of a plugin call: 0 or 1 as it says, -1 with the last
/// error set when it failed.
fn plugin_status(result: Result<bool, String>) -> c_int {
    clear_last_error();
    match result {
        Ok(flag) => c_int::from(flag),
        Err(e) => {
            set_last_error(e);
            -1
        }
    }
}

/// 콜백이 점역 결과(유니코드 점자)를 넘깁니다. 문자열은 복사됩니다.
/// Called by a plugin callback with its braille (Unicode braille patterns). The
/// string is copied. Returns 0, or -1 for a null pointer or invalid UTF-8.
///
/// # Safety
/// `output` must be the pointer the running callback was given, and `braille`
/// null or a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_output_set(
    output: *mut BraillifyPluginOutput,
    braille: *const c_char,
) -> c_int {
    unsafe { braillify::plugin::ffi::output_set(output, braille) }
}

/// 실패한 콜백이 이유를 넘깁니다. 문자열은 복사됩니다.
/// Called by a plugin callback that fails, with the reason. The string is copied.
///
/// # Safety
/// As `braillify_plugin_output_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_output_fail(
    output: *mut BraillifyPluginOutput,
    message: *const c_char,
) -> c_int {
    unsafe { braillify::plugin::ffi::output_fail(output, message) }
}

/// 언어 태그("ja" 등)에 콜백을 플러그인으로 등록합니다. 성공하면 0, 실패하면 -1.
/// Registers `encode` as the braille of `language` (a BCP 47 tag), replacing a
/// plugin already registered for it. Returns 0, or -1 with the last error set.
///
/// # Safety
/// `language` must be a valid NUL-terminated string. `encode` and `user_data`
/// must stay valid until the language is unregistered, and be usable from any
/// thread that encodes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_register(
    language: *const c_char,
    encode: Option<BraillifyPluginEncode>,
    user_data: *mut c_void,
) -> c_int {
    plugin_status(unsafe { read_str(language) }.and_then(|language| {
        let encode = encode.ok_or("Null pointer argument")?;
        unsafe { braillify::plugin::ffi::register(language, encode, user_data) }?;
        Ok(false)
    }))
}

/// 언어의 플러그인을 지웁니다. 있었으면 1, 없었으면 0, 실패하면 -1.
/// Removes the plugin of `language`: 1 when there was one, 0 when there was
/// none, -1 with the last error set for an unreadable argument.
///
/// # Safety
/// `language` must be null or a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_unregister(language: *const c_char) -> c_int {
    plugin_status(
        unsafe { read_str(language) }
            .map(|language| braillify::plugin::unregister(language).is_some()),
    )
}

/// 언어를 밝혀 텍스트를 점자 바이트 배열로 인코딩합니다. "ko" 는 내장입니다.
/// Encodes text in the braille of `language`: "ko", or a language with a
/// registered plugin. Fails for a text with an eight-dot cell.
///
/// # Safety
/// `language`, `text` and `out_len` must be valid non-null pointers for the
/// duration of the call; the strings must be NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_language(
    language: *const c_char,
    text: *const c_char,
    out_len: *mut usize,
) -> *mut u8 {
    clear_last_error();
    if out_len.is_null() {
        set_last_error("Null pointer argument".to_string());
        return ptr::null_mut();
    }
    let encoded = unsafe { read_str(text) }.and_then(|text| {
        let language = unsafe { read_str(language) }?;
        braillify::plugin::encode(language, text)
    });
    match encoded {
        Ok(result) => {
            unsafe { *out_len = result.len() };
            Box::into_raw(result.into_boxed_slice()) as *mut u8
        }
        Err(e) => {
            set_last_error(e);
            ptr::null_mut()
        }
    }
}

/// 언어를 밝혀 텍스트를 점자 유니코드 문자열로 인코딩합니다.
/// Encodes text in the braille of `language` to a braille unicode string.
///
/// # Safety
/// `language` and `text` must be valid non-null pointers to NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_language_to_unicode(
    language: *const c_char,
    text: *const c_char,
) -> *mut c_char {
    unsafe {
        translate_in_context(text, language, |text, language| {
            braillify::plugin::encode_to_unicode(language, text)
        })
    }
}

#[cfg(test)]
mod tests {
    //! FFI surface tests.
    //!
    //! Each exported function gets:
    //!   - happy path (valid UTF-8 input → non-null return)
    //!   - null-pointer guard (null input → null return + last_error set)
    //!   - invalid-UTF-8 guard (the CStr conversion error path)
    //!   - encode-error guard (e.g. emoji input rejected by `braillify::encode`)
    //!
    //! All allocations returned by the FFI are explicitly freed via the
    //! matching `braillify_free_*` calls so the leak-free path is exercised.
    use super::*;

    fn cstring(s: &str) -> CString {
        CString::new(s).expect("input must not contain NUL")
    }

    #[test]
    fn encode_happy_path_and_free() {
        let input = cstring("안녕");
        let mut out_len: usize = 0;
        let ptr = unsafe { braillify_encode(input.as_ptr(), &mut out_len) };
        assert!(!ptr.is_null());
        assert!(out_len > 0);
        unsafe { braillify_free_bytes(ptr, out_len) };
    }

    #[test]
    fn encode_null_pointer_sets_last_error() {
        let mut out_len: usize = 0;
        let ptr = unsafe { braillify_encode(std::ptr::null(), &mut out_len) };
        assert!(ptr.is_null());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        unsafe { braillify_free_string(err_ptr) };
    }

    #[test]
    fn encode_null_out_len_sets_last_error() {
        let input = cstring("a");
        let ptr = unsafe { braillify_encode(input.as_ptr(), std::ptr::null_mut()) };
        assert!(ptr.is_null());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        unsafe { braillify_free_string(err_ptr) };
    }

    #[test]
    fn encode_invalid_utf8_sets_last_error() {
        // Build a CString-shaped buffer with raw invalid-UTF-8 bytes.
        let bytes: [u8; 3] = [0xFF, 0xFE, 0x00];
        let ptr = bytes.as_ptr() as *const c_char;
        let mut out_len: usize = 0;
        let result = unsafe { braillify_encode(ptr, &mut out_len) };
        assert!(result.is_null());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        unsafe { braillify_free_string(err_ptr) };
    }

    #[test]
    fn encode_engine_failure_sets_last_error() {
        // 😀 (emoji) is not a supported CharType → braillify::encode returns Err.
        let input = cstring("😀");
        let mut out_len: usize = 0;
        let ptr = unsafe { braillify_encode(input.as_ptr(), &mut out_len) };
        assert!(ptr.is_null());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        unsafe { braillify_free_string(err_ptr) };
    }

    #[test]
    fn encode_to_unicode_happy_path() {
        let input = cstring("안녕");
        let ptr = unsafe { braillify_encode_to_unicode(input.as_ptr()) };
        assert!(!ptr.is_null());
        let cstr = unsafe { CStr::from_ptr(ptr) };
        assert!(!cstr.to_str().unwrap().is_empty());
        unsafe { braillify_free_string(ptr) };
    }

    #[test]
    fn encode_to_unicode_null_pointer() {
        let ptr = unsafe { braillify_encode_to_unicode(std::ptr::null()) };
        assert!(ptr.is_null());
    }

    #[test]
    fn encode_to_unicode_invalid_utf8() {
        let bytes: [u8; 3] = [0xFF, 0xFE, 0x00];
        let ptr = unsafe { braillify_encode_to_unicode(bytes.as_ptr() as *const c_char) };
        assert!(ptr.is_null());
    }

    #[test]
    fn encode_to_unicode_engine_failure() {
        let input = cstring("😀");
        let ptr = unsafe { braillify_encode_to_unicode(input.as_ptr()) };
        assert!(ptr.is_null());
    }

    #[test]
    fn encode_to_braille_font_happy_path() {
        let input = cstring("hi");
        let ptr = unsafe { braillify_encode_to_braille_font(input.as_ptr()) };
        assert!(!ptr.is_null());
        unsafe { braillify_free_string(ptr) };
    }

    #[test]
    fn encode_to_braille_font_null_pointer() {
        let ptr = unsafe { braillify_encode_to_braille_font(std::ptr::null()) };
        assert!(ptr.is_null());
    }

    #[test]
    fn encode_to_braille_font_invalid_utf8() {
        let bytes: [u8; 3] = [0xFF, 0xFE, 0x00];
        let ptr = unsafe { braillify_encode_to_braille_font(bytes.as_ptr() as *const c_char) };
        assert!(ptr.is_null());
    }

    #[test]
    fn encode_to_braille_font_engine_failure() {
        let input = cstring("😀");
        let ptr = unsafe { braillify_encode_to_braille_font(input.as_ptr()) };
        assert!(ptr.is_null());
    }

    fn take_string(ptr: *mut c_char) -> String {
        assert!(!ptr.is_null());
        let value = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_owned();
        unsafe { braillify_free_string(ptr) };
        value
    }

    #[test]
    fn context_functions_read_the_named_context() {
        let text = cstring("pOH");
        let context = cstring("science");
        let unicode = take_string(unsafe {
            braillify_encode_to_unicode_in_context(text.as_ptr(), context.as_ptr())
        });
        let font = take_string(unsafe {
            braillify_encode_to_braille_font_in_context(text.as_ptr(), context.as_ptr())
        });
        assert_eq!(unicode, "⠴⠏⠠⠕⠠⠓");
        assert_eq!(font, unicode);

        let mut out_len: usize = 0;
        let bytes =
            unsafe { braillify_encode_in_context(text.as_ptr(), context.as_ptr(), &mut out_len) };
        assert!(!bytes.is_null());
        assert_eq!(out_len, 6);
        unsafe { braillify_free_bytes(bytes, out_len) };
    }

    #[test]
    fn context_functions_reject_null_and_invalid_input() {
        let text = cstring("pOH");
        let invalid: [u8; 3] = [0xFF, 0xFE, 0x00];
        let null_context =
            unsafe { braillify_encode_to_unicode_in_context(text.as_ptr(), std::ptr::null()) };
        assert!(null_context.is_null());
        assert_eq!(
            take_string(braillify_get_last_error()),
            "Null pointer argument"
        );

        let invalid_text = unsafe {
            braillify_encode_to_braille_font_in_context(
                invalid.as_ptr() as *const c_char,
                text.as_ptr(),
            )
        };
        assert!(invalid_text.is_null());
        assert!(take_string(braillify_get_last_error()).starts_with("Invalid UTF-8"));

        let context = cstring("science");
        let null_len = unsafe {
            braillify_encode_in_context(text.as_ptr(), context.as_ptr(), std::ptr::null_mut())
        };
        assert!(null_len.is_null());
        let mut out_len: usize = 0;
        let unknown = cstring("chemistry");
        let failed =
            unsafe { braillify_encode_in_context(text.as_ptr(), unknown.as_ptr(), &mut out_len) };
        assert!(failed.is_null());
        assert_eq!(
            take_string(braillify_get_last_error()),
            "unknown context: chemistry"
        );
    }

    #[test]
    fn get_last_error_returns_null_when_no_error() {
        // Clear by running a happy-path call first.
        let input = cstring("a");
        let mut out_len: usize = 0;
        let ptr = unsafe { braillify_encode(input.as_ptr(), &mut out_len) };
        unsafe { braillify_free_bytes(ptr, out_len) };
        // Now the thread-local error must be empty.
        let err_ptr = braillify_get_last_error();
        assert!(err_ptr.is_null());
    }

    #[test]
    fn free_string_handles_null() {
        // Must not panic on a null pointer.
        unsafe { braillify_free_string(std::ptr::null_mut()) };
    }

    #[test]
    fn free_bytes_handles_null() {
        unsafe { braillify_free_bytes(std::ptr::null_mut(), 0) };
    }

    #[test]
    fn set_last_error_helper_round_trip() {
        set_last_error("test message".to_string());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        let msg = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap();
        assert_eq!(msg, "test message");
        unsafe { braillify_free_string(err_ptr) };
        clear_last_error();
    }

    #[test]
    fn clear_last_error_resets() {
        set_last_error("x".to_string());
        clear_last_error();
        let err_ptr = braillify_get_last_error();
        assert!(err_ptr.is_null());
    }

    /// `into_cstring_ptr_or_null` happy path: pure ASCII string is converted
    /// into a non-null pointer.
    #[test]
    fn into_cstring_ptr_happy_path() {
        clear_last_error();
        let ptr = into_cstring_ptr_or_null("hello".to_string());
        assert!(!ptr.is_null());
        let s = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap();
        assert_eq!(s, "hello");
        unsafe { braillify_free_string(ptr) };
    }

    /// `into_cstring_ptr_or_null` failure path: a string containing an interior
    /// `\0` byte fails `CString::new` → null pointer + recorded last_error.
    /// This branch is defensive (braille output never contains NUL), but the
    /// helper exists to make it directly testable.
    #[test]
    fn into_cstring_ptr_with_interior_nul_sets_last_error() {
        clear_last_error();
        let with_nul = "abc\u{0}xyz".to_string();
        let ptr = into_cstring_ptr_or_null(with_nul);
        assert!(ptr.is_null());
        let err_ptr = braillify_get_last_error();
        assert!(!err_ptr.is_null());
        let msg = unsafe { CStr::from_ptr(err_ptr) }.to_str().unwrap();
        assert!(msg.contains("CString conversion error"));
        unsafe { braillify_free_string(err_ptr) };
    }

    /// A plugin that writes one full cell per character, or refuses when its
    /// `user_data` is not null.
    unsafe extern "C" fn test_plugin(
        text: *const c_char,
        user_data: *mut c_void,
        output: *mut BraillifyPluginOutput,
    ) -> c_int {
        if !user_data.is_null() {
            unsafe { braillify_plugin_output_fail(output, c"no braille today".as_ptr()) };
            return 1;
        }
        let cells = unsafe { CStr::from_ptr(text) }
            .to_str()
            .unwrap()
            .chars()
            .count();
        let braille = CString::new("⠿".repeat(cells)).unwrap();
        unsafe { braillify_plugin_output_set(output, braille.as_ptr()) }
    }

    fn plugin_error() -> String {
        let error = braillify_get_last_error();
        assert!(!error.is_null());
        let message = unsafe { CStr::from_ptr(error) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { braillify_free_string(error) };
        message
    }

    #[test]
    fn a_registered_plugin_encodes_its_language() {
        let language = CString::new("x-ffi-plugin").unwrap();
        let text = CString::new("ab").unwrap();
        let mut len = 0;
        unsafe {
            assert_eq!(
                braillify_plugin_register(language.as_ptr(), Some(test_plugin), ptr::null_mut()),
                0
            );
            let unicode = braillify_encode_language_to_unicode(language.as_ptr(), text.as_ptr());
            assert_eq!(CStr::from_ptr(unicode).to_str().unwrap(), "⠿⠿");
            braillify_free_string(unicode);

            let cells = braillify_encode_language(language.as_ptr(), text.as_ptr(), &mut len);
            assert_eq!(std::slice::from_raw_parts(cells, len), [63, 63]);
            braillify_free_bytes(cells, len);

            assert_eq!(braillify_plugin_unregister(language.as_ptr()), 1);
            assert_eq!(braillify_plugin_unregister(language.as_ptr()), 0);
            assert!(
                braillify_encode_language(language.as_ptr(), text.as_ptr(), &mut len).is_null()
            );
            assert!(plugin_error().contains("no braille plugin"));
        }
    }

    #[test]
    fn a_plugin_failure_is_the_last_error() {
        let language = CString::new("x-ffi-refuse").unwrap();
        let text = CString::new("ab").unwrap();
        let refuse = ptr::dangling_mut::<c_void>();
        unsafe {
            braillify_plugin_register(language.as_ptr(), Some(test_plugin), refuse);
            assert!(
                braillify_encode_language_to_unicode(language.as_ptr(), text.as_ptr()).is_null()
            );
            assert_eq!(plugin_error(), "no braille today");
            braillify_plugin_unregister(language.as_ptr());
        }
    }

    #[test]
    fn plugin_functions_refuse_bad_arguments() {
        let korean = CString::new("ko").unwrap();
        let language = CString::new("x-ffi-bad").unwrap();
        let text = CString::new("ab").unwrap();
        unsafe {
            assert_eq!(
                braillify_plugin_register(korean.as_ptr(), Some(test_plugin), ptr::null_mut()),
                -1
            );
            assert!(plugin_error().contains("built in"));
            assert_eq!(
                braillify_plugin_register(language.as_ptr(), None, ptr::null_mut()),
                -1
            );
            assert_eq!(
                braillify_plugin_register(ptr::null(), Some(test_plugin), ptr::null_mut()),
                -1
            );
            assert_eq!(braillify_plugin_unregister(ptr::null()), -1);
            assert_eq!(plugin_error(), "Null pointer argument");
            assert!(
                braillify_encode_language(korean.as_ptr(), text.as_ptr(), ptr::null_mut())
                    .is_null()
            );
            assert!(braillify_encode_language_to_unicode(ptr::null(), text.as_ptr()).is_null());
            let mut len = 0;
            let cells = braillify_encode_language(korean.as_ptr(), text.as_ptr(), &mut len);
            assert!(!cells.is_null());
            braillify_free_bytes(cells, len);
        }
    }
}

//! A language plugin behind a C callback, for the bindings that expose a C ABI.
//!
//! The callback gets the text and an [`Output`] to leave its result in, so no
//! allocation crosses the boundary: the host copies what the callback hands to
//! [`output_set`] or [`output_fail`].

use std::ffi::{CStr, CString, c_char, c_int, c_void};

/// Where a callback leaves its result: the braille, or an error.
///
/// Opaque to the other side. It lives only for the duration of one call.
pub struct Output {
    result: Option<Result<String, String>>,
}

/// Writes `text` (NUL-terminated UTF-8) in braille.
///
/// On success it calls [`output_set`] and returns 0. On failure it returns a
/// nonzero value, after an optional [`output_fail`] that says why. `text` and
/// `output` are valid only until it returns.
pub type Encode =
    unsafe extern "C" fn(text: *const c_char, user_data: *mut c_void, output: *mut Output) -> c_int;

/// A registered callback with the pointer it is called with.
struct Callback {
    encode: Encode,
    user_data: *mut c_void,
}

// SAFETY: [`register`] requires the callback and its `user_data` to be usable
// from any thread.
unsafe impl Send for Callback {}
// SAFETY: as above.
unsafe impl Sync for Callback {}

impl Callback {
    fn call(&self, text: &str) -> Result<String, String> {
        let text = CString::new(text)
            .map_err(|_| "text for a plugin must not contain a NUL character".to_owned())?;
        let mut output = Output { result: None };
        // SAFETY: `text` and `output` are valid for the call, and the
        // registrant vouched for the callback and `user_data`.
        let status = unsafe { (self.encode)(text.as_ptr(), self.user_data, &mut output) };
        match (status, output.result) {
            (0, Some(Ok(braille))) => Ok(braille),
            (0, _) => Err("the plugin reported success without writing its output".to_owned()),
            (_, Some(Err(error))) => Err(error),
            (status, _) => Err(format!("the plugin failed with status {status}")),
        }
    }
}

/// [`super::register`] for a C callback. `user_data` is passed back on every call.
///
/// # Safety
///
/// `encode` and `user_data` must stay valid until the language is
/// unregistered, and be usable from any thread that encodes.
pub unsafe fn register(
    language: &str,
    encode: Encode,
    user_data: *mut c_void,
) -> Result<(), String> {
    let callback = Callback { encode, user_data };
    super::register_fn(language, move |text| callback.call(text)).map(|_| ())
}

/// Stores `value` as the result of the callback that owns `output`.
///
/// # Safety
///
/// `output` must be null or the pointer the running callback was given, and
/// `value` null or a readable NUL-terminated byte string.
unsafe fn store(
    output: *mut Output,
    value: *const c_char,
    wrap: fn(String) -> Result<String, String>,
) -> c_int {
    // SAFETY: guaranteed by the caller.
    let Some(output) = (unsafe { output.as_mut() }) else {
        return -1;
    };
    if value.is_null() {
        output.result = Some(Err("a plugin passed a NULL string".to_owned()));
        return -1;
    }
    // SAFETY: `value` is not null, and the caller vouched for the rest.
    match unsafe { CStr::from_ptr(value) }.to_str() {
        Ok(value) => {
            output.result = Some(wrap(value.to_owned()));
            0
        }
        Err(error) => {
            output.result = Some(Err(format!(
                "a plugin's string must be valid UTF-8: {error}"
            )));
            -1
        }
    }
}

/// Called by a callback: its braille, as Unicode braille patterns
/// (U+2800–U+28FF) with `\n` for a line break. The string is copied.
/// Returns 0, or -1 when a pointer is null or the string is not UTF-8.
///
/// # Safety
///
/// `output` must be null or the pointer the running callback was given, and
/// `braille` null or a readable NUL-terminated byte string.
pub unsafe fn output_set(output: *mut Output, braille: *const c_char) -> c_int {
    // SAFETY: both pointers satisfy this function's caller contract.
    unsafe { store(output, braille, Ok) }
}

/// Called by a callback that fails: why. The string is copied.
/// Returns 0, or -1 when a pointer is null or the string is not UTF-8.
///
/// # Safety
///
/// As [`output_set`].
pub unsafe fn output_fail(output: *mut Output, message: *const c_char) -> c_int {
    // SAFETY: both pointers satisfy this function's caller contract.
    unsafe { store(output, message, Err) }
}

#[cfg(test)]
mod tests {
    use std::ptr;

    use super::*;

    /// What the test callback does with its text, chosen through `user_data`.
    enum Behaviour {
        Dots,
        Refuse,
        RefuseSilently,
        Forget,
        NullOutput,
        NullString,
        InvalidUtf8,
    }

    unsafe extern "C" fn callback(
        text: *const c_char,
        user_data: *mut c_void,
        output: *mut Output,
    ) -> c_int {
        // SAFETY: every test passes a pointer to a live `Behaviour`.
        match unsafe { &*user_data.cast::<Behaviour>() } {
            Behaviour::Dots => {
                // SAFETY: `text` is the NUL-terminated string of this call.
                let cells = unsafe { CStr::from_ptr(text) }
                    .to_str()
                    .unwrap()
                    .chars()
                    .count();
                let braille = CString::new("⠿".repeat(cells)).unwrap();
                // SAFETY: `output` is the pointer of this call.
                unsafe { output_set(output, braille.as_ptr()) }
            }
            Behaviour::Refuse => {
                // SAFETY: `output` is the pointer of this call.
                unsafe { output_fail(output, c"no braille today".as_ptr()) };
                7
            }
            Behaviour::RefuseSilently => 7,
            Behaviour::Forget => 0,
            // SAFETY: a null output is the case under test.
            Behaviour::NullOutput => unsafe { output_set(ptr::null_mut(), text) },
            // SAFETY: a null string is the case under test.
            Behaviour::NullString => unsafe { output_set(output, ptr::null()) },
            Behaviour::InvalidUtf8 => {
                let invalid = [0xff_u8, 0];
                // SAFETY: `invalid` is NUL-terminated.
                unsafe { output_set(output, invalid.as_ptr().cast()) }
            }
        }
    }

    fn encode_with(language: &str, behaviour: &Behaviour) -> Result<String, String> {
        let user_data = ptr::from_ref(behaviour).cast_mut().cast::<c_void>();
        // SAFETY: `behaviour` outlives the registration.
        unsafe { register(language, callback, user_data) }.unwrap();
        let result = crate::plugin::encode_to_unicode(language, "ab");
        assert!(crate::plugin::unregister(language).is_some());
        result
    }

    #[test]
    fn a_callback_encodes_its_language() {
        assert_eq!(encode_with("x-ffi-dots", &Behaviour::Dots).unwrap(), "⠿⠿");
    }

    #[rstest::rstest]
    #[case::with_a_message("x-ffi-refuse", Behaviour::Refuse, "no braille today")]
    #[case::without_a_message("x-ffi-silent", Behaviour::RefuseSilently, "status 7")]
    #[case::success_without_output("x-ffi-forget", Behaviour::Forget, "without writing")]
    #[case::null_output("x-ffi-null", Behaviour::NullOutput, "status -1")]
    #[case::null_string("x-ffi-nullstr", Behaviour::NullString, "NULL string")]
    #[case::invalid_utf8("x-ffi-utf8", Behaviour::InvalidUtf8, "valid UTF-8")]
    fn a_failing_callback_is_an_error(
        #[case] language: &str,
        #[case] behaviour: Behaviour,
        #[case] reason: &str,
    ) {
        let error = encode_with(language, &behaviour).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }

    #[test]
    fn a_nul_in_the_text_cannot_reach_a_callback() {
        let callback = Callback {
            encode: callback,
            user_data: ptr::null_mut(),
        };
        assert!(callback.call("a\0b").unwrap_err().contains("NUL"));
    }

    #[test]
    fn registration_checks_the_language() {
        // SAFETY: the callback is never called.
        assert!(unsafe { register("ko", callback, ptr::null_mut()) }.is_err());
    }
}

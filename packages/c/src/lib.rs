use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

const PANIC_ERROR: &str = "internal panic in braillify";

thread_local! {
    static LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn set_last_error(error: impl Into<String>) {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(error.into()));
}

fn clear_last_error() {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = None);
}

unsafe fn input_from_ptr<'a>(value: *const c_char, name: &str) -> Result<&'a str, String> {
    if value.is_null() {
        return Err(format!("{name} must not be NULL"));
    }

    // SAFETY: The exported functions document that every string argument must
    // point to a readable NUL-terminated byte string for the duration of the call.
    let value = unsafe { CStr::from_ptr(value) };
    value
        .to_str()
        .map_err(|error| format!("{name} must be valid UTF-8: {error}"))
}

fn string_into_raw(value: String) -> Result<*mut c_char, String> {
    CString::new(value)
        .map(CString::into_raw)
        .map_err(|_| "encoded output unexpectedly contained a NUL byte".to_owned())
}

unsafe fn encode_string(
    text: *const c_char,
    encode: impl FnOnce(&str) -> Result<String, String>,
) -> *mut c_char {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: The caller of this helper provides the same pointer guarantee
        // as the exported string-encoding functions.
        unsafe { input_from_ptr(text, "text") }
            .and_then(encode)
            .and_then(string_into_raw)
    }));

    match result {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => fail(error),
        Err(_) => fail(PANIC_ERROR),
    }
}

/// Records `error` as the thread's last error and returns the null result.
fn fail<T>(error: impl Into<String>) -> *mut T {
    set_last_error(error);
    ptr::null_mut()
}

/// Hands `bytes` to the caller as a raw allocation and writes its length.
///
/// # Safety
///
/// `out_len` must point to writable memory.
unsafe fn into_raw_bytes(bytes: Vec<u8>, out_len: *mut usize) -> *mut u8 {
    let allocation = bytes.into_boxed_slice();
    // SAFETY: guaranteed by the caller.
    unsafe { *out_len = allocation.len() };
    Box::into_raw(allocation).cast::<u8>()
}

unsafe fn encode_bytes(
    text: *const c_char,
    out_len: *mut usize,
    encode: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> *mut u8 {
    clear_last_error();
    if out_len.is_null() {
        set_last_error("out_len must not be NULL");
        return ptr::null_mut();
    }
    // SAFETY: `out_len` was checked above and is required by this function's
    // contract to point to writable memory.
    unsafe { *out_len = 0 };

    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: The caller of this helper provides the same pointer guarantee
        // as the exported byte-encoding function.
        unsafe { input_from_ptr(text, "text") }.and_then(encode)
    }));
    match result {
        // SAFETY: `out_len` satisfies the documented caller contract.
        Ok(Ok(bytes)) => unsafe { into_raw_bytes(bytes, out_len) },
        Ok(Err(error)) => fail(error),
        Err(_) => fail(PANIC_ERROR),
    }
}

/// Returns a newly allocated copy of the last error for the current thread.
///
/// The caller owns the returned string and must release it with
/// [`braillify_string_free`]. Returns `NULL` when no error has occurred.
#[unsafe(no_mangle)]
pub extern "C" fn braillify_last_error() -> *mut c_char {
    LAST_ERROR.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|error| CString::new(error.as_str()).ok())
            .map_or(ptr::null_mut(), CString::into_raw)
    })
}

/// Encodes UTF-8 text into Braille cell bytes.
///
/// On success, returns an allocation owned by the caller and writes its size
/// to `out_len`. Release it with [`braillify_bytes_free`] using the same size.
/// On failure, returns `NULL`, writes zero to `out_len`, and records an error.
///
/// # Safety
///
/// `text` must point to a readable NUL-terminated byte string for the duration
/// of the call. `out_len` must point to writable memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode(text: *const c_char, out_len: *mut usize) -> *mut u8 {
    // SAFETY: Both pointers satisfy this exported function's caller contract.
    unsafe { encode_bytes(text, out_len, braillify::encode) }
}

/// Encodes UTF-8 text as a newly allocated UTF-8 Unicode Braille string.
///
/// Release the returned string with [`braillify_string_free`].
///
/// # Safety
///
/// `text` must point to a readable NUL-terminated byte string for the duration
/// of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_unicode(text: *const c_char) -> *mut c_char {
    // SAFETY: `text` satisfies this exported function's caller contract.
    unsafe { encode_string(text, braillify::encode_to_unicode) }
}

/// Encodes UTF-8 text as a newly allocated NUL-terminated Braille-font string.
///
/// Release the returned string with [`braillify_string_free`].
///
/// # Safety
///
/// `text` must point to a readable NUL-terminated byte string for the duration
/// of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_braille_font(text: *const c_char) -> *mut c_char {
    // SAFETY: `text` satisfies this exported function's caller contract.
    unsafe { encode_string(text, braillify::encode_to_braille_font) }
}

/// [`braillify_encode`] with the text read in a named context — `science`,
/// `math`, `korean`, … — for input whose print shape alone does not decide the
/// rule. An unknown context is an error.
///
/// # Safety
///
/// `text` and `context` must point to readable NUL-terminated byte strings for
/// the duration of the call. `out_len` must point to writable memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_in_context(
    text: *const c_char,
    context: *const c_char,
    out_len: *mut usize,
) -> *mut u8 {
    // SAFETY: All pointers satisfy this exported function's caller contract.
    unsafe {
        encode_bytes(text, out_len, |text| {
            braillify::encode_in_context(text, input_from_ptr(context, "context")?)
        })
    }
}

/// [`braillify_encode_unicode`] with the text read in a named context.
///
/// # Safety
///
/// `text` and `context` must point to readable NUL-terminated byte strings for
/// the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_unicode_in_context(
    text: *const c_char,
    context: *const c_char,
) -> *mut c_char {
    // SAFETY: Both pointers satisfy this exported function's caller contract.
    unsafe {
        encode_string(text, |text| {
            braillify::encode_to_unicode_in_context(text, input_from_ptr(context, "context")?)
        })
    }
}

/// [`braillify_encode_braille_font`] with the text read in a named context.
///
/// # Safety
///
/// `text` and `context` must point to readable NUL-terminated byte strings for
/// the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_braille_font_in_context(
    text: *const c_char,
    context: *const c_char,
) -> *mut c_char {
    // SAFETY: Both pointers satisfy this exported function's caller contract.
    unsafe {
        encode_string(text, |text| {
            braillify::encode_to_braille_font_in_context(text, input_from_ptr(context, "context")?)
        })
    }
}

/// Where a plugin callback leaves its result: the braille, or an error.
///
/// Opaque to C. It lives only for the duration of one callback call.
pub struct BraillifyPluginOutput {
    result: Option<Result<String, String>>,
}

/// A language plugin: writes `text` (NUL-terminated UTF-8) in braille.
///
/// On success it calls [`braillify_plugin_output_set`] and returns 0. On
/// failure it returns a nonzero value, after an optional
/// [`braillify_plugin_output_fail`] that says why. `text` and `output` are
/// valid only until it returns.
pub type BraillifyPluginEncode = unsafe extern "C" fn(
    text: *const c_char,
    user_data: *mut c_void,
    output: *mut BraillifyPluginOutput,
) -> c_int;

/// The callback of a registered plugin with the pointer it is called with.
struct Callback {
    encode: BraillifyPluginEncode,
    user_data: *mut c_void,
}

// SAFETY: [`braillify_plugin_register`] requires the callback and its
// `user_data` to be usable from any thread.
unsafe impl Send for Callback {}
// SAFETY: as above.
unsafe impl Sync for Callback {}

impl Callback {
    fn call(&self, text: &str) -> Result<String, String> {
        let text = CString::new(text)
            .map_err(|_| "text for a plugin must not contain a NUL character".to_owned())?;
        let mut output = BraillifyPluginOutput { result: None };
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

/// Stores `value` as the result of the callback that owns `output`.
///
/// # Safety
///
/// `output` must be `NULL` or the pointer the running callback was given.
unsafe fn plugin_output(
    output: *mut BraillifyPluginOutput,
    value: *const c_char,
    wrap: fn(String) -> Result<String, String>,
) -> c_int {
    // SAFETY: guaranteed by the caller.
    let Some(output) = (unsafe { output.as_mut() }) else {
        return -1;
    };
    // SAFETY: the exported callers require `value` to be a readable string.
    match unsafe { input_from_ptr(value, "value") } {
        Ok(value) => {
            output.result = Some(wrap(value.to_owned()));
            0
        }
        Err(error) => {
            output.result = Some(Err(error));
            -1
        }
    }
}

/// Called by a plugin callback: its braille, as Unicode braille patterns
/// (U+2800–U+28FF) with `\n` for a line break. The string is copied.
/// Returns 0, or -1 when a pointer is `NULL` or the string is not UTF-8.
///
/// # Safety
///
/// `output` must be the pointer the running callback was given, and `braille`
/// a readable NUL-terminated byte string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_output_set(
    output: *mut BraillifyPluginOutput,
    braille: *const c_char,
) -> c_int {
    // SAFETY: both pointers satisfy this function's caller contract.
    unsafe { plugin_output(output, braille, Ok) }
}

/// Called by a plugin callback that fails: why. The string is copied.
/// Returns 0, or -1 when a pointer is `NULL` or the string is not UTF-8.
///
/// # Safety
///
/// `output` must be the pointer the running callback was given, and `message`
/// a readable NUL-terminated byte string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_output_fail(
    output: *mut BraillifyPluginOutput,
    message: *const c_char,
) -> c_int {
    // SAFETY: both pointers satisfy this function's caller contract.
    unsafe { plugin_output(output, message, Err) }
}

/// Runs `body` at the ABI boundary: 0 or 1 as it says, -1 with the thread's
/// last error set when it fails or panics.
fn status(body: impl FnOnce() -> Result<bool, String>) -> c_int {
    clear_last_error();
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(flag)) => c_int::from(flag),
        Ok(Err(error)) => {
            set_last_error(error);
            -1
        }
        Err(_) => {
            set_last_error(PANIC_ERROR);
            -1
        }
    }
}

/// Registers `encode` as the braille of `language` (a BCP 47 tag such as
/// `"ja"`), replacing a plugin already registered for it. `user_data` is
/// passed back on every call. Returns 0, or -1 with an error recorded — for a
/// tag that is not one, or `"ko"`, which is built in.
///
/// # Safety
///
/// `language` must be a readable NUL-terminated byte string. `encode` and
/// `user_data` must stay valid until the language is unregistered, and be
/// usable from any thread that encodes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_register(
    language: *const c_char,
    encode: Option<BraillifyPluginEncode>,
    user_data: *mut c_void,
) -> c_int {
    status(|| {
        // SAFETY: `language` satisfies this function's caller contract.
        let language = unsafe { input_from_ptr(language, "language") }?;
        let encode = encode.ok_or("encode must not be NULL")?;
        let callback = Callback { encode, user_data };
        braillify::plugin::register_fn(language, move |text| callback.call(text))?;
        Ok(false)
    })
}

/// Removes the plugin of `language`. Returns 1 when there was one, 0 when
/// there was none, and -1 with an error recorded for an unreadable argument.
///
/// # Safety
///
/// `language` must be a readable NUL-terminated byte string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_plugin_unregister(language: *const c_char) -> c_int {
    status(|| {
        // SAFETY: `language` satisfies this function's caller contract.
        let language = unsafe { input_from_ptr(language, "language") }?;
        Ok(braillify::plugin::unregister(language).is_some())
    })
}

/// Whether `language` can be encoded: 1 for `"ko"` and every language with a
/// plugin, 0 otherwise, -1 with an error recorded for an unreadable argument.
///
/// # Safety
///
/// `language` must be a readable NUL-terminated byte string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_language_supported(language: *const c_char) -> c_int {
    status(|| {
        // SAFETY: `language` satisfies this function's caller contract.
        let language = unsafe { input_from_ptr(language, "language") }?;
        Ok(braillify::plugin::supports(language))
    })
}

/// [`braillify_encode`] for the braille of `language`: `"ko"`, or a language
/// with a registered plugin. Fails for a text with an eight-dot cell; read
/// that with [`braillify_encode_language_unicode`].
///
/// # Safety
///
/// `language` and `text` must point to readable NUL-terminated byte strings
/// for the duration of the call. `out_len` must point to writable memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_language(
    language: *const c_char,
    text: *const c_char,
    out_len: *mut usize,
) -> *mut u8 {
    // SAFETY: All pointers satisfy this exported function's caller contract.
    unsafe {
        encode_bytes(text, out_len, |text| {
            braillify::plugin::encode(input_from_ptr(language, "language")?, text)
        })
    }
}

/// [`braillify_encode_unicode`] for the braille of `language`.
///
/// # Safety
///
/// `language` and `text` must point to readable NUL-terminated byte strings
/// for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_encode_language_unicode(
    language: *const c_char,
    text: *const c_char,
) -> *mut c_char {
    // SAFETY: Both pointers satisfy this exported function's caller contract.
    unsafe {
        encode_string(text, |text| {
            braillify::plugin::encode_to_unicode(input_from_ptr(language, "language")?, text)
        })
    }
}

/// Releases a string returned by this library. Passing `NULL` is allowed.
///
/// # Safety
///
/// `value` must be `NULL` or a pointer returned by a string-returning function
/// in this library, and it must not have been released previously.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_string_free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: The caller guarantees ownership of a compatible allocation.
        unsafe { drop(CString::from_raw(value)) };
    }
}

/// Releases bytes returned by [`braillify_encode`]. Passing `NULL` is allowed.
///
/// # Safety
///
/// `bytes` and `len` must be the exact pair returned by [`braillify_encode`],
/// and the allocation must not have been released previously.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn braillify_bytes_free(bytes: *mut u8, len: usize) {
    if !bytes.is_null() {
        let slice = ptr::slice_from_raw_parts_mut(bytes, len);
        // SAFETY: `slice` reconstructs the boxed slice returned by encode.
        unsafe { drop(Box::from_raw(slice)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(value: &str) -> CString {
        CString::new(value).expect("test input must not contain NUL")
    }

    fn take_error() -> Option<String> {
        let error = braillify_last_error();
        if error.is_null() {
            return None;
        }
        // SAFETY: The pointer came from `braillify_last_error` and remains
        // valid until it is released below.
        let message = unsafe { CStr::from_ptr(error) }
            .to_str()
            .expect("errors are valid UTF-8")
            .to_owned();
        // SAFETY: This function owns the returned error allocation.
        unsafe { braillify_string_free(error) };
        Some(message)
    }

    #[test]
    fn encode_returns_owned_bytes() {
        let input = input("안녕");
        let mut len = 0;
        // SAFETY: Both arguments are valid for this call.
        let bytes = unsafe { braillify_encode(input.as_ptr(), &mut len) };
        assert!(!bytes.is_null());
        assert!(len > 0);
        assert!(take_error().is_none());
        // SAFETY: This is the exact pointer/length pair returned above.
        unsafe { braillify_bytes_free(bytes, len) };
    }

    #[test]
    fn unicode_returns_owned_utf8_string() {
        let input = input("안녕");
        // SAFETY: `input` is a valid NUL-terminated string.
        let encoded = unsafe { braillify_encode_unicode(input.as_ptr()) };
        assert!(!encoded.is_null());
        // SAFETY: `encoded` is a valid string until released below.
        let result = unsafe { CStr::from_ptr(encoded) }.to_str().unwrap();
        assert!(!result.is_empty());
        assert!(
            result
                .chars()
                .all(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch))
        );
        // SAFETY: This test owns the allocation.
        unsafe { braillify_string_free(encoded) };
    }

    #[test]
    fn braille_font_returns_owned_string() {
        let input = input("안녕");
        // SAFETY: `input` is a valid NUL-terminated string.
        let encoded = unsafe { braillify_encode_braille_font(input.as_ptr()) };
        assert!(!encoded.is_null());
        // SAFETY: This test owns the allocation.
        unsafe { braillify_string_free(encoded) };
    }

    #[test]
    fn null_text_records_an_error_and_zeroes_length() {
        let mut len = usize::MAX;
        // SAFETY: A null text pointer is an explicitly handled invalid input.
        let bytes = unsafe { braillify_encode(ptr::null(), &mut len) };
        assert!(bytes.is_null());
        assert_eq!(len, 0);
        assert_eq!(take_error().as_deref(), Some("text must not be NULL"));
    }

    #[test]
    fn null_length_records_an_error() {
        let input = input("안녕");
        // SAFETY: A null output pointer is an explicitly handled invalid input.
        let bytes = unsafe { braillify_encode(input.as_ptr(), ptr::null_mut()) };
        assert!(bytes.is_null());
        assert_eq!(take_error().as_deref(), Some("out_len must not be NULL"));
    }

    #[test]
    fn invalid_utf8_records_an_error() {
        let input = [0xff_u8, 0];
        // SAFETY: The buffer is readable and NUL-terminated; invalid UTF-8 is
        // handled by the binding.
        let encoded = unsafe { braillify_encode_unicode(input.as_ptr().cast()) };
        assert!(encoded.is_null());
        assert!(
            take_error()
                .unwrap()
                .starts_with("text must be valid UTF-8")
        );
    }

    #[test]
    fn engine_error_is_exposed_and_success_clears_it() {
        let unsupported = input("😀");
        // SAFETY: `unsupported` is a valid NUL-terminated string.
        let encoded = unsafe { braillify_encode_unicode(unsupported.as_ptr()) };
        assert!(encoded.is_null());
        assert!(take_error().is_some());

        let supported = input("안녕");
        // SAFETY: `supported` is a valid NUL-terminated string.
        let encoded = unsafe { braillify_encode_unicode(supported.as_ptr()) };
        assert!(!encoded.is_null());
        assert!(take_error().is_none());
        // SAFETY: This test owns the allocation.
        unsafe { braillify_string_free(encoded) };
    }

    #[test]
    fn context_functions_read_the_named_context() {
        let text = input("pOH");
        let context = input("science");
        // SAFETY: Both inputs are valid NUL-terminated strings.
        let unicode =
            unsafe { braillify_encode_unicode_in_context(text.as_ptr(), context.as_ptr()) };
        // SAFETY: Both inputs are valid NUL-terminated strings.
        let font =
            unsafe { braillify_encode_braille_font_in_context(text.as_ptr(), context.as_ptr()) };
        let mut len = 0;
        // SAFETY: All three arguments are valid for this call.
        let bytes =
            unsafe { braillify_encode_in_context(text.as_ptr(), context.as_ptr(), &mut len) };
        assert!(!unicode.is_null() && !font.is_null() && !bytes.is_null());
        // SAFETY: Both strings are valid until released below.
        let (unicode_text, font_text) = unsafe {
            (
                CStr::from_ptr(unicode).to_str().unwrap().to_owned(),
                CStr::from_ptr(font).to_str().unwrap().to_owned(),
            )
        };
        assert_eq!(unicode_text, "⠴⠏⠠⠕⠠⠓");
        assert_eq!(font_text, unicode_text);
        assert_eq!(len, 6);
        // SAFETY: This test owns the three allocations.
        unsafe {
            braillify_string_free(unicode);
            braillify_string_free(font);
            braillify_bytes_free(bytes, len);
        }
    }

    #[test]
    fn an_unknown_or_null_context_records_an_error() {
        let text = input("pOH");
        let unknown = input("chemistry");
        // SAFETY: Both inputs are valid NUL-terminated strings.
        let encoded =
            unsafe { braillify_encode_unicode_in_context(text.as_ptr(), unknown.as_ptr()) };
        assert!(encoded.is_null());
        assert_eq!(take_error().as_deref(), Some("unknown context: chemistry"));

        // SAFETY: A null context is an explicitly handled invalid input.
        let encoded = unsafe { braillify_encode_unicode_in_context(text.as_ptr(), ptr::null()) };
        assert!(encoded.is_null());
        assert_eq!(take_error().as_deref(), Some("context must not be NULL"));
    }

    /// What a test plugin does with its text, chosen through `user_data`.
    #[repr(C)]
    enum Behaviour {
        Dots,
        Refuse,
        RefuseSilently,
        Forget,
        NullOutput,
        InvalidUtf8,
    }

    unsafe extern "C" fn test_plugin(
        text: *const c_char,
        user_data: *mut c_void,
        output: *mut BraillifyPluginOutput,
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
                let braille = input(&"⠿".repeat(cells));
                // SAFETY: `output` is the pointer of this call.
                unsafe { braillify_plugin_output_set(output, braille.as_ptr()) }
            }
            Behaviour::Refuse => {
                let message = input("no braille today");
                // SAFETY: `output` is the pointer of this call.
                unsafe { braillify_plugin_output_fail(output, message.as_ptr()) };
                7
            }
            Behaviour::RefuseSilently => 7,
            Behaviour::Forget => 0,
            // SAFETY: a NULL output is the case under test.
            Behaviour::NullOutput => unsafe { braillify_plugin_output_set(ptr::null_mut(), text) },
            Behaviour::InvalidUtf8 => {
                let invalid = [0xff_u8, 0];
                // SAFETY: `invalid` is NUL-terminated.
                unsafe { braillify_plugin_output_set(output, invalid.as_ptr().cast()) }
            }
        }
    }

    /// Registers `test_plugin` under `language`, encodes "ab" and unregisters.
    fn encode_with(language: &str, behaviour: &Behaviour) -> Result<String, String> {
        let language = input(language);
        let text = input("ab");
        let user_data = ptr::from_ref(behaviour).cast_mut().cast::<c_void>();
        // SAFETY: all pointers are valid, and `behaviour` outlives the plugin.
        unsafe {
            assert_eq!(
                braillify_plugin_register(language.as_ptr(), Some(test_plugin), user_data),
                0
            );
            assert_eq!(braillify_language_supported(language.as_ptr()), 1);
            let encoded = braillify_encode_language_unicode(language.as_ptr(), text.as_ptr());
            let result = if encoded.is_null() {
                Err(take_error().expect("a failure records an error"))
            } else {
                let braille = CStr::from_ptr(encoded).to_str().unwrap().to_owned();
                braillify_string_free(encoded);
                Ok(braille)
            };
            assert_eq!(braillify_plugin_unregister(language.as_ptr()), 1);
            assert_eq!(braillify_plugin_unregister(language.as_ptr()), 0);
            assert_eq!(braillify_language_supported(language.as_ptr()), 0);
            result
        }
    }

    #[test]
    fn a_registered_callback_encodes_its_language() {
        assert_eq!(encode_with("x-c-dots", &Behaviour::Dots).unwrap(), "⠿⠿");
    }

    #[rstest::rstest]
    #[case::with_a_message("x-c-refuse", Behaviour::Refuse, "no braille today")]
    #[case::without_a_message("x-c-silent", Behaviour::RefuseSilently, "status 7")]
    #[case::success_without_output("x-c-forget", Behaviour::Forget, "without writing")]
    #[case::null_output("x-c-null", Behaviour::NullOutput, "status -1")]
    #[case::invalid_utf8("x-c-utf8", Behaviour::InvalidUtf8, "valid UTF-8")]
    fn a_failing_callback_is_an_error(
        #[case] language: &str,
        #[case] behaviour: Behaviour,
        #[case] reason: &str,
    ) {
        let error = encode_with(language, &behaviour).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }

    #[test]
    fn language_cells_come_from_the_plugin_or_the_core() {
        let language = input("x-c-cells");
        let korean = input("ko");
        let text = input("ab");
        let behaviour = Behaviour::Dots;
        let user_data = ptr::from_ref(&behaviour).cast_mut().cast::<c_void>();
        let mut len = 0;
        // SAFETY: all pointers are valid for these calls.
        unsafe {
            braillify_plugin_register(language.as_ptr(), Some(test_plugin), user_data);
            let cells = braillify_encode_language(language.as_ptr(), text.as_ptr(), &mut len);
            assert_eq!(std::slice::from_raw_parts(cells, len), [63, 63]);
            braillify_bytes_free(cells, len);
            braillify_plugin_unregister(language.as_ptr());

            let cells = braillify_encode_language(korean.as_ptr(), text.as_ptr(), &mut len);
            assert!(!cells.is_null());
            braillify_bytes_free(cells, len);
            assert_eq!(braillify_language_supported(korean.as_ptr()), 1);
        }
    }

    #[test]
    fn registration_refuses_what_it_cannot_take() {
        let korean = input("ko");
        let language = input("x-c-none");
        let behaviour = Behaviour::Dots;
        let user_data = ptr::from_ref(&behaviour).cast_mut().cast::<c_void>();
        // SAFETY: every pointer is valid or the NULL under test.
        unsafe {
            assert_eq!(
                braillify_plugin_register(korean.as_ptr(), Some(test_plugin), user_data),
                -1
            );
            assert!(take_error().unwrap().contains("built in"));
            assert_eq!(
                braillify_plugin_register(language.as_ptr(), None, user_data),
                -1
            );
            assert!(take_error().unwrap().contains("encode must not be NULL"));
            assert_eq!(
                braillify_plugin_register(ptr::null(), Some(test_plugin), user_data),
                -1
            );
            assert_eq!(braillify_plugin_unregister(ptr::null()), -1);
            assert_eq!(braillify_language_supported(ptr::null()), -1);
            assert!(take_error().unwrap().contains("language must not be NULL"));
            assert!(
                braillify_encode_language_unicode(language.as_ptr(), language.as_ptr()).is_null()
            );
            assert!(take_error().unwrap().contains("no braille plugin"));
        }
    }

    #[test]
    fn a_panic_at_the_boundary_is_an_error() {
        assert_eq!(status(|| panic!("test panic")), -1);
        assert_eq!(take_error().as_deref(), Some(PANIC_ERROR));
    }

    #[test]
    fn a_nul_in_the_text_cannot_reach_a_callback() {
        let callback = Callback {
            encode: test_plugin,
            user_data: ptr::null_mut(),
        };
        assert!(callback.call("a\0b").unwrap_err().contains("NUL"));
    }

    #[test]
    fn free_functions_accept_null() {
        // SAFETY: Both free functions explicitly accept NULL.
        unsafe {
            braillify_string_free(ptr::null_mut());
            braillify_bytes_free(ptr::null_mut(), 0);
        }
    }

    #[test]
    fn byte_encoder_catches_panics_and_zeroes_length() {
        let input = input("안녕");
        let mut len = usize::MAX;
        // SAFETY: Both arguments are valid for this call. The injected encoder
        // deliberately panics to exercise the ABI boundary.
        let encoded = unsafe { encode_bytes(input.as_ptr(), &mut len, |_| panic!("test panic")) };
        assert!(encoded.is_null());
        assert_eq!(len, 0);
        assert_eq!(take_error().as_deref(), Some(PANIC_ERROR));
    }

    #[test]
    fn string_encoder_catches_panics() {
        let input = input("안녕");
        // SAFETY: `input` is valid. The injected encoder deliberately panics to
        // exercise the ABI boundary.
        let encoded = unsafe { encode_string(input.as_ptr(), |_| panic!("test panic")) };
        assert!(encoded.is_null());
        assert_eq!(take_error().as_deref(), Some(PANIC_ERROR));
    }
}

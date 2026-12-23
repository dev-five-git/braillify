use braillify as braillify_core;
use braillify::cli::run_cli;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Options from the binding's optional arguments: `context` names how to read
/// the text (see `braillify::encode_in_context`), and `english_contractions=False`
/// writes English in uncontracted (grade 1) braille (UEB §2.5.1), and
/// `korean_contractions=False` writes Korean without 약자·약어, a transcription
/// option outside the Korean braille regulation (see
/// `braillify::EncodeOptions::korean_contractions`).
fn options(
    context: Option<&str>,
    english_contractions: bool,
    korean_contractions: bool,
) -> Result<braillify_core::EncodeOptions, String> {
    let options = braillify_core::EncodeOptions {
        english_contractions,
        korean_contractions,
        ..Default::default()
    };
    match context {
        Some(context) => options.in_context(context),
        None => Ok(options),
    }
}

#[pyfunction]
#[pyo3(signature = (text, context=None, english_contractions=true, korean_contractions=true))]
fn encode(
    text: &str,
    context: Option<&str>,
    english_contractions: bool,
    korean_contractions: bool,
) -> PyResult<Vec<u8>> {
    options(context, english_contractions, korean_contractions)
        .and_then(|options| braillify_core::encode_with_options(text, &options))
        .map_err(PyErr::new::<PyValueError, _>)
}

#[pyfunction]
#[pyo3(signature = (text, context=None, english_contractions=true, korean_contractions=true))]
fn translate_to_unicode(
    text: &str,
    context: Option<&str>,
    english_contractions: bool,
    korean_contractions: bool,
) -> PyResult<String> {
    options(context, english_contractions, korean_contractions)
        .and_then(|options| braillify_core::encode_to_unicode_with_options(text, &options))
        .map_err(PyErr::new::<PyValueError, _>)
}

#[pyfunction]
#[pyo3(signature = (text, context=None, english_contractions=true, korean_contractions=true))]
fn translate_to_braille_font(
    text: &str,
    context: Option<&str>,
    english_contractions: bool,
    korean_contractions: bool,
) -> PyResult<String> {
    options(context, english_contractions, korean_contractions)
        .and_then(|options| braillify_core::encode_to_braille_font_with_options(text, &options))
        .map_err(PyErr::new::<PyValueError, _>)
}

/// Registers `encode`, a callable from text to Unicode braille, as the
/// braille of `language` (a BCP 47 tag such as `"ja"`). It replaces a plugin
/// already registered for that language; `"ko"` is built in and is refused.
#[pyfunction]
fn register_plugin(py: Python<'_>, language: &str, encode: Py<PyAny>) -> PyResult<()> {
    if !encode.bind(py).is_callable() {
        return Err(PyValueError::new_err("encode must be callable"));
    }
    braillify_core::plugin::register_fn(language, move |text| {
        Python::attach(|py| {
            encode
                .call1(py, (text,))
                .and_then(|braille| braille.extract::<String>(py))
                .map_err(|error| error.to_string())
        })
    })
    .map(|_| ())
    .map_err(PyErr::new::<PyValueError, _>)
}

/// Removes the plugin of `language`; whether there was one.
#[pyfunction]
fn unregister_plugin(language: &str) -> bool {
    braillify_core::plugin::unregister(language).is_some()
}

/// The languages `encode_language` accepts: `"ko"` and every plugin's.
#[pyfunction]
fn languages() -> Vec<String> {
    braillify_core::plugin::languages()
}

/// `encode` for the braille of `language`. Fails for a text with an
/// eight-dot cell; read that with `encode_language_to_unicode`.
#[pyfunction]
fn encode_language(language: &str, text: &str) -> PyResult<Vec<u8>> {
    braillify_core::plugin::encode(language, text).map_err(PyErr::new::<PyValueError, _>)
}

/// `encode_to_unicode` for the braille of `language`.
#[pyfunction]
fn encode_language_to_unicode(language: &str, text: &str) -> PyResult<String> {
    braillify_core::plugin::encode_to_unicode(language, text).map_err(PyErr::new::<PyValueError, _>)
}

#[pyfunction]
fn cli(py: Python) -> PyResult<()> {
    run_cli(
        py.import("sys")?
            .getattr("argv")?
            .extract::<Vec<String>>()?,
    )
    .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// A Python module implemented in Rust.
#[pymodule(name = "braillify")]
fn lib_braillify(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(encode, m)?)?;
    m.add_function(wrap_pyfunction!(translate_to_unicode, m)?)?;
    m.add_function(wrap_pyfunction!(translate_to_braille_font, m)?)?;
    // 이름을 다른 바인딩과 같은 `encode_to_…` 로 맞춘다. `translate_to_…` 는 예전
    // 이름으로 남겨 둔다.
    m.add("encode_to_unicode", m.getattr("translate_to_unicode")?)?;
    m.add(
        "encode_to_braille_font",
        m.getattr("translate_to_braille_font")?,
    )?;
    m.add_function(wrap_pyfunction!(register_plugin, m)?)?;
    m.add_function(wrap_pyfunction!(unregister_plugin, m)?)?;
    m.add_function(wrap_pyfunction!(languages, m)?)?;
    m.add_function(wrap_pyfunction!(encode_language, m)?)?;
    m.add_function(wrap_pyfunction!(encode_language_to_unicode, m)?)?;
    m.add_function(wrap_pyfunction!(cli, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! PyO3 binding tests.
    //!
    //! `auto-initialize` (enabled as a dev-dep feature) starts the embedded
    //! Python interpreter before each test, so `Python::with_gil` is usable
    //! without an external Python process.
    use super::*;

    #[test]
    fn a_python_callable_is_a_language_plugin() {
        Python::attach(|py| {
            let upper = py
                .eval(c"lambda text: '⠿' * len(text)", None, None)
                .unwrap();
            register_plugin(py, "x-py", upper.unbind()).unwrap();
            assert!(languages().contains(&"x-py".to_owned()));
            assert_eq!(encode_language_to_unicode("x-py", "ab").unwrap(), "⠿⠿");
            assert_eq!(encode_language("x-py", "ab").unwrap(), vec![63, 63]);
            assert!(unregister_plugin("x-py"));
            assert!(!unregister_plugin("x-py"));
            assert!(encode_language("x-py", "ab").is_err());
            assert!(encode_language_to_unicode("x-py", "ab").is_err());
        });
    }

    #[test]
    fn a_plugin_that_raises_or_returns_no_string_is_an_error() {
        Python::attach(|py| {
            let raises = py.eval(c"lambda text: 1 / 0", None, None).unwrap();
            register_plugin(py, "x-py-raise", raises.unbind()).unwrap();
            let error = encode_language_to_unicode("x-py-raise", "a").unwrap_err();
            assert!(error.to_string().contains("ZeroDivisionError"));
            unregister_plugin("x-py-raise");

            let number = py.eval(c"lambda text: 1", None, None).unwrap();
            register_plugin(py, "x-py-int", number.unbind()).unwrap();
            assert!(encode_language_to_unicode("x-py-int", "a").is_err());
            unregister_plugin("x-py-int");
        });
    }

    #[test]
    fn registration_refuses_what_is_not_a_plugin() {
        Python::attach(|py| {
            let callable = py.eval(c"str", None, None).unwrap();
            let number = py.eval(c"1", None, None).unwrap();
            assert!(register_plugin(py, "x-py-no", number.unbind()).is_err());
            assert!(register_plugin(py, "ko", callable.clone().unbind()).is_err());
            assert!(register_plugin(py, "", callable.unbind()).is_err());
        });
    }

    #[test]
    fn encode_happy_path_returns_bytes() {
        Python::attach(|_py| {
            let result = encode("안녕", None, true, true).expect("encode must succeed");
            assert!(!result.is_empty());
        });
    }

    #[test]
    fn encode_engine_failure_maps_to_pyerr() {
        Python::attach(|_py| {
            // 😀 is not a supported CharType → core encode returns Err →
            // mapped to PyValueError via map_err.
            let result = encode("😀", None, true, true);
            assert!(result.is_err());
        });
    }

    #[test]
    fn translate_to_unicode_happy_path() {
        Python::attach(|_py| {
            let result = translate_to_unicode("hi", None, true, true).expect("must succeed");
            assert!(!result.is_empty());
            // Output must be Braille Unicode (U+2800..=U+28FF).
            for ch in result.chars() {
                let cp = ch as u32;
                assert!((0x2800..=0x28FF).contains(&cp), "non-braille char {ch:?}");
            }
        });
    }

    #[test]
    fn translate_to_unicode_failure_maps_to_pyerr() {
        Python::attach(|_py| {
            assert!(translate_to_unicode("😀", None, true, true).is_err());
        });
    }

    #[test]
    fn translate_to_braille_font_happy_path() {
        Python::attach(|_py| {
            let result = translate_to_braille_font("hi", None, true, true).expect("must succeed");
            assert!(!result.is_empty());
        });
    }

    #[test]
    fn translate_to_braille_font_failure_maps_to_pyerr() {
        Python::attach(|_py| {
            assert!(translate_to_braille_font("😀", None, true, true).is_err());
        });
    }

    #[test]
    fn every_function_reads_the_named_context() {
        Python::attach(|_py| {
            let science = Some("science");
            assert_eq!(
                translate_to_unicode("pOH", science, true, true).unwrap(),
                "⠴⠏⠠⠕⠠⠓"
            );
            assert_eq!(
                translate_to_braille_font("pOH", science, true, true).unwrap(),
                "⠴⠏⠠⠕⠠⠓"
            );
            assert_eq!(encode("pOH", science, true, true).unwrap().len(), 6);
        });
    }

    // UEB 2024 §2.5.1: uncontracted braille is an option the caller selects.
    #[test]
    fn every_function_reads_the_english_contractions_option() {
        Python::attach(|_py| {
            assert_eq!(
                translate_to_unicode("the chat", None, true, true).unwrap(),
                "⠮⠀⠡⠁⠞"
            );
            assert_eq!(
                translate_to_unicode("the chat", None, false, true).unwrap(),
                "⠞⠓⠑⠀⠉⠓⠁⠞"
            );
            assert_eq!(
                translate_to_braille_font("the chat", None, false, true).unwrap(),
                "⠞⠓⠑⠀⠉⠓⠁⠞"
            );
            assert_eq!(encode("the chat", None, false, true).unwrap().len(), 8);
            assert_eq!(
                translate_to_unicode("the chat", Some("english"), false, true).unwrap(),
                "⠞⠓⠑⠀⠉⠓⠁⠞"
            );
        });
    }

    // 약자·약어 없는 한글 점자는 규정 밖의, 호출하는 쪽이 고르는 표기다.
    #[test]
    fn every_function_reads_the_korean_contractions_option() {
        Python::attach(|_py| {
            assert_eq!(
                translate_to_unicode("그래서 사람", None, true, true).unwrap(),
                "⠁⠎⠀⠇⠐⠣⠢"
            );
            assert_eq!(
                translate_to_unicode("그래서 사람", None, true, false).unwrap(),
                "⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢"
            );
            assert_eq!(
                translate_to_braille_font("그래서 사람", None, true, false).unwrap(),
                "⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢"
            );
            assert_eq!(encode("그래서 사람", None, true, false).unwrap().len(), 12);
            assert_eq!(
                translate_to_unicode("사람", Some("korean"), true, false).unwrap(),
                "⠠⠣⠐⠣⠢"
            );
        });
    }

    #[test]
    fn an_unknown_context_maps_to_pyerr() {
        Python::attach(|_py| {
            assert!(translate_to_unicode("pOH", Some("chemistry"), true, true).is_err());
        });
    }

    #[test]
    fn cli_dispatches_with_argv() {
        Python::attach(|py| {
            // Set sys.argv before invoking the CLI shim.
            let sys = py.import("sys").expect("import sys");
            sys.setattr("argv", vec!["braillify".to_string(), "안녕".to_string()])
                .expect("setattr argv");
            let _ = cli(py); // run_one_shot writes to stdout; we just want apply coverage
        });
    }

    #[test]
    fn cli_invalid_input_returns_pyerr() {
        Python::attach(|py| {
            let sys = py.import("sys").expect("import sys");
            sys.setattr("argv", vec!["braillify".to_string(), "😀".to_string()])
                .expect("setattr argv");
            let result = cli(py);
            assert!(result.is_err());
        });
    }

    /// Exercises the `#[pymodule]` registration body — adds every wrapped
    /// pyfunction to a fresh `PyModule` instance. Covers lines 33-38.
    #[test]
    fn pymodule_registers_all_functions() {
        Python::attach(|py| {
            let m = PyModule::new(py, "braillify").expect("module");
            lib_braillify(&m).expect("module init");
            // All four functions must be attached.
            for name in [
                "encode",
                "translate_to_unicode",
                "translate_to_braille_font",
                "encode_to_unicode",
                "encode_to_braille_font",
                "cli",
            ] {
                assert!(m.getattr(name).is_ok(), "missing function {name}");
            }
        });
    }
}

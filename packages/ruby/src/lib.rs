use magnus::prelude::*;
use magnus::value::Opaque;
use magnus::{Error, RString, Ruby, Value, function};

/// 텍스트를 점자 바이트(ASCII-8BIT String)로 인코딩합니다.
fn encode(ruby: &Ruby, text: String) -> Result<RString, Error> {
    braillify::encode(&text)
        .map(|bytes| ruby.str_from_slice(&bytes))
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// 텍스트를 점자 유니코드 문자열로 인코딩합니다.
fn translate_to_unicode(ruby: &Ruby, text: String) -> Result<String, Error> {
    braillify::encode_to_unicode(&text).map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// 텍스트를 점자 폰트 문자열로 인코딩합니다.
fn translate_to_braille_font(ruby: &Ruby, text: String) -> Result<String, Error> {
    braillify::encode_to_braille_font(&text).map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// `context`("science", "math" 등)로 읽은 텍스트를 점자 바이트로 인코딩합니다.
fn encode_in_context(ruby: &Ruby, text: String, context: String) -> Result<RString, Error> {
    braillify::encode_in_context(&text, &context)
        .map(|bytes| ruby.str_from_slice(&bytes))
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

fn translate_to_unicode_in_context(
    ruby: &Ruby,
    text: String,
    context: String,
) -> Result<String, Error> {
    braillify::encode_to_unicode_in_context(&text, &context)
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

fn translate_to_braille_font_in_context(
    ruby: &Ruby,
    text: String,
    context: String,
) -> Result<String, Error> {
    braillify::encode_to_braille_font_in_context(&text, &context)
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// 플러그인(`call` 에 응답하는 객체)을 불러 글을 유니코드 점자로 받는다.
/// Ruby 객체는 Ruby 스레드에서만 부를 수 있다.
fn call_plugin(callable: Opaque<Value>, text: &str) -> Result<String, String> {
    ruby_on_this_thread()?
        .get_inner(callable)
        .funcall("call", (text,))
        .map_err(|error: Error| format!("the plugin raised {error}"))
}

fn ruby_on_this_thread() -> Result<Ruby, String> {
    Ruby::get().map_err(|_| "the plugin can only run on a Ruby thread".to_owned())
}

/// 한국어("ko")가 아닌 언어의 점역기를 등록한다. `callable` 은 글을 받아 유니코드
/// 점자(U+2800–U+28FF, 줄바꿈은 "\n")를 돌려주는 Proc·람다 등이다.
fn register_plugin(ruby: &Ruby, language: String, callable: Value) -> Result<(), Error> {
    if !callable.respond_to("call", false)? {
        return Err(Error::new(
            ruby.exception_type_error(),
            "the plugin must respond to call",
        ));
    }
    // 등록이 바뀌어도 진행 중인 호출이 있을 수 있으므로 객체는 계속 살려 둔다.
    ruby.gc_register_mark_object(callable);
    let callable = Opaque::from(callable);
    braillify::plugin::register_fn(&language, move |text: &str| call_plugin(callable, text))
        .map(|_| ())
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// 등록된 플러그인을 지운다. 등록되어 있었는지를 돌려준다.
fn unregister_plugin(language: String) -> bool {
    braillify::plugin::unregister(&language).is_some()
}

/// 변환할 수 있는 언어 태그들. 내장 "ko" 와 등록된 플러그인의 언어.
fn languages() -> Vec<String> {
    braillify::plugin::languages()
}

/// `language` 의 글을 6점 점자 바이트로 인코딩한다. 줄바꿈은 255.
fn encode_language(ruby: &Ruby, language: String, text: String) -> Result<RString, Error> {
    braillify::plugin::encode(&language, &text)
        .map(|bytes| ruby.str_from_slice(&bytes))
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

/// `language` 의 글을 점자 유니코드 문자열로 인코딩한다. 8점 점자도 그대로 둔다.
fn encode_language_to_unicode(
    ruby: &Ruby,
    language: String,
    text: String,
) -> Result<String, Error> {
    braillify::plugin::encode_to_unicode(&language, &text)
        .map_err(|e| Error::new(ruby.exception_arg_error(), e))
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("Braillify")?;
    module.define_module_function("encode", function!(encode, 1))?;
    module.define_module_function("translate_to_unicode", function!(translate_to_unicode, 1))?;
    module.define_module_function(
        "translate_to_braille_font",
        function!(translate_to_braille_font, 1),
    )?;
    // 이름을 다른 바인딩과 같은 `encode_to_…` 로 맞춘다. `translate_to_…` 는 예전
    // 이름으로 남겨 둔다.
    module.define_module_function("encode_to_unicode", function!(translate_to_unicode, 1))?;
    module.define_module_function(
        "encode_to_braille_font",
        function!(translate_to_braille_font, 1),
    )?;
    module.define_module_function(
        "encode_to_unicode_in_context",
        function!(translate_to_unicode_in_context, 2),
    )?;
    module.define_module_function(
        "encode_to_braille_font_in_context",
        function!(translate_to_braille_font_in_context, 2),
    )?;
    module.define_module_function("encode_in_context", function!(encode_in_context, 2))?;
    module.define_module_function("register_plugin", function!(register_plugin, 2))?;
    module.define_module_function("unregister_plugin", function!(unregister_plugin, 1))?;
    module.define_module_function("languages", function!(languages, 0))?;
    module.define_module_function("encode_language", function!(encode_language, 2))?;
    module.define_module_function(
        "encode_language_to_unicode",
        function!(encode_language_to_unicode, 2),
    )?;
    module.define_module_function(
        "translate_to_unicode_in_context",
        function!(translate_to_unicode_in_context, 2),
    )?;
    module.define_module_function(
        "translate_to_braille_font_in_context",
        function!(translate_to_braille_font_in_context, 2),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    //! magnus 바인딩 테스트.
    //!
    //! `#[ruby_test]`(rb-sys-test-helpers)가 각 테스트 전에 임베디드 Ruby VM을
    //! 부트하므로 외부 Ruby 프로세스 없이 `Ruby::get()`이 사용 가능하다.
    //! python 바인딩(packages/python/src/lib.rs)의 테스트 구성을 미러링한다.
    use super::*;
    use rb_sys_test_helpers::ruby_test;

    #[ruby_test]
    fn encode_happy_path_returns_bytes() {
        let ruby = Ruby::get().unwrap();
        let result = encode(&ruby, "안녕".to_string()).expect("encode must succeed");
        assert!(!result.is_empty());
    }

    #[ruby_test]
    fn encode_engine_failure_maps_to_arg_error() {
        let ruby = Ruby::get().unwrap();
        // 😀는 지원하지 않는 CharType → core encode가 Err 반환 → ArgumentError 매핑.
        assert!(encode(&ruby, "😀".to_string()).is_err());
    }

    #[ruby_test]
    fn translate_to_unicode_happy_path() {
        let ruby = Ruby::get().unwrap();
        let result = translate_to_unicode(&ruby, "hi".to_string()).expect("must succeed");
        assert!(!result.is_empty());
        // 출력은 점자 유니코드(U+2800..=U+28FF) 범위여야 한다.
        for ch in result.chars() {
            let cp = ch as u32;
            assert!((0x2800..=0x28FF).contains(&cp), "non-braille char {ch:?}");
        }
    }

    #[ruby_test]
    fn translate_to_unicode_failure_maps_to_arg_error() {
        let ruby = Ruby::get().unwrap();
        assert!(translate_to_unicode(&ruby, "😀".to_string()).is_err());
    }

    #[ruby_test]
    fn translate_to_braille_font_happy_path() {
        let ruby = Ruby::get().unwrap();
        let result = translate_to_braille_font(&ruby, "hi".to_string()).expect("must succeed");
        assert!(!result.is_empty());
    }

    #[ruby_test]
    fn translate_to_braille_font_failure_maps_to_arg_error() {
        let ruby = Ruby::get().unwrap();
        assert!(translate_to_braille_font(&ruby, "😀".to_string()).is_err());
    }

    #[ruby_test]
    fn every_function_reads_the_named_context() {
        let ruby = Ruby::get().unwrap();
        let unicode =
            translate_to_unicode_in_context(&ruby, "pOH".to_string(), "science".to_string())
                .expect("must succeed");
        assert_eq!(unicode, "⠴⠏⠠⠕⠠⠓");
        let font =
            translate_to_braille_font_in_context(&ruby, "pOH".to_string(), "science".to_string())
                .expect("must succeed");
        assert_eq!(font, unicode);
        let bytes = encode_in_context(&ruby, "pOH".to_string(), "science".to_string())
            .expect("must succeed");
        assert!(!bytes.is_empty());
    }

    #[ruby_test]
    fn an_unknown_context_maps_to_arg_error() {
        let ruby = Ruby::get().unwrap();
        assert!(
            translate_to_unicode_in_context(&ruby, "pOH".to_string(), "chemistry".to_string())
                .is_err()
        );
    }

    /// `#[magnus::init]` 등록 본문을 실행하고, 등록된 모듈 함수가 Ruby에서
    /// 실제로 호출 가능한지 funcall로 검증한다.
    #[ruby_test]
    fn init_registers_all_module_functions() {
        let ruby = Ruby::get().unwrap();
        init(&ruby).expect("module init");
        let module = ruby.define_module("Braillify").unwrap();
        let unicode: String = module.funcall("translate_to_unicode", ("안녕",)).unwrap();
        assert!(!unicode.is_empty());
        let font: String = module
            .funcall("translate_to_braille_font", ("안녕",))
            .unwrap();
        assert!(!font.is_empty());
        let bytes: RString = module.funcall("encode", ("안녕",)).unwrap();
        assert!(!bytes.is_empty());
        // `encode_to_…` 이름도 같은 함수를 가리킨다.
        let renamed: String = module.funcall("encode_to_unicode", ("안녕",)).unwrap();
        assert_eq!(renamed, unicode);
        let renamed_font: String = module.funcall("encode_to_braille_font", ("안녕",)).unwrap();
        assert_eq!(renamed_font, font);
        let renamed_science: String = module
            .funcall("encode_to_unicode_in_context", ("pOH", "science"))
            .unwrap();
        assert_eq!(renamed_science, "⠴⠏⠠⠕⠠⠓");
        let renamed_science_font: String = module
            .funcall("encode_to_braille_font_in_context", ("pOH", "science"))
            .unwrap();
        assert_eq!(renamed_science_font, renamed_science);
        let science: String = module
            .funcall("translate_to_unicode_in_context", ("pOH", "science"))
            .unwrap();
        assert_eq!(science, "⠴⠏⠠⠕⠠⠓");
        let science_font: String = module
            .funcall("translate_to_braille_font_in_context", ("pOH", "science"))
            .unwrap();
        assert_eq!(science_font, science);
        let science_bytes: RString = module
            .funcall("encode_in_context", ("pOH", "science"))
            .unwrap();
        assert!(!science_bytes.is_empty());
    }

    /// 플러그인 소스의 점자는 `\u` 로 적는다. 그래야 문자열이 UTF-8 로 만들어진다.
    fn plugin(ruby: &Ruby, body: &str) -> Value {
        ruby.eval(body).expect("the plugin source must evaluate")
    }

    #[ruby_test]
    fn a_registered_plugin_encodes_its_language() {
        let ruby = Ruby::get().unwrap();
        let echo = plugin(
            &ruby,
            r#"->(text) { text.empty? ? "" : "\u2801\u2803\n\u28FF" }"#,
        );
        register_plugin(&ruby, "x-rb-plain".to_string(), echo).expect("must register");
        assert!(languages().contains(&"x-rb-plain".to_string()));
        let unicode =
            encode_language_to_unicode(&ruby, "X-RB-Plain".to_string(), "abc".to_string())
                .expect("must encode");
        assert_eq!(unicode, "⠁⠃\n⣿");
        // 8점 칸은 6점 바이트로 적을 수 없다.
        assert!(encode_language(&ruby, "x-rb-plain".to_string(), "abc".to_string()).is_err());
        assert!(unregister_plugin("x-rb-plain".to_string()));
        assert!(!unregister_plugin("x-rb-plain".to_string()));
        assert!(
            encode_language_to_unicode(&ruby, "x-rb-plain".to_string(), "abc".to_string()).is_err()
        );
    }

    #[ruby_test]
    fn six_dot_cells_come_back_as_bytes() {
        let ruby = Ruby::get().unwrap();
        let cells = plugin(&ruby, r#"->(_text) { "\u2801\n\u2809" }"#);
        register_plugin(&ruby, "x-rb-cells".to_string(), cells).expect("must register");
        let bytes =
            encode_language(&ruby, "x-rb-cells".to_string(), "a".to_string()).expect("must encode");
        // SAFETY: the string is not touched by Ruby while the slice is read.
        assert_eq!(unsafe { bytes.as_slice() }, [1, 255, 9]);
        unregister_plugin("x-rb-cells".to_string());
    }

    #[ruby_test]
    fn a_plugin_that_raises_fails_the_conversion() {
        let ruby = Ruby::get().unwrap();
        let raising = plugin(&ruby, r#"->(_text) { raise "no kanji reading" }"#);
        register_plugin(&ruby, "x-rb-raise".to_string(), raising).expect("must register");
        let error = encode_language_to_unicode(&ruby, "x-rb-raise".to_string(), "a".to_string())
            .expect_err("must fail");
        assert!(error.to_string().contains("no kanji reading"), "{error}");
        unregister_plugin("x-rb-raise".to_string());
    }

    #[ruby_test]
    fn the_built_in_language_and_non_callables_are_refused() {
        let ruby = Ruby::get().unwrap();
        let echo = plugin(&ruby, r#"->(_text) { "\u2801" }"#);
        assert!(register_plugin(&ruby, "ko".to_string(), echo).is_err());
        let number = plugin(&ruby, "42");
        assert!(register_plugin(&ruby, "x-rb-number".to_string(), number).is_err());
    }

    #[test]
    fn a_plugin_cannot_run_off_a_ruby_thread() {
        // 이 스레드에는 Ruby VM 이 없다. 호출하지 못한 것이 오류로 돌아와야 한다.
        let refused = std::thread::spawn(|| ruby_on_this_thread().is_err());
        assert!(refused.join().unwrap());
    }

    #[ruby_test]
    fn init_registers_the_plugin_functions() {
        let ruby = Ruby::get().unwrap();
        init(&ruby).expect("module init");
        let module = ruby.define_module("Braillify").unwrap();
        let echo = plugin(&ruby, r#"->(_text) { "\u2801" }"#);
        let _: Value = module
            .funcall("register_plugin", ("x-rb-init", echo))
            .unwrap();
        let listed: Vec<String> = module.funcall("languages", ()).unwrap();
        assert!(listed.contains(&"x-rb-init".to_string()));
        let unicode: String = module
            .funcall("encode_language_to_unicode", ("x-rb-init", "a"))
            .unwrap();
        assert_eq!(unicode, "⠁");
        let bytes: RString = module
            .funcall("encode_language", ("x-rb-init", "a"))
            .unwrap();
        assert_eq!(bytes.len(), 1);
        let removed: bool = module.funcall("unregister_plugin", ("x-rb-init",)).unwrap();
        assert!(removed);
    }
}

"""Smoke tests for the braillify Python binding.

The braillify wheel exposes, each with an optional `context` such as "science",
`english_contractions` (False for uncontracted English, UEB §2.5.1) and
`korean_contractions` (False for Korean without 약자·약어, an option outside the
Korean braille regulation):
  - encode(text, context=None, english_contractions=True, korean_contractions=True) -> bytes
  - encode_to_unicode(text, context=None, english_contractions=True, korean_contractions=True) -> str
  - encode_to_braille_font(text, context=None, english_contractions=True, korean_contractions=True) -> str

`translate_to_unicode` and `translate_to_braille_font` are the former names of
the last two and stay available.

Tests live in `test_*.py` (pytest default discovery pattern) so that pytest 9+
collects them; an `__init__.py` here would mark this directory as a Python
package and skip ordinary test discovery.
"""

import pytest
import braillify


@pytest.mark.parametrize(
    "input, expected",
    [
        # Korean (한글 음절)
        ("안녕하세요", "⠣⠒⠉⠻⠚⠠⠝⠬"),
        # English (lowercase — no grade indicator)
        ("hello", "⠓⠑⠇⠇⠕"),
        # English (single capital → ⠠ prefix)
        ("Hello", "⠠⠓⠑⠇⠇⠕"),
        # English (full uppercase → ⠠⠠ double cap)
        ("BMI", "⠠⠠⠃⠍⠊"),
        # Number (⠼ digit indicator)
        ("1234", "⠼⠁⠃⠉⠙"),
    ],
)
def test_translate_to_unicode(input: str, expected: str) -> None:
    assert braillify.translate_to_unicode(input) == expected


def test_encode_returns_bytes() -> None:
    out = braillify.encode("안녕")
    assert isinstance(out, (bytes, bytearray))
    assert len(out) > 0


def test_translate_to_braille_font_returns_str() -> None:
    out = braillify.translate_to_braille_font("안녕")
    assert isinstance(out, str)
    assert len(out) > 0


@pytest.mark.parametrize(
    "context, expected",
    [
        ("science", "⠴⠏⠠⠕⠠⠓"),
        ("korean", "⠴⠏⠠⠠⠕⠓⠲"),
    ],
)
def test_context_decides_how_text_is_read(context: str, expected: str) -> None:
    assert braillify.translate_to_unicode("pOH", context=context) == expected
    assert braillify.translate_to_braille_font("pOH", context) == expected
    assert len(braillify.encode("pOH", context)) == len(expected)


def test_unknown_context_raises_value_error() -> None:
    with pytest.raises(ValueError):
        braillify.translate_to_unicode("pOH", context="chemistry")


# UEB 2024 §2.5.1: uncontracted (grade 1) braille is a transcription option.
# Korean braille has no uncontracted form, so Hangul is unaffected.
@pytest.mark.parametrize(
    "text, context, expected",
    [
        ("the chat", None, "⠞⠓⠑⠀⠉⠓⠁⠞"),
        ("the chat", "english", "⠞⠓⠑⠀⠉⠓⠁⠞"),
        ("안녕하세요", None, "⠣⠒⠉⠻⠚⠠⠝⠬"),
    ],
)
def test_english_contractions_can_be_turned_off(
    text: str, context: "str | None", expected: str
) -> None:
    assert (
        braillify.translate_to_unicode(text, context, english_contractions=False)
        == expected
    )
    assert (
        braillify.translate_to_braille_font(text, context, english_contractions=False)
        == expected
    )
    assert len(braillify.encode(text, context, english_contractions=False)) == len(
        expected
    )


def test_english_is_contracted_by_default() -> None:
    assert braillify.translate_to_unicode("the chat") == "⠮⠀⠡⠁⠞"


# 약자·약어 없는 한글 점자는 한국 점자 규정(제13–18항) 밖의 점역 선택이다.
@pytest.mark.parametrize(
    "text, context, expected",
    [
        ("그래서 사람", None, "⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢"),
        ("사람", "korean", "⠠⠣⠐⠣⠢"),
        ("the chat", None, "⠮⠀⠡⠁⠞"),
    ],
)
def test_korean_contractions_can_be_turned_off(
    text: str, context: "str | None", expected: str
) -> None:
    assert (
        braillify.translate_to_unicode(text, context, korean_contractions=False)
        == expected
    )
    assert (
        braillify.translate_to_braille_font(text, context, korean_contractions=False)
        == expected
    )
    assert len(braillify.encode(text, context, korean_contractions=False)) == len(
        expected
    )


def test_korean_is_contracted_by_default() -> None:
    assert braillify.translate_to_unicode("그래서 사람") == "⠁⠎⠀⠇⠐⠣⠢"


def test_encode_to_names_are_the_former_translate_functions():
    assert braillify.encode_to_unicode is braillify.translate_to_unicode
    assert braillify.encode_to_braille_font is braillify.translate_to_braille_font
    assert braillify.encode_to_unicode("안녕하세요") == "⠣⠒⠉⠻⠚⠠⠝⠬"
    assert braillify.encode_to_unicode("pOH", context="science") == "⠴⠏⠠⠕⠠⠓"
    assert braillify.encode_to_braille_font("hello") == braillify.translate_to_braille_font("hello")


def test_a_callable_is_a_language_plugin():
    braillify.register_plugin("x-test", lambda text: "⠿" * len(text))
    assert "x-test" in braillify.languages()
    assert braillify.encode_language_to_unicode("x-test", "ab") == "⠿⠿"
    assert list(braillify.encode_language("X-Test", "ab")) == [63, 63]
    assert braillify.unregister_plugin("x-test") is True
    assert braillify.unregister_plugin("x-test") is False
    with pytest.raises(ValueError):
        braillify.encode_language_to_unicode("x-test", "ab")


def test_a_plugin_error_reaches_the_caller():
    def refuse(text):
        raise RuntimeError("no braille today")

    braillify.register_plugin("x-refuse", refuse)
    with pytest.raises(ValueError, match="no braille today"):
        braillify.encode_language_to_unicode("x-refuse", "a")
    braillify.unregister_plugin("x-refuse")


def test_korean_is_built_in():
    assert braillify.encode_language_to_unicode("ko", "안녕하세요") == "⠣⠒⠉⠻⠚⠠⠝⠬"
    with pytest.raises(ValueError):
        braillify.register_plugin("ko", lambda text: text)

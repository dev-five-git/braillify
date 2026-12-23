# frozen_string_literal: true

require "minitest/autorun"
require "braillify"

class BraillifyTest < Minitest::Test
  def test_translate_to_unicode_returns_braille_unicode
    out = Braillify.translate_to_unicode("안녕하세요")
    refute_empty out
    out.each_char do |c|
      assert_includes 0x2800..0x28FF, c.ord, "non-braille char: #{c.inspect}"
    end
  end

  def test_encode_returns_binary_string
    out = Braillify.encode("안녕")
    assert_equal Encoding::ASCII_8BIT, out.encoding
    refute_empty out
  end

  def test_encode_bytes_match_unicode_codepoints
    text = "안녕하세요"
    unicode = Braillify.translate_to_unicode(text)
    bytes = Braillify.encode(text)
    assert_equal unicode.chars.map { |c| c.ord - 0x2800 }, bytes.bytes
  end

  def test_encode_to_names_match_the_former_names
    assert_equal Braillify.translate_to_unicode("안녕하세요"), Braillify.encode_to_unicode("안녕하세요")
    assert_equal Braillify.translate_to_braille_font("hi"), Braillify.encode_to_braille_font("hi")
    assert_equal "⠴⠏⠠⠕⠠⠓", Braillify.encode_to_unicode_in_context("pOH", "science")
    assert_equal "⠴⠏⠠⠕⠠⠓", Braillify.encode_to_braille_font_in_context("pOH", "science")
  end

  def test_translate_to_braille_font
    refute_empty Braillify.translate_to_braille_font("hi")
  end

  def test_unsupported_input_raises_argument_error
    assert_raises(ArgumentError) { Braillify.translate_to_unicode("😀") }
    assert_raises(ArgumentError) { Braillify.encode("😀") }
    assert_raises(ArgumentError) { Braillify.translate_to_braille_font("😀") }
  end

  def test_context_decides_how_text_is_read
    assert_equal "⠴⠏⠠⠕⠠⠓", Braillify.translate_to_unicode_in_context("pOH", "science")
    assert_equal "⠴⠏⠠⠠⠕⠓⠲", Braillify.translate_to_unicode_in_context("pOH", "korean")
    assert_equal "⠴⠏⠠⠕⠠⠓", Braillify.translate_to_braille_font_in_context("pOH", "science")
    assert_equal 6, Braillify.encode_in_context("pOH", "science").bytesize
  end

  def test_unknown_context_raises_argument_error
    assert_raises(ArgumentError) { Braillify.translate_to_unicode_in_context("pOH", "chemistry") }
  end

  def test_a_registered_plugin_encodes_its_language
    Braillify.register_plugin("x-rb-test", ->(text) { text.empty? ? "" : "⠁⠃\n⠉" })
    assert_includes Braillify.languages, "x-rb-test"
    assert_equal "⠁⠃\n⠉", Braillify.encode_language_to_unicode("X-RB-Test", "abc")
    assert_equal [1, 3, 255, 9], Braillify.encode_language("x-rb-test", "abc").bytes
    assert Braillify.unregister_plugin("x-rb-test")
    refute Braillify.unregister_plugin("x-rb-test")
    assert_raises(ArgumentError) { Braillify.encode_language_to_unicode("x-rb-test", "abc") }
  end

  def test_a_plugin_failure_raises_argument_error
    Braillify.register_plugin("x-rb-fail", ->(_text) { raise "no kanji reading" })
    error = assert_raises(ArgumentError) { Braillify.encode_language_to_unicode("x-rb-fail", "a") }
    assert_includes error.message, "no kanji reading"
    Braillify.register_plugin("x-rb-fail", ->(_text) { "abc" })
    assert_raises(ArgumentError) { Braillify.encode_language_to_unicode("x-rb-fail", "a") }
  ensure
    Braillify.unregister_plugin("x-rb-fail")
  end

  def test_the_built_in_language_and_non_callables_are_refused
    assert_raises(ArgumentError) { Braillify.register_plugin("ko", ->(_text) { "⠁" }) }
    assert_raises(TypeError) { Braillify.register_plugin("x-rb-number", 42) }
    assert_equal Braillify.encode_to_unicode("점자"), Braillify.encode_language_to_unicode("ko", "점자")
  end

  def test_version_matches_cargo_toml
    assert_match(/\A\d+\.\d+\.\d+\z/, Braillify::VERSION)
  end
end

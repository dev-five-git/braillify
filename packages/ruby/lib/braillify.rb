# frozen_string_literal: true

require_relative "braillify/version"

# 프리컴파일 gem은 Ruby 마이너 버전별 디렉토리(lib/braillify/3.4/...)에,
# 소스 빌드는 lib/braillify/ 바로 아래에 확장이 놓인다.
begin
  ruby_minor = RUBY_VERSION[/\d+\.\d+/]
  require_relative "braillify/#{ruby_minor}/braillify_rb"
rescue LoadError
  require_relative "braillify/braillify_rb"
end

# 한국어 텍스트를 한국 점자로 변환하는 모듈 (2024 개정 한국 점자 규정 기반).
# 메서드는 네이티브 확장(Rust)에서 정의된다:
#
#   Braillify.encode(text)                    # => ASCII-8BIT String (점자 셀 바이트)
#   Braillify.translate_to_unicode(text)      # => 점자 유니코드 String
#   Braillify.translate_to_braille_font(text) # => 점자 폰트 String
#
# 묵자 모양만으로 규정을 정할 수 없는 글은 문맥("science", "math" 등)을 밝혀 쓴다:
#
#   Braillify.encode_in_context(text, context)
#   Braillify.translate_to_unicode_in_context(text, context)
#   Braillify.translate_to_braille_font_in_context(text, context)
#
# 한국어("ko")가 아닌 언어는 글을 받아 유니코드 점자(UTF-8)를 돌려주는 객체를 등록해 붙인다:
#
#   Braillify.register_plugin("ja", ->(text) { japanese_braille(text) })
#   Braillify.encode_language_to_unicode("ja", text) # => 점자 유니코드 String (8점 포함)
#   Braillify.encode_language("ja", text)            # => 6점 셀 바이트, 줄바꿈은 255
#   Braillify.languages                              # => ["ja", "ko"]
#   Braillify.unregister_plugin("ja")                # => true
#
# 변환할 수 없는 입력이나 알 수 없는 문맥은 ArgumentError를 발생시킨다.
module Braillify
end

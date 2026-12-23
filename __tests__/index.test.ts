import {
  encodeLanguage,
  encodeLanguageToUnicode,
  encodeToBrailleFont,
  encodeToUnicode,
  encodeToUnicodeWithTrace,
  encodeToUnicodeWithWordSpans,
  languages,
  registerPlugin,
  translateToBrailleFont,
  translateToUnicode,
  translateToUnicodeWithTrace,
  translateToUnicodeWithWordSpans,
  unregisterPlugin,
} from 'braillify'

describe('index', () => {
  it('should translate to unicode', () => {
    const result = translateToUnicode('안녕하세요.')
    expect(result).toBe('⠣⠒⠉⠻⠚⠠⠝⠬⠲')
  })

  // UEB 2024 §2.5.1: uncontracted (grade 1) braille is a transcription option.
  it('should write English uncontracted when contractions are off', () => {
    expect(translateToUnicode('the chat')).toBe('⠮⠀⠡⠁⠞')
    expect(translateToUnicode('the chat', undefined, false)).toBe('⠞⠓⠑⠀⠉⠓⠁⠞')
    expect(translateToUnicode('the chat', 'english', false)).toBe('⠞⠓⠑⠀⠉⠓⠁⠞')
    expect(translateToUnicode('안녕하세요.', undefined, false)).toBe(
      '⠣⠒⠉⠻⠚⠠⠝⠬⠲',
    )
  })

  // 약자·약어 없는 한글 점자: 한국 점자 규정(제13–18항) 밖의 점역 선택.
  it('should write Korean without abbreviations when contractions are off', () => {
    expect(translateToUnicode('그래서 사람')).toBe('⠁⠎⠀⠇⠐⠣⠢')
    expect(translateToUnicode('그래서 사람', undefined, undefined, false)).toBe(
      '⠈⠪⠐⠗⠠⠎⠀⠠⠣⠐⠣⠢',
    )
    expect(translateToUnicode('사람', 'korean', true, false)).toBe('⠠⠣⠐⠣⠢')
    expect(translateToUnicode('the chat', undefined, undefined, false)).toBe(
      '⠮⠀⠡⠁⠞',
    )
  })
  it('exposes encodeTo… names that match the former translateTo… names', () => {
    expect(encodeToUnicode('안녕하세요.')).toBe(
      translateToUnicode('안녕하세요.'),
    )
    expect(encodeToUnicode('pOH', 'science')).toBe('⠴⠏⠠⠕⠠⠓')
    expect(encodeToBrailleFont('안녕')).toBe(translateToBrailleFont('안녕'))
    expect(encodeToUnicodeWithTrace('안녕')).toBe(
      translateToUnicodeWithTrace('안녕'),
    )
    expect(encodeToUnicodeWithWordSpans('안녕 하세요').braille).toBe(
      translateToUnicodeWithWordSpans('안녕 하세요').braille,
    )
  })

  // A language the package does not implement is written by a registered plugin.
  it('should encode a language through a registered plugin', () => {
    registerPlugin('x-test', (text: string) => '⠿'.repeat(text.length))
    expect(languages()).toContain('x-test')
    expect(encodeLanguageToUnicode('x-test', 'ab')).toBe('⠿⠿')
    expect([...encodeLanguage('X-Test', 'ab')]).toEqual([63, 63])
    expect(unregisterPlugin('x-test')).toBe(true)
    expect(unregisterPlugin('x-test')).toBe(false)
    expect(() => encodeLanguageToUnicode('x-test', 'ab')).toThrow()
  })

  it('should report a plugin that throws or returns no string', () => {
    registerPlugin('x-throw', () => {
      throw new Error('no braille today')
    })
    expect(() => encodeLanguageToUnicode('x-throw', 'a')).toThrow(
      'no braille today',
    )
    unregisterPlugin('x-throw')

    registerPlugin('x-number', () => 1 as unknown as string)
    expect(() => encodeLanguageToUnicode('x-number', 'a')).toThrow(
      'must return a string',
    )
    unregisterPlugin('x-number')
  })

  it('should keep Korean built in', () => {
    expect(encodeLanguageToUnicode('ko', '안녕하세요.')).toBe(
      encodeToUnicode('안녕하세요.'),
    )
    expect(() => registerPlugin('ko', (text: string) => text)).toThrow()
  })
})

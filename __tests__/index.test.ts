import { translateToUnicode } from 'braillify'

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
})

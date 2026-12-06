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
})

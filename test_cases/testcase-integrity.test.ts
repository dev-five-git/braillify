import { describe, expect, test } from 'bun:test'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

import { translateToUnicode } from '../packages/node/pkg/index.js'

/**
 * Braille internal notation → expected (index string) & unicode conversion.
 *
 * This mirrors the logic in braillove-case-collector/converter.py.
 * Each character in the `internal` field maps to a braille cell index (0–63).
 * `expected` is the concatenation of those indices as strings.
 * `unicode` is the concatenation of the corresponding braille Unicode characters.
 */

const PATTERN =
  ' a1b\'k2l@cif/msp"e3h9o6r^djg>ntq,*5<-u8v.%[$+x!&;:4\\0z7(_?w]#y)='
const BRAILLE =
  '⠀⠁⠂⠃⠄⠅⠆⠇⠈⠉⠊⠋⠌⠍⠎⠏⠐⠑⠒⠓⠔⠕⠖⠗⠘⠙⠚⠛⠜⠝⠞⠟⠠⠡⠢⠣⠤⠥⠦⠧⠨⠩⠪⠫⠬⠭⠮⠯⠰⠱⠲⠳⠴⠵⠶⠷⠸⠹⠺⠻⠼⠽⠾⠿'

const SPECIAL: Record<string, number> = {
  '{': 42,
  '}': 59,
  '~': 24,
  '`': 0,
  '|': 51,
}

function convert(internal: string): { expected: string; unicode: string } {
  let expected = ''
  let unicode = ''
  for (const ch of internal) {
    // 여러 줄로 적는 점자(과학 제31항 등)는 줄바꿈을 그대로 둔다.
    if (ch === '\n') {
      expected += '\n'
      unicode += '\n'
      continue
    }
    let idx: number
    if (ch in SPECIAL) {
      idx = SPECIAL[ch]
    } else {
      // Uppercase letters map to same braille cell as lowercase
      const lookupCh = ch >= 'A' && ch <= 'Z' ? ch.toLowerCase() : ch
      idx = PATTERN.indexOf(lookupCh)
      if (idx === -1) {
        throw new Error(
          `Character '${ch}' (U+${ch.charCodeAt(0).toString(16).padStart(4, '0')}) not found in pattern`,
        )
      }
    }
    expected += idx.toString()
    unicode += BRAILLE[idx]
  }
  return { expected, unicode }
}

interface TestEntry {
  input: string
  note?: string
  context?: string
  limitation?: string
  internal?: string
  expected?: string
  unicode?: string
  alternatives?: TestAlternative[]
  world?: string
  jeomsarang?: string
}

interface TestAlternative {
  internal: string
  expected: string
  unicode: string
}

function alternativeTriples(entry: TestEntry) {
  if (entry.alternatives) return entry.alternatives
  if (!entry.internal || !entry.expected || !entry.unicode) return []
  return [
    {
      internal: entry.internal,
      expected: entry.expected,
      unicode: entry.unicode,
    },
  ]
}

function loadTestCases(dir: string): { file: string; entries: TestEntry[] }[] {
  const dirPath = join(import.meta.dir, dir)
  const files = readdirSync(dirPath)
    .filter((f) => f.endsWith('.json'))
    .sort()
  return files.map((file) => {
    const content = readFileSync(join(dirPath, file), 'utf-8')
    return { file, entries: JSON.parse(content) as TestEntry[] }
  })
}

describe('multi-line braille integrity', () => {
  test('a line break passes through to expected and unicode', () => {
    expect(convert('#a\n#b')).toEqual({
      expected: '601\n603',
      unicode: '⠼⠁\n⠼⠃',
    })
  })
})

describe('alternative answer integrity', () => {
  test('alternatives objects are validated together', () => {
    const entry: TestEntry = {
      input: 'Berea',
      alternatives: [
        { internal: ',2rea', expected: '32623171', unicode: '⠠⠆⠗⠑⠁' },
        { internal: ',b]ea', expected: '32359171', unicode: '⠠⠃⠻⠑⠁' },
      ],
    }

    for (const { internal, expected, unicode } of alternativeTriples(entry)) {
      const converted = convert(internal)
      expect(converted.expected).toBe(expected)
      expect(converted.unicode).toBe(unicode)
    }
  })
})

function runIntegrityTests(dir: string, label: string) {
  const testFiles = loadTestCases(dir)

  describe(`${label} test case integrity`, () => {
    for (const { file, entries } of testFiles) {
      describe(file, () => {
        for (let i = 0; i < entries.length; i++) {
          const entry = entries[i]
          const inputPreview =
            entry.input.length > 30
              ? `${entry.input.slice(0, 30)}…`
              : entry.input

          test(`[${i}] "${inputPreview}" has non-empty internal`, () => {
            for (const { internal } of alternativeTriples(entry)) {
              expect(internal).not.toBe('')
            }
          })

          if (!entry.internal && !entry.alternatives) continue

          test(`[${i}] "${inputPreview}" has non-empty expected`, () => {
            for (const { expected } of alternativeTriples(entry)) {
              expect(expected).not.toBe('')
            }
          })

          test(`[${i}] "${inputPreview}" has non-empty unicode`, () => {
            for (const { unicode } of alternativeTriples(entry)) {
              expect(unicode).not.toBe('')
            }
          })

          test(`[${i}] "${inputPreview}" expected matches internal`, () => {
            for (const { internal, expected } of alternativeTriples(entry)) {
              expect(convert(internal).expected).toBe(expected)
            }
          })

          test(`[${i}] "${inputPreview}" unicode matches internal`, () => {
            for (const { internal, unicode } of alternativeTriples(entry)) {
              expect(convert(internal).unicode).toBe(unicode)
            }
          })
        }
      })
    }
  })
}

function runConversionTests(dir: string, label: string) {
  const testFiles = loadTestCases(dir)

  describe(`${label} input → unicode conversion`, () => {
    for (const { file, entries } of testFiles) {
      describe(file, () => {
        for (let i = 0; i < entries.length; i++) {
          const entry = entries[i]

          // A `limitation` entry is known not to convert and is guarded by
          // `test_by_testcase`, as is the ad hoc `strip_prefix:` context, which
          // is a harness instruction rather than a reading.
          const alternatives = alternativeTriples(entry)
          if (!entry.input || alternatives.length === 0) continue
          if (entry.note === 'LaTeX' || entry.limitation) continue
          if (entry.context?.startsWith('strip_prefix:')) continue

          const inputPreview =
            entry.input.length > 30
              ? `${entry.input.slice(0, 30)}…`
              : entry.input

          test(`[${i}] "${inputPreview}" → unicode`, () => {
            const result = translateToUnicode(entry.input, entry.context)
            expect(alternatives.map(({ unicode }) => unicode)).toContain(result)
          })
        }
      })
    }
  })
}

/**
 * One test checks a whole corpus shard (about 58 MB of JSON). That takes
 * 0.4 s on Linux runners but 2-5 s on macOS ones, so bun's 5 s default
 * timed out there.
 */
const SHARD_TIMEOUT_MS = 60_000

function runShardedIntegrityTests(dir: string, label: string) {
  const testFiles = loadTestCases(dir)

  describe(`${label} sharded test case integrity`, () => {
    for (const { file, entries } of testFiles) {
      test(`${file} has valid standard entries`, () => {
        expect(entries.length).toBeGreaterThan(0)
        for (let i = 0; i < entries.length; i++) {
          const entry = entries[i]
          const alternatives = alternativeTriples(entry)
          expect(alternatives.length).toBeGreaterThan(0)
          for (const { internal, expected, unicode } of alternatives) {
            expect(internal).not.toBe('')
            expect(expected).not.toBe('')
            expect(unicode).not.toBe('')
            const converted = convert(internal)
            expect(converted.expected).toBe(expected)
            expect(converted.unicode).toBe(unicode)
          }
        }
      }, SHARD_TIMEOUT_MS)
    }
  })
}

/**
 * Every fixture carries both competitor results, so the landing comparison
 * covers all of them. The values are never checked against `unicode` here
 * (AGENTS.md); only that `scripts/fetch-world.ts` and
 * `scripts/fetch-jeomsarang-lib.ts` were run for the entry. An empty string is
 * allowed: it records a translator that returned nothing or crashed.
 */
function runCompetitorCoverageTests(dir: string, label: string) {
  const testFiles = loadTestCases(dir)

  describe(`${label} competitor results`, () => {
    for (const { file, entries } of testFiles) {
      test(`${file} has world and jeomsarang on every entry`, () => {
        const missing = entries.flatMap((entry, i) =>
          (['world', 'jeomsarang'] as const)
            .filter((field) => typeof entry[field] !== 'string')
            .map((field) => `[${i}] ${field}`),
        )
        expect(missing).toEqual([])
      })
    }
  })
}

runIntegrityTests('korean', 'Korean')
runIntegrityTests('math', 'Math')
runIntegrityTests('science', 'Science')
runIntegrityTests('english', 'English')
runShardedIntegrityTests('2024_corpus', 'NIKL 2024 corpus')
runShardedIntegrityTests('2025_corpus', 'NIKL 2025 corpus')
runConversionTests('korean', 'Korean')
runConversionTests('math', 'Math')
runConversionTests('science', 'Science')
for (const dir of [
  'korean',
  'math',
  'science',
  'english',
  '2021_corpus',
  '2022_corpus',
  '2023_corpus',
  '2024_corpus',
  '2025_corpus',
]) {
  runCompetitorCoverageTests(dir, dir)
}

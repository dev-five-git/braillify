/**
 * Benchmark: 점사랑 (BrailleTransLibrary) 정답률 측정.
 *
 * test_cases 의 규정 fixture entry 를 순회하며, `jeomsarang` 필드 (점사랑
 * 점역 라이브러리 결과) 가 PDF 정답 (`unicode` 필드) 과 얼마나 일치하는지
 * 통계를 낸다. 말뭉치(`*_corpus`)는 jeomsarang-corpus-bench.ts 가 담당한다.
 *
 * 비교 방식은 world-bench.ts · three_way_bench.rs 와 같다.
 *
 * Skip 정책:
 *  - note === "LaTeX" : 동일 input 의 LaTeX 변형 → 의미적 중복, 제외
 *  - input 이 비어있음 : 제외
 *  - jeomsarang 키가 없음 : 제외 (빈 결과는 불일치)
 *  - unicode 가 비어있음 : (대문자 수학 변수 등 base64 패턴 외) → 제외
 *
 * Usage:
 *   bun run scripts/jeomsarang-bench.ts
 *
 * Output:
 *   - bench/JEOMSARANG_BENCH.md (사람용 보고서)
 *   - bench/JEOMSARANG_MISMATCHES.md (파일별 처음 50건 미스매치 상세)
 *   - 표준 출력 요약
 */

import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'

interface TestCaseEntry {
  input: string
  internal?: string
  expected?: string
  unicode?: string
  alternatives?: TestAlternative[]
  world?: string
  jeomsarang?: string
  note?: string
  context?: string
}

interface TestAlternative {
  internal: string
  expected: string
  unicode: string
}

interface CategoryStats {
  total: number
  measured: number
  skipped_latex: number
  skipped_empty_input: number
  skipped_no_jeomsarang: number
  skipped_no_unicode: number
  match: number
  mismatch: number
  mismatches: Array<{
    file: string
    line: number
    input: string
    pdf: string
    jeomsarang: string
  }>
}

const SCRIPT_DIR = import.meta.dirname
const TEST_CASES_DIR = join(SCRIPT_DIR, '..', 'test_cases')
const REPORT_PATH = join(SCRIPT_DIR, '..', 'bench', 'JEOMSARANG_BENCH.md')
const MISMATCH_PATH = join(SCRIPT_DIR, '..', 'bench', 'JEOMSARANG_MISMATCHES.md')

function newStats(): CategoryStats {
  return {
    total: 0,
    measured: 0,
    skipped_latex: 0,
    skipped_empty_input: 0,
    skipped_no_jeomsarang: 0,
    skipped_no_unicode: 0,
    match: 0,
    mismatch: 0,
    mismatches: [],
  }
}

function add(into: CategoryStats, from: CategoryStats): void {
  into.total += from.total
  into.measured += from.measured
  into.skipped_latex += from.skipped_latex
  into.skipped_empty_input += from.skipped_empty_input
  into.skipped_no_jeomsarang += from.skipped_no_jeomsarang
  into.skipped_no_unicode += from.skipped_no_unicode
  into.match += from.match
  into.mismatch += from.mismatch
}

function pct(num: number, denom: number): string {
  if (denom === 0) return '0.0%'
  return `${((num / denom) * 100).toFixed(2)}%`
}

function unicodeForms(entry: TestCaseEntry): string[] {
  if (entry.alternatives) return entry.alternatives.map(({ unicode }) => unicode)
  return entry.unicode ? [entry.unicode] : []
}

/**
 * 경쟁 점역기는 한글 모드만 제공한다. 영문자로 시작/끝나는 입력의 외곽 로마자표(⠴)/
 * 종료표(⠲)는 점역 결과와 정답 양쪽에서 똑같이 떼고, ASCII 공백은 점자 빈칸(⠀)으로
 * 맞춘다 (three_way_bench.rs 와 같은 기준). 원본 필드는 절대 변경하지 않는다.
 */
function normalizeForComparison(braille: string, input: string): string {
  let normalized = braille.replaceAll(' ', '⠀')
  if (/^[A-Za-z]/.test(input)) normalized = normalized.replace(/^⠴/, '')
  if (/[A-Za-z]$/.test(input)) normalized = normalized.replace(/⠲$/, '')
  return normalized
}

async function processFile(
  filePath: string,
  relPath: string,
): Promise<CategoryStats> {
  const raw = await readFile(filePath, 'utf-8')
  const entries: TestCaseEntry[] = JSON.parse(raw)
  const s = newStats()
  s.total = entries.length

  entries.forEach((entry, idx) => {
    const lineNumber = idx + 1
    if (entry.note === 'LaTeX') {
      s.skipped_latex++
      return
    }
    if (!entry.input || entry.input.trim() === '') {
      s.skipped_empty_input++
      return
    }
    // 빈 결과는 점역기가 아무것도 내지 못한 것이므로 불일치로 센다.
    if (typeof entry.jeomsarang !== 'string') {
      s.skipped_no_jeomsarang++
      return
    }
    const pdfForms = unicodeForms(entry)
    if (pdfForms.length === 0 || pdfForms.every((unicode) => unicode === '')) {
      s.skipped_no_unicode++
      return
    }

    s.measured++
    const normalized = normalizeForComparison(entry.jeomsarang, entry.input)
    const answers = pdfForms.map((unicode) => normalizeForComparison(unicode, entry.input))
    if (answers.includes(normalized)) {
      s.match++
    } else {
      s.mismatch++
      if (s.mismatches.length < 50) {
        s.mismatches.push({
          file: relPath,
          line: lineNumber,
          input: entry.input,
          pdf: pdfForms.join(' / '),
          jeomsarang: normalized,
        })
      }
    }
  })

  return s
}

async function main() {
  const perCategory = new Map<string, CategoryStats>()
  const perFile = new Map<string, CategoryStats>()
  const grand = newStats()

  const dirs = await readdir(TEST_CASES_DIR, { withFileTypes: true })
  for (const dirent of dirs) {
    if (!dirent.isDirectory()) continue
    const dir = dirent.name
    if (dir.endsWith('_corpus')) continue
    const dirPath = join(TEST_CASES_DIR, dir)
    const files = await readdir(dirPath)
    const jsonFiles = files.filter((f) => f.endsWith('.json')).sort()

    const catStats = newStats()
    for (const file of jsonFiles) {
      const filePath = join(dirPath, file)
      const relPath = `${dir}/${file}`
      const fileStats = await processFile(filePath, relPath)
      perFile.set(relPath, fileStats)
      add(catStats, fileStats)
    }
    perCategory.set(dir, catStats)
    add(grand, catStats)
  }

  await mkdir(dirname(REPORT_PATH), { recursive: true })

  const lines: string[] = []
  lines.push('# 점사랑 (BrailleTransLibrary) 정답률 벤치마크')
  lines.push('')
  lines.push(`- 측정일: ${new Date().toISOString().slice(0, 10)}`)
  lines.push('- 비교 기준: PDF 규정 (2024 개정 한국 점자 규정)')
  lines.push('  - PDF 정답 = test_cases JSON 의 `unicode` 필드')
  lines.push(
    '  - 점사랑 결과 = test_cases JSON 의 `jeomsarang` 필드 (BrailleTransLibrary DLL 로 직접 점역)',
  )
  lines.push('- 비교 방식: 유니코드 문자열 동치. ASCII 공백은 점자 빈칸으로 맞추고, 입력 경계가 영문자이면 외곽 ⠴/⠲ 를 양쪽에서 뗀다 (three_way_bench 와 같은 기준).')
  lines.push('- Skip 정책: LaTeX 변형, 빈 input, jeomsarang 키 없음, unicode 미정의 항목 제외')
  lines.push('')

  lines.push('## 전체 요약')
  lines.push('')
  lines.push('| 항목 | 값 |')
  lines.push('|---|---:|')
  lines.push(`| 전체 testcase | ${grand.total} |`)
  lines.push(`| 측정 대상 | ${grand.measured} |`)
  lines.push(`| 제외 (LaTeX) | ${grand.skipped_latex} |`)
  lines.push(`| 제외 (빈 input) | ${grand.skipped_empty_input} |`)
  lines.push(`| 제외 (jeomsarang 키 없음) | ${grand.skipped_no_jeomsarang} |`)
  lines.push(`| 제외 (unicode 없음) | ${grand.skipped_no_unicode} |`)
  lines.push(
    `| **점사랑 PDF 정답 일치** | **${grand.match} (${pct(grand.match, grand.measured)})** |`,
  )
  lines.push(
    `| **점사랑 PDF 정답 불일치** | **${grand.mismatch} (${pct(grand.mismatch, grand.measured)})** |`,
  )
  lines.push('')
  lines.push('> 참고 — braillify 의 PDF 정답 일치는 `cargo test --release -p braillify test_by_testcase` 로 본다 (`limitation` 항목 외 100%).')
  lines.push('')

  lines.push('## 카테고리별')
  lines.push('')
  lines.push('| 카테고리 | 전체 | 측정 | 일치 | 불일치 | 일치율 |')
  lines.push('|---|---:|---:|---:|---:|---:|')
  const catKeys = [...perCategory.keys()].sort()
  for (const k of catKeys) {
    const s = perCategory.get(k)
    if (!s) continue
    lines.push(
      `| ${k}/ | ${s.total} | ${s.measured} | ${s.match} | ${s.mismatch} | ${pct(s.match, s.measured)} |`,
    )
  }
  lines.push('')

  lines.push('## 파일별 (상위 30개, 일치율 낮은 순)')
  lines.push('')
  const fileEntries = [...perFile.entries()]
    .filter(([, s]) => s.measured > 0)
    .sort((a, b) => a[1].match / a[1].measured - b[1].match / b[1].measured)
    .slice(0, 30)
  lines.push('| 파일 | 측정 | 일치 | 불일치 | 일치율 |')
  lines.push('|---|---:|---:|---:|---:|')
  for (const [k, s] of fileEntries) {
    lines.push(
      `| ${k} | ${s.measured} | ${s.match} | ${s.mismatch} | ${pct(s.match, s.measured)} |`,
    )
  }
  lines.push('')

  lines.push('## 해석')
  lines.push('')
  lines.push('이 측정은 점사랑 7.0 의 PDF 규정 준수도에 대한 객관적 지표이다.')
  lines.push(
    '일치하지 않는 testcase 는 점사랑 결과가 2024 개정 한국 점자 규정과 다르다는 의미이며,',
  )
  lines.push(
    'braillify 의 정답성과는 무관하다 (braillify 알고리즘은 점사랑 결과를 참조하지 않는다 — AGENTS.md RED LINE).',
  )
  lines.push('')
  lines.push('상세 미스매치 목록은 [`JEOMSARANG_MISMATCHES.md`](./JEOMSARANG_MISMATCHES.md) 참고.')
  lines.push('')

  await writeFile(REPORT_PATH, lines.join('\n'), 'utf-8')

  const mmLines: string[] = []
  mmLines.push('# 점사랑 7.0 미스매치 상세 (PDF 정답 ≠ jeomsarang)')
  mmLines.push('')
  mmLines.push('각 카테고리에서 처음 50개까지만 기록한다 (보고서 크기 제한).')
  mmLines.push('')
  for (const [relPath, s] of perFile.entries()) {
    if (s.mismatches.length === 0) continue
    mmLines.push(`## ${relPath} (${s.mismatch} 미스매치)`)
    mmLines.push('')
    mmLines.push('| line | input | PDF (unicode) | 점사랑 (jeomsarang) |')
    mmLines.push('|---:|---|---|---|')
    for (const m of s.mismatches) {
      const inEsc = m.input.replace(/\|/g, '\\|')
      mmLines.push(`| ${m.line} | \`${inEsc}\` | \`${m.pdf}\` | \`${m.jeomsarang}\` |`)
    }
    mmLines.push('')
  }
  await writeFile(MISMATCH_PATH, mmLines.join('\n'), 'utf-8')

  console.log('='.repeat(60))
  console.log('점사랑 7.0 정답률 벤치마크 결과')
  console.log('='.repeat(60))
  console.log(`전체:     ${grand.total}`)
  console.log(`측정:     ${grand.measured}`)
  console.log(`일치:     ${grand.match} (${pct(grand.match, grand.measured)})`)
  console.log(`불일치:   ${grand.mismatch} (${pct(grand.mismatch, grand.measured)})`)
  const skipTotal =
    grand.skipped_latex +
    grand.skipped_empty_input +
    grand.skipped_no_jeomsarang +
    grand.skipped_no_unicode
  console.log(`Skip:     ${skipTotal}`)
  console.log(`  - LaTeX:              ${grand.skipped_latex}`)
  console.log(`  - 빈 input:           ${grand.skipped_empty_input}`)
  console.log(`  - jeomsarang 키 없음:  ${grand.skipped_no_jeomsarang}`)
  console.log(`  - unicode 없음:       ${grand.skipped_no_unicode}`)
  console.log('')
  console.log('보고서:   bench/JEOMSARANG_BENCH.md')
  console.log('미스매치: bench/JEOMSARANG_MISMATCHES.md')
}

main().catch((err) => {
  console.error(err)
  process.exit(1)
})

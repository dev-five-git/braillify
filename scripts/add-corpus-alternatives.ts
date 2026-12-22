/**
 * 규정이 정하지 않아 점역자마다 갈리는 두 가지를, 말뭉치 정답에 두 꼴 모두
 * (`alternatives`) 적는다.
 *
 * 1. 글머리 기호(△·▲)가 묵자에서 뒷말에 붙어 있을 때 기호 뒤 빈칸.
 *    국립국어원 회신(점자 상담 376번, questions/answered/24): 규정에 정한 바가 없고
 *    띄어 쓰기를 권장한다. 2025년판은 띄고 2023·2024년판은 붙인다.
 * 2. 로마자만 든 소괄호 뒤에 로마자가 이어질 때 괄호의 종류.
 *    국립국어원 회신(questions/00-현황.txt 04): 소괄호 종류는 규정에 없고 점역자의
 *    선택이다. 한글 괄호로 적고 로마자 구간을 괄호마다 여닫는 꼴
 *    (`⠦⠄⠴UHD⠠⠴ ⠴LCD`)과, 로마자 구간을 괄호 앞에서 열어 영어 괄호로 적는 꼴
 *    (`⠴⠐⠣UHD⠐⠜ LCD`)이 판본마다, 문장마다 갈린다.
 *
 * 3. 제14항의 글자(나·다·마·바·자·카·타·파·하) 뒤에 '예'로 시작하는 글자가 올 때 약자.
 *    국립국어원 회신(점자 상담 1913번, 2026-09-11): 제11항의 구분표가 있어 잘못 읽힐
 *    여지가 없으므로 약자를 쓸 수 있고, 풀어 적어도 틀린 표기가 아니다
 *    (`나예` ⠉⠤⠌ 과 ⠉⠣⠤⠌).
 *
 * 말뭉치의 원래 정답(`internal`/`expected`/`unicode`)과 경쟁사 칸은 건드리지 않는다.
 * 점역기 출력을 보지 않고 정답의 점형만 규칙으로 바꿔 쓴다. 다시 돌려도 결과가 같다.
 * 말뭉치를 다시 임포트한 뒤에는 이 스크립트를 다시 돌린다.
 *
 *   bun scripts/add-corpus-alternatives.ts
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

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
/** 한 문장에 적는 정답 꼴의 상한. 넘으면 그 문장은 건드리지 않는다. */
const MAX_FORMS = 8

const cell = (braille: string) => [...braille].map((ch) => BRAILLE.indexOf(ch))
const BLANK = 0
const BULLET = cell('⠸⠬')
const NUMBER_SIGN = cell('⠼')[0]
const ROMAN = cell('⠴')[0]
const TERMINATOR = cell('⠲')[0]
const KOREAN_OPEN = cell('⠦⠄')
const KOREAN_CLOSE = cell('⠠⠴')
const UEB_OPEN = cell('⠐⠣')
const UEB_CLOSE = cell('⠐⠜')

interface Form {
  internal: string
  expected: string
  unicode: string
}

interface Entry extends Partial<Form> {
  input: string
  alternatives?: Form[]
  [key: string]: unknown
}

/** 점형 하나와 그것을 적은 내부표기 글자. 바꿔 쓰지 않는 칸은 원래 글자를 지킨다. */
interface Cell {
  cell: number
  char: string
}

function cellsOf(internal: string): Cell[] | null {
  const cells: Cell[] = []
  for (const char of internal) {
    const value =
      char in SPECIAL ? SPECIAL[char] : PATTERN.indexOf(char.toLowerCase())
    if (value < 0) return null
    cells.push({ cell: value, char })
  }
  return cells
}

const written = (values: number[]): Cell[] =>
  values.map((value) => ({ cell: value, char: PATTERN[value] }))

function formOf(cells: Cell[]): Form {
  return {
    internal: cells.map(({ char }) => char).join(''),
    expected: cells.map(({ cell: value }) => value).join(''),
    unicode: cells.map(({ cell: value }) => BRAILLE[value]).join(''),
  }
}

const startsWith = (cells: Cell[], at: number, values: number[]) =>
  values.every((value, offset) => cells[at + offset]?.cell === value)

// ── 1. 글머리 기호 ─────────────────────────────────────────────────────────

/** 묵자에서 글머리 기호마다 뒷말에 붙어 있는지. */
function attachedBullets(input: string): boolean[] {
  const chars = [...input]
  return chars.flatMap((ch, at) =>
    ch === '△' || ch === '▲'
      ? [at + 1 < chars.length && !/\s/.test(chars[at + 1])]
      : [],
  )
}

/** 붙은 글머리 기호 뒤를 모두 띈 꼴과 모두 붙인 꼴. 짝이 맞지 않으면 빈 배열. */
function bulletForms(cells: Cell[], input: string): Cell[][] {
  const attached = attachedBullets(input)
  if (!attached.some(Boolean)) return []
  const forms: Cell[][] = []
  for (const spaced of [false, true]) {
    const out: Cell[] = []
    let bullet = 0
    for (let at = 0; at < cells.length; at++) {
      out.push(cells[at])
      if (at === 0 || !startsWith(cells, at - 1, BULLET)) continue
      const isAttached = attached[bullet++]
      if (!isAttached || at + 1 >= cells.length) continue
      const blankFollows = cells[at + 1].cell === BLANK
      if (spaced && !blankFollows) out.push(...written([BLANK]))
      if (!spaced && blankFollows) at++
    }
    if (bullet !== attached.length) return []
    forms.push(out)
  }
  return forms
}

// ── 2. 로마자 괄호 뒤 로마자 ───────────────────────────────────────────────

/**
 * 닫는 괄호 뒤에 로마자가 어떻게 이어지는지: 붙어서(`(CC)TV`), 띄어서(`(UHD) LCD`),
 * 붙임표로(`(GTX)-A`), 쉼표와 빈칸 뒤에(`(AI), ESG`).
 */
type Tail = 'attached' | 'spaced' | 'hyphen' | 'comma'

const HYPHEN = cell('⠤')[0]
/** 로마자 구간 안의 쉼표(통일영어점자)와 구간 밖의 쉼표(제49항). */
const UEB_COMMA = cell('⠂')[0]
const KOREAN_COMMA = cell('⠐')[0]

/** 꼬리를 한글 괄호 꼴과 영어 괄호 꼴에서 각각 적는 점형. */
const TAILS: Record<Tail, { korean: number[]; ueb: number[] }> = {
  attached: { korean: [ROMAN], ueb: [] },
  spaced: { korean: [BLANK, ROMAN], ueb: [BLANK] },
  hyphen: { korean: [HYPHEN, ROMAN], ueb: [HYPHEN] },
  comma: { korean: [KOREAN_COMMA, BLANK, ROMAN], ueb: [UEB_COMMA, BLANK] },
}

/** 묵자에서 로마자로 시작하고 한글이 없는 소괄호마다, 뒤에 로마자가 이어지는 꼴. */
function romanBracketTails(input: string): (Tail | null)[] {
  const tails: (Tail | null)[] = []
  const group = /\(([A-Za-z][^()\uAC00-\uD7A3\u3131-\u3163]*)\)/g
  for (const match of input.matchAll(group)) {
    const rest = input.slice(match.index + match[0].length)
    if (/^[A-Za-z]/.test(rest)) tails.push('attached')
    else if (/^ [A-Za-z]/.test(rest)) tails.push('spaced')
    else if (/^-[A-Za-z]/.test(rest)) tails.push('hyphen')
    else if (/^, [A-Za-z]/.test(rest)) tails.push('comma')
    else tails.push(null)
  }
  return tails
}

interface Site {
  /** 여는 표시(`⠦⠄⠴` 또는 `⠴⠐⠣`)의 자리. */
  start: number
  /** 닫는 표시와 그 뒤 꼬리까지 지난 자리. */
  end: number
  body: Cell[]
  tail: Tail
}

/** 괄호 하나를 한글 괄호 꼴이나 영어 괄호 꼴로 적는다. */
function writeSite(site: Site, korean: boolean): Cell[] {
  const tail = korean ? TAILS[site.tail].korean : TAILS[site.tail].ueb
  return korean
    ? [
        ...written([...KOREAN_OPEN, ROMAN]),
        ...site.body,
        ...written([...KOREAN_CLOSE, ...tail]),
      ]
    : [
        ...written([ROMAN, ...UEB_OPEN]),
        ...site.body,
        ...written([...UEB_CLOSE, ...tail]),
      ]
}

/**
 * 정답에서 로마자 괄호를 차례로 찾아 묵자의 괄호와 짝짓는다. 수가 맞지 않거나, 꼬리가
 * 어느 꼴로도 읽히지 않으면 null — 그 문장은 건드리지 않는다.
 */
function bracketSites(cells: Cell[], input: string): Site[] | null {
  const tails = romanBracketTails(input)
  if (!tails.some((tail) => tail !== null)) return null
  const sites: Site[] = []
  let group = 0
  for (let at = 0; at < cells.length; at++) {
    const korean = startsWith(cells, at, [...KOREAN_OPEN, ROMAN])
    const ueb = startsWith(cells, at, [ROMAN, ...UEB_OPEN])
    if (!korean && !ueb) continue
    const tail = tails[group++]
    if (tail === undefined) return null
    const close = korean ? KOREAN_CLOSE : UEB_CLOSE
    let bodyEnd = at + 3
    while (bodyEnd < cells.length && !startsWith(cells, bodyEnd, close)) {
      bodyEnd++
    }
    if (bodyEnd >= cells.length) return null
    const body = cells.slice(at + 3, bodyEnd)
    // 괄호 안에서 구간이 닫히거나 다시 열리면 로마자만 든 괄호가 아니다.
    if (body.some(({ cell: value }) => value === TERMINATOR || value === ROMAN)) {
      return null
    }
    if (tail === null) {
      at = bodyEnd + 1
      continue
    }
    const site: Site = { start: at, end: bodyEnd + 2, body, tail }
    const own = writeSite(site, korean)
    site.end = at + own.length
    // 제 꼴로 다시 적어 정답과 같아야 꼬리를 바르게 읽은 것이다.
    const reproduces = own.every(
      ({ cell: value }, offset) => cells[at + offset]?.cell === value,
    )
    // 영어 괄호 꼴에서 띈 뒤에 수가 오면(`⠐⠜ ⠼`) 한글 괄호 꼴에도 로마자표가 없다.
    const numberFollows = cells[site.end]?.cell === NUMBER_SIGN
    // 영어 괄호 꼴은 구간이 이어져야 한다. 바로 닫히면 뒤 로마자가 제 구간을 연 것이다.
    const sectionCloses = !korean && cells[site.end]?.cell === TERMINATOR
    if (!reproduces || numberFollows || sectionCloses) return null
    sites.push(site)
    at = site.end - 1
  }
  return group === tails.length && sites.length > 0 ? sites : null
}

/** 괄호마다 두 꼴을 골라 적은 모든 조합. */
function bracketForms(cells: Cell[], input: string): Cell[][] {
  const sites = bracketSites(cells, input)
  if (!sites || 2 ** sites.length > MAX_FORMS) return []
  const forms: Cell[][] = []
  for (let choice = 0; choice < 2 ** sites.length; choice++) {
    const out: Cell[] = []
    let from = 0
    sites.forEach((site, index) => {
      out.push(...cells.slice(from, site.start))
      out.push(...writeSite(site, ((choice >> index) & 1) === 1))
      from = site.end
    })
    out.push(...cells.slice(from))
    forms.push(out)
  }
  return forms
}

// ── 3. 제14항 글자 뒤의 '예' ───────────────────────────────────────────────

/** 제14항 글자의 첫소리 점형: ㄴ ㄷ ㅁ ㅂ ㅈ ㅋ ㅌ ㅍ ㅎ. */
const RULE_14_INITIALS = new Set(cell('⠉⠊⠑⠘⠨⠋⠓⠙⠚'))
const VOWEL_A = cell('⠣')[0]
const YE_AFTER_SEPARATOR = cell('⠤⠌')

/** 첫소리가 ㅇ, 모음이 ㅖ 인 글자(예·옌·옐 …). */
const beginsWithYe = (ch: string | undefined) => {
  const code = ch?.codePointAt(0) ?? 0
  return (
    code >= 0xac00 && code <= 0xd7a3 && Math.floor((code - 0xac00) / 28) === 11 * 21 + 7
  )
}

/** 약자를 모두 쓴 꼴과 모두 풀어 적은 꼴. 묵자의 자리 수와 맞지 않으면 빈 배열. */
function yeForms(cells: Cell[], input: string): Cell[][] {
  const chars = [...input]
  const sites = chars.filter(
    (ch, at) => '나다마바자카타파하따빠짜'.includes(ch) && beginsWithYe(chars[at + 1]),
  ).length
  if (sites === 0) return []
  const forms: Cell[][] = []
  for (const spelled of [false, true]) {
    const out: Cell[] = []
    let found = 0
    for (let at = 0; at < cells.length; at++) {
      out.push(cells[at])
      if (!RULE_14_INITIALS.has(cells[at].cell)) continue
      const hasVowel = cells[at + 1]?.cell === VOWEL_A
      if (!startsWith(cells, at + (hasVowel ? 2 : 1), YE_AFTER_SEPARATOR)) continue
      found++
      if (spelled) out.push(...written([VOWEL_A]))
      if (hasVowel) at++
    }
    if (found !== sites) return []
    forms.push(out)
  }
  return forms
}

// ── 정답 묶기 ──────────────────────────────────────────────────────────────

function alternativesOf(entry: Entry): Form[] | null {
  if (!entry.internal) return null
  const original = cellsOf(entry.internal)
  if (!original) return null
  const first = formOf(original)
  if (first.expected !== entry.expected || first.unicode !== entry.unicode) {
    return null
  }
  let variants: Cell[][] = [original]
  for (const vary of [bulletForms, bracketForms, yeForms]) {
    variants = variants.flatMap((cells) => [cells, ...vary(cells, entry.input)])
  }
  const forms: Form[] = []
  for (const form of variants.map(formOf)) {
    if (!forms.some((known) => known.unicode === form.unicode)) forms.push(form)
  }
  return forms.length > 1 && forms.length <= MAX_FORMS ? forms : null
}

/** `alternatives` 를 `unicode` 바로 뒤에 둔다(경쟁사 칸 앞). 없으면 지운다. */
function withAlternatives(entry: Entry, alternatives: Form[] | null): Entry {
  const out: Entry = { input: entry.input }
  for (const [key, value] of Object.entries(entry)) {
    if (key === 'alternatives') continue
    out[key] = value
    if (key === 'unicode' && alternatives) out.alternatives = alternatives
  }
  return out
}

const root = join(import.meta.dir, '..', 'test_cases')
let withForms = 0
let changedEntries = 0
for (const dir of readdirSync(root).filter((name) => /_corpus$/.test(name))) {
  for (const file of readdirSync(join(root, dir)).filter((name) =>
    name.endsWith('.json'),
  )) {
    const path = join(root, dir, file)
    const text = readFileSync(path, 'utf-8')
    const entries = JSON.parse(text) as Entry[]
    let touched = false
    const next = entries.map((entry) => {
      const alternatives = alternativesOf(entry)
      if (alternatives) withForms++
      if (
        JSON.stringify(entry.alternatives ?? null) ===
        JSON.stringify(alternatives)
      ) {
        return entry
      }
      touched = true
      changedEntries++
      return withAlternatives(entry, alternatives)
    })
    if (!touched) continue
    const newline = text.includes('\r\n') ? '\r\n' : '\n'
    const body = JSON.stringify(next, null, 2).replace(/\n/g, newline)
    writeFileSync(path, body + (text.endsWith('\n') ? newline : ''))
  }
}
console.log(`entries with alternatives: ${withForms}, rewritten: ${changedEntries}`)

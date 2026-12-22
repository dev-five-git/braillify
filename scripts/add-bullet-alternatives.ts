/**
 * 글머리 기호(△·▲)가 묵자에서 뒷말에 붙어 있는 말뭉치 문장에, 기호 뒤를 띈 점역과
 * 붙인 점역을 둘 다 정답(`alternatives`)으로 적는다.
 *
 * 근거: 국립국어원 회신(점자 상담 376번, questions/answered/24) — 글머리 기호의
 * 띄어쓰기는 규정에 정한 바가 없고 띄어 쓰기를 권장한다. 말뭉치도 판본마다 갈린다
 * (2025년판은 띄고 2023·2024년판은 붙인다). 그래서 두 꼴 모두 맞는 점역이다.
 *
 * 말뭉치의 원래 정답(`internal`/`expected`/`unicode`)과 경쟁사 칸은 건드리지 않는다.
 * 다시 돌려도 결과가 같다. 말뭉치를 다시 임포트한 뒤에는 이 스크립트를 다시 돌린다.
 *
 *   bun scripts/add-bullet-alternatives.ts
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

/** 글머리 기호 △·▲ 의 점형 ⠸⠬ (PATTERN 의 `_+`). */
const BULLET = [56, 44]
const BULLET_CHARS = new Set(['△', '▲'])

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

function cellsOf(internal: string): number[] | null {
  const cells: number[] = []
  for (const ch of internal) {
    const cell =
      ch in SPECIAL ? SPECIAL[ch] : PATTERN.indexOf(ch.toLowerCase())
    if (cell < 0) return null
    cells.push(cell)
  }
  return cells
}

function formOf(internal: string): Form | null {
  const cells = cellsOf(internal)
  if (!cells) return null
  return {
    internal,
    expected: cells.join(''),
    unicode: cells.map((cell) => BRAILLE[cell]).join(''),
  }
}

/** 묵자에서 글머리 기호마다 뒷말에 붙어 있는지. */
function attachedBullets(input: string): boolean[] {
  const chars = [...input]
  return chars.flatMap((ch, at) =>
    BULLET_CHARS.has(ch)
      ? [at + 1 < chars.length && !/\s/.test(chars[at + 1])]
      : [],
  )
}

/** 붙은 글머리 기호 뒤를 모두 띄거나(`spaced`) 모두 붙인 `internal`. 짝이 맞지 않으면 null. */
function respace(
  internal: string,
  attached: boolean[],
  spaced: boolean,
): string | null {
  const chars = [...internal]
  const cells = cellsOf(internal)
  if (!cells) return null
  let out = ''
  let bullet = 0
  for (let at = 0; at < chars.length; at++) {
    out += chars[at]
    const closesBullet =
      at > 0 && cells[at - 1] === BULLET[0] && cells[at] === BULLET[1]
    if (!closesBullet) continue
    const isAttached = attached[bullet++]
    if (!isAttached || at + 1 >= chars.length) continue
    const blankFollows = cells[at + 1] === 0
    if (spaced && !blankFollows) out += ' '
    if (!spaced && blankFollows) at++
  }
  return bullet === attached.length ? out : null
}

function alternativesOf(entry: Entry): Form[] | null {
  const attached = attachedBullets(entry.input)
  if (!attached.some(Boolean) || !entry.internal) return null
  const original = formOf(entry.internal)
  if (
    !original ||
    original.expected !== entry.expected ||
    original.unicode !== entry.unicode
  ) {
    return null
  }
  const forms = [original]
  for (const spaced of [false, true]) {
    const internal = respace(entry.internal, attached, spaced)
    const form = internal === null ? null : formOf(internal)
    if (!form) return null
    if (!forms.some((known) => known.internal === form.internal)) {
      forms.push(form)
    }
  }
  return forms.length > 1 ? forms : null
}

/** `alternatives` 를 `unicode` 바로 뒤에 둔다(경쟁사 칸 앞). */
function withAlternatives(entry: Entry, alternatives: Form[]): Entry {
  const out: Entry = { input: entry.input }
  for (const [key, value] of Object.entries(entry)) {
    if (key === 'alternatives') continue
    out[key] = value
    if (key === 'unicode') out.alternatives = alternatives
  }
  return out
}

const root = join(import.meta.dir, '..', 'test_cases')
let changedEntries = 0
let skipped = 0
for (const dir of readdirSync(root).filter((name) => /_corpus$/.test(name))) {
  for (const file of readdirSync(join(root, dir)).filter((name) =>
    name.endsWith('.json'),
  )) {
    const path = join(root, dir, file)
    const text = readFileSync(path, 'utf-8')
    const entries = JSON.parse(text) as Entry[]
    let touched = false
    const next = entries.map((entry) => {
      if (!attachedBullets(entry.input).some(Boolean)) return entry
      const alternatives = alternativesOf(entry)
      if (!alternatives) {
        skipped++
        return entry
      }
      if (
        JSON.stringify(entry.alternatives) === JSON.stringify(alternatives)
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
console.log(`alternatives written: ${changedEntries}, skipped: ${skipped}`)

import { mkdtemp, readdir, readFile, realpath, rm, unlink } from 'node:fs/promises'
import { join } from 'node:path'
import { spawn, spawnSync, type ChildProcess, type SpawnSyncReturns } from 'node:child_process'

import type { Partner } from './together-data'

export type ChromeResult = Pick<SpawnSyncReturns<string>, 'status' | 'error' | 'stderr'>

export function chromeFailure(result: ChromeResult, label: string, elapsed: number, outputExists: boolean) {
  const diagnostics = [...(result.stderr || '').matchAll(/\b(?:ERROR|WARNING):[a-zA-Z0-9_.-]+\(\d+\)/g)].map((match) => match[0])
  const code = (result.error as NodeJS.ErrnoException | undefined)?.code || 'none'
  return `Chrome image generation failed: ${label} elapsed=${Math.round(elapsed)}ms status=${result.status} error=${code} outputExistsAfter=${outputExists} (may predate invocation) stderr=${diagnostics.join(',') || '(no recognized diagnostics)'}`
}

const PNG_SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])

/** A PNG is complete once its last chunk is IEND (length, type, CRC: the type sits 8 bytes from the end). */
export const pngComplete = (png: Buffer) => png.length >= 20 && png.subarray(0, 8).equals(PNG_SIGNATURE) && png.toString('latin1', png.length - 8, png.length - 4) === 'IEND'

/** Stops a process and the helpers it started: killing only Chrome's browser process leaves renderers holding its files. */
// One expression so line coverage does not depend on the OS. On POSIX the child leads its own group (`detached`).
// A group that has already gone makes `process.kill` throw ESRCH; gone is what was asked for, so the kill is best effort.
const killTree = (child: ChildProcess) => { try { if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F']); else process.kill(-child.pid!, 'SIGKILL') } catch { /* already gone */ } }

/**
 * Runs Chrome until it exits, or until it has written a complete PNG to `output` and then
 * fails to exit within `grace` ms.
 *
 * Headless Chrome on macOS sometimes writes the screenshot and then never exits, so a
 * finished file counts as success. Chrome that exits by itself is left to do so, which lets
 * it reap its helper processes. The caller removes any old `output` first so the file can
 * only come from this run.
 */
export function captureScreenshot(command: string, args: string[], output: string, timeout: number, grace = 2000) {
  return new Promise<ChromeResult>((resolve) => {
    const child = spawn(command, args, { stdio: ['ignore', 'ignore', 'pipe'], detached: process.platform !== 'win32' })
    let stderr = '', captured = false, timedOut = false, settled = false
    let stop: ReturnType<typeof setTimeout> | undefined
    const finish = (result: ChromeResult) => {
      if (settled) return
      settled = true
      clearInterval(poll)
      clearTimeout(timer)
      clearTimeout(stop)
      resolve(result)
    }
    child.stderr.setEncoding('utf8').on('data', (chunk: string) => { stderr += chunk })
    const poll = setInterval(async () => {
      // Chrome may exit while the file is being read: once settled, no kill is scheduled.
      if (captured || !(await readFile(output).then(pngComplete, () => false)) || settled) return
      captured = true
      stop = setTimeout(() => killTree(child), grace)
    }, 200)
    const timer = setTimeout(() => {
      timedOut = true
      killTree(child)
    }, timeout)
    child.on('error', (error) => finish({ status: null, error, stderr }))
    child.on('exit', (status) => {
      if (captured) finish({ status: 0, stderr })
      else if (timedOut) finish({ status: null, error: Object.assign(new Error(`Chrome timed out after ${timeout}ms`), { code: 'ETIMEDOUT' }), stderr })
      else finish({ status, stderr })
    })
  })
}

export async function withChromeProfile<T>(work: string, run: (profile: string) => T | Promise<T>): Promise<T> {
  const profile = await mkdtemp(join(work, 'profile-'))
  // Chrome's helper processes can outlive the killed browser for a moment and hold the profile open.
  try { return await run(profile) } finally { await rm(profile, { recursive: true, force: true, maxRetries: 10 }) }
}

export const escapeHtml = (value: string) => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')

export function translateName(executable: string, name: string) {
  const result = spawnSync(executable, ['--', name], { encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`Braille generation failed: ${result.stderr || result.error}`)
  return result.stdout
}

export function brailleSvg(text: string) {
  const cells = Array.from(text)
  const scale = Math.min(1, 960 / (cells.length * 22 || 1))
  const radius = Math.max(2, 3 * scale)
  const width = cells.length ? (cells.length - 1) * 22 * scale + 9 * scale + 2 * radius : 0
  if (width > 960) throw new Error('Braille is too long to fit')
  const height = (cells.some((cell) => ((cell.codePointAt(0)! - 0x2800) & 0xc0) !== 0) ? 27 : 18) * scale + 2 * radius
  const circles = cells.flatMap((cell, index) => {
    const bits = cell.codePointAt(0)! - 0x2800
    if (bits < 0 || bits > 255) throw new Error('Invalid braille cell')
    return [0, 1, 2, 3, 4, 5, 6, 7].filter((bit) => bits & (1 << bit)).map((bit) => {
      const x = index * 22 * scale + radius + (bit < 3 || bit === 6 ? 0 : 9 * scale)
      const y = radius + [0, 9, 18, 0, 9, 18, 27, 27][bit] * scale
      return `<circle cx="${x}" cy="${y}" r="${radius}"/>`
    })
  }).join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" fill="#787878">${circles}</svg>`
}

export async function pruneTogetherImages(partners: Partner[], publicDir: string) {
  const safeRoot = await realpath(publicDir)
  const approved = new Set(partners.map((partner) => String(partner.issue)))
  for (const group of ['cert', 'badge']) {
    const directory = join(safeRoot, 'together', group)
    let resolved: string
    try { resolved = await realpath(directory) } catch (error) { if ((error as NodeJS.ErrnoException).code === 'ENOENT') continue; throw error }
    if (!resolved.startsWith(`${safeRoot}${process.platform === 'win32' ? '\\' : '/'}`)) throw new Error('Image directory is outside public directory')
    for (const entry of await readdir(resolved, { withFileTypes: true })) {
      const match = group === 'cert' ? /^org-(\d+)(?:@2x)?\.png$/.exec(entry.name) : /^org-(\d+)-(?:light|dark)(?:@2x)?\.png$/.exec(entry.name)
      if (entry.isFile() && match && !approved.has(match[1])) await unlink(join(resolved, entry.name))
    }
  }
}

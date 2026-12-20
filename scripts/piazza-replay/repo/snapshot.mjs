import { execFileSync } from 'node:child_process'
import { git, repo } from '../fixture.mjs'

const pool = new Map()
const versions = new Map()
export function snapshot(ref) {
  if (!/^[a-f0-9]{7,40}\^?$/.test(ref)) throw new Error('Expected a historical ref')
  const commit = git('rev-parse', ref).trim()
  if (!versions.has(commit)) versions.set(commit, load(commit))
  return { commit, files: new Map(versions.get(commit)) }
}

function load(commit) {
  const entries = git('ls-tree', '-r', '-z', commit, '--', 'src/').split('\0')
  const blobs = new Map()
  for (const entry of entries) {
    const m = entry.match(/^100(?:644|755) blob ([a-f0-9]+)\t(src\/[\w./-]+\.(?:tsx?|css))$/)
    if (m && !/\.(?:spec|test)\./.test(m[2])) blobs.set(m[2], m[1])
  }
  const missing = [...new Set(blobs.values())].filter(id => !pool.has(id))
  if (missing.length) fetchGit(missing)
  return [...blobs].map(([name, id]) => [name, pool.get(id)])
}

function fetchGit(hashes) {
  const data = execFileSync('git', ['cat-file', '--batch'], {
    cwd: repo, input: hashes.join('\n') + '\n', maxBuffer: 32_000_000, windowsHide: true,
  })
  let at = 0
  for (const hash of hashes) {
    const start = data.indexOf(10, at) + 1
    const [id, kind, bytes] = data.toString('ascii', at, start - 1).split(' ')
    if (hash !== id || kind !== 'blob' || !(Number(bytes) >= 0)) throw new Error('Invalid Git snapshot')
    pool.set(hash, data.toString('utf8', start, start + Number(bytes)))
    at = start + Number(bytes) + 1
  }
}

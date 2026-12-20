import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const releases = {
  x64: ['x86_64', 'd5fc949acafe8f2d758a243c106eeb41ba437eeb80e5860924a9956cd5657a54'],
  arm64: ['arm64', 'b901000191672d0f89db70d3474bad9881effa823f3870e4d4baecd27cb5a7f4'],
}

export const hostFiles = ['bin/cua-driver.exe', 'bin/cua-driver-uia.exe']

function verified(path, digest) {
  return existsSync(path) && createHash('sha256').update(readFileSync(path)).digest('hex') === digest
}

// The npm package includes the SDK but not the executable which owns the cursor overlay.
export function installWindowsHost(stage, dir, target, cache) {
  const [arch, digest] = releases[target.arch]
  const sdk = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')).dependencies['@trycua/cua-driver']
  if (sdk !== '0.77.0') throw Error('Update the Cua Driver host checksums with the SDK')
  const file = `cua-driver-rs-${sdk}-windows-${arch}-binary.zip`
  const url = `https://github.com/trycua/cua/releases/download/cua-driver-rs-v${sdk}/${file}`
  const cached = join(cache, file)
  const opts = { windowsHide: true, stdio: 'inherit' }
  if (!verified(cached, digest)) {
    const download = join(stage, file)
    execFileSync('curl', ['-fsSL', '--retry', '2', '--max-time', '120', '-o', download, url], opts)
    if (!verified(download, digest)) throw Error('Cua Driver Windows archive SHA-256 mismatch')
    copyFileSync(download, cached)
  }
  const bin = join(dir, 'bin')
  mkdirSync(bin, { recursive: true })
  execFileSync('tar', ['-xf', cached, '-C', bin, 'cua-driver.exe', 'cua-driver-uia.exe'], opts)
}

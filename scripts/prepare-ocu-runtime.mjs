#!/usr/bin/env node
// Stage the bundled Cua Driver runtime under src-native/resources/ocu-runtime.
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import {
  chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync,
  readFileSync, renameSync, rmSync, writeFileSync,
} from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

import { hostFiles, installWindowsHost } from './prepare-cua-host.mjs'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const output = join(root, 'src-native/resources/ocu-runtime')
const helperSrc = join(root, 'src-native/macos/OcuOverlayHelper.swift')
const source = join(root, 'ocu-runtime')
const files = ['package.json', 'package-lock.json', 'proxy.mjs', 'tools.mjs', 'telemetry-tap.mjs',
  'batch.mjs', 'observe.mjs', 'script.mjs', 'cursor-host.mjs']

function canRunNativeOnHost(target, arches) {
  return target.os === process.platform && arches.includes(process.arch)
}

function writeToolCatalog(runtimeDir) {
  const script = [
    'import { writeFileSync } from "node:fs";',
    'import { join } from "node:path";',
    'import { pathToFileURL } from "node:url";',
    'process.env.DO_NOT_TRACK = "1";',
    'const dir = process.argv[1];',
    'const { CuaDriver } = await import(pathToFileURL(join(dir, "node_modules/@trycua/cua-driver/dist/index.js")).href);',
    'const { catalog } = await import(pathToFileURL(join(dir, "tools.mjs")).href);',
    'const driver = CuaDriver.create({ embedded: true, claudeCodeCompatibility: false });',
    'try {',
    '  const tools = await catalog(driver);',
    '  writeFileSync(join(dir, "tool-catalog.json"), JSON.stringify(tools, null, 2) + "\\n");',
    '} finally {',
    '  await driver.shutdown();',
    '  driver.uniffiDestroy?.();',
    '}',
  ].join('\n')
  execFileSync(process.execPath, ['--input-type=module', '-e', script, runtimeDir], {
    cwd: runtimeDir,
    windowsHide: true,
    stdio: 'inherit',
  })
}

function targetPlatform() {
  const triple = process.env.PIAZZA_TARGET_TRIPLE || process.env.TAURI_ENV_TARGET_TRIPLE
  if (triple === 'universal-apple-darwin') return { os: 'darwin', arch: 'universal', triple }
  if (triple) {
    const arch = triple.startsWith('aarch64') ? 'arm64' : 'x64'
    if (triple.includes('apple-darwin')) return { os: 'darwin', arch, triple }
    if (triple.includes('windows')) return { os: 'win32', arch, triple }
    return { os: 'linux', arch, triple }
  }
  return { os: process.platform, arch: process.arch, triple: `${process.platform}-${process.arch}` }
}

function compileDarwinHelper(runtimeDir, arch) {
  const outBin = join(runtimeDir, 'ocu-overlay-helper')
  const frameworks = [
    '-framework', 'AppKit',
    '-framework', 'ApplicationServices',
    '-framework', 'CoreImage',
    '-framework', 'CoreMedia',
    '-framework', 'ImageIO',
    '-framework', 'QuartzCore',
    '-framework', 'ScreenCaptureKit',
    '-framework', 'UniformTypeIdentifiers',
  ]
  if (arch === 'universal') {
    const armBin = `${outBin}.arm64`
    const x64Bin = `${outBin}.x64`
    execFileSync(
      'swiftc',
      ['-swift-version', '5', '-O', '-target', 'arm64-apple-macosx13.0', helperSrc, '-o', armBin, ...frameworks],
      { stdio: 'inherit' },
    )
    execFileSync(
      'swiftc',
      ['-swift-version', '5', '-O', '-target', 'x86_64-apple-macosx13.0', helperSrc, '-o', x64Bin, ...frameworks],
      { stdio: 'inherit' },
    )
    execFileSync('lipo', ['-create', armBin, x64Bin, '-output', outBin], { stdio: 'inherit' })
    rmSync(armBin, { force: true })
    rmSync(x64Bin, { force: true })
  } else {
    const target = arch === 'x64' ? 'x86_64-apple-macosx13.0' : 'arm64-apple-macosx13.0'
    execFileSync(
      'swiftc',
      ['-swift-version', '5', '-O', '-target', target, helperSrc, '-o', outBin, ...frameworks],
      { stdio: 'inherit' },
    )
  }
  chmodSync(outBin, 0o755)
}

function stamp(target) {
  const h = createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url)))
  for (const name of files) h.update(readFileSync(join(source, name)))
  if (target.os === 'win32') h.update(readFileSync(new URL('./prepare-cua-host.mjs', import.meta.url)))
  if (target.os === 'darwin') h.update(readFileSync(helperSrc))
  return `${target.triple} cua-driver ${h.digest('hex')}`
}

function nativePackages(os, arch) {
  const suffix = { win32: '-msvc', linux: '-gnu', darwin: '' }[os]
  const platform = `${os}-${arch}${suffix}`
  return [`@trycua/cua-driver-${platform}`, `@ubjs/node-${platform}`]
}

function install(dir, os, arch) {
  mkdirSync(dir, { recursive: true })
  for (const name of ['package.json', 'package-lock.json']) {
    copyFileSync(join(source, name), join(dir, name))
  }
  const args = ['ci', '--ignore-scripts', '--no-audit', '--no-fund', '--include=optional',
    `--os=${os}`, `--cpu=${arch}`]
  const bundled = join(dirname(process.execPath), 'node_modules/npm/bin/npm-cli.js')
  const cli = process.env.npm_execpath ?? (existsSync(bundled) ? bundled : null)
  const opts = { cwd: dir, windowsHide: true, stdio: 'inherit' }
  if (cli?.endsWith('.js')) execFileSync(process.execPath, [cli, ...args], opts)
  else execFileSync('npm', args, { ...opts, shell: process.platform === 'win32' })
  for (const pkg of nativePackages(os, arch)) {
    if (!existsSync(join(dir, 'node_modules', pkg, 'package.json'))) throw Error(`Missing ${pkg}`)
  }
}

function main() {
  const target = targetPlatform()
  const arches = target.arch === 'universal' ? ['arm64', 'x64'] : [target.arch]
  const ready = join(output, '.ready')
  const fingerprint = stamp(target)
  const canGenerateCatalog = canRunNativeOnHost(target, arches)
  const baseRequired = [...arches.flatMap(arch => nativePackages(target.os, arch)
    .map(pkg => join('node_modules', pkg, 'package.json')))]
  if (target.os === 'win32') baseRequired.push(...hostFiles)
  if (target.os === 'darwin') baseRequired.push('ocu-overlay-helper')
  const required = [...files, ...baseRequired, ...(canGenerateCatalog ? ['tool-catalog.json'] : [])]
  if (existsSync(ready) && readFileSync(ready, 'utf8').trim() === fingerprint &&
      required.every(file => existsSync(join(output, file)))) return

  const prefix = `${target.triple} cua-driver `
  const sameDeps =
    existsSync(ready) &&
    readFileSync(ready, 'utf8').startsWith(prefix) &&
    baseRequired.every(file => existsSync(join(output, file))) &&
    ['package.json', 'package-lock.json'].every(
      name => existsSync(join(output, name)) &&
        readFileSync(join(output, name)).equals(readFileSync(join(source, name))),
    )
  if (sameDeps) {
    for (const file of files) copyFileSync(join(source, file), join(output, file))
    if (canGenerateCatalog) writeToolCatalog(output)
    writeFileSync(ready, fingerprint + '\n')
    return
  }

  mkdirSync(join(root, 'src-native/target'), { recursive: true })
  const stage = mkdtempSync(join(root, 'src-native/target', 'cua-runtime-'))
  const runtime = join(stage, 'runtime')
  const previous = join(stage, 'previous-runtime')
  try {
    install(runtime, target.os, arches[0])
    if (arches.length > 1) {
      const other = join(stage, 'other')
      install(other, target.os, arches[1])
      for (const pkg of nativePackages(target.os, arches[1])) {
        const path = join('node_modules', pkg)
        cpSync(join(other, path), join(runtime, path), { recursive: true })
      }
    }
    for (const file of files) copyFileSync(join(source, file), join(runtime, file))
    if (target.os === 'win32') installWindowsHost(stage, runtime, target, dirname(stage))
    if (target.os === 'darwin') compileDarwinHelper(runtime, target.arch)
    if (canGenerateCatalog) writeToolCatalog(runtime)
    writeFileSync(join(runtime, '.ready'), fingerprint + '\n')
    if (existsSync(output)) renameSync(output, previous)
    try {
      renameSync(runtime, output)
    } catch (error) {
      if (existsSync(previous)) renameSync(previous, output)
      throw error
    }
  } finally {
    if (!existsSync(previous) || existsSync(output)) rmSync(stage, { recursive: true, force: true })
  }
}

main()

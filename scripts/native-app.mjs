import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, rmSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const mode = process.argv[2]
if (mode !== 'run' && mode !== 'build') {
  throw new Error('用法：node scripts/native-app.mjs run|build')
}

function run(executable, args, env = process.env) {
  const result = spawnSync(executable, args, { cwd: root, stdio: 'inherit', env })
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
}

const source = join(root, 'src-native', 'resources')
run(process.execPath, ['scripts/prepare-pi-runtime.mjs'])
run(process.execPath, ['scripts/prepare-ocu-runtime.mjs'])

const cargoEnv = {
  ...process.env,
  PIAZZA_PI_RUNTIME_DIR: process.env.PIAZZA_PI_RUNTIME_DIR ?? join(source, 'pi-runtime'),
  PIAZZA_OCU_RUNTIME_DIR: process.env.PIAZZA_OCU_RUNTIME_DIR ?? join(source, 'ocu-runtime'),
}

if (mode === 'run' && process.platform === 'darwin') {
  const runner = join(root, 'scripts', 'run-dev.sh')
  cargoEnv.CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER ??= runner
  cargoEnv.CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER ??= runner
}

run('cargo', [mode, '--release', '--locked', '--manifest-path', 'src-native/Cargo.toml'], cargoEnv)

if (mode === 'build') {
  const target = process.env.CARGO_TARGET_DIR
    ? resolve(root, process.env.CARGO_TARGET_DIR)
    : join(root, 'src-native', 'target')
  const release = join(target, 'release')
  const resources = join(release, 'resources')
  mkdirSync(resources, { recursive: true })
  for (const name of ['pi-runtime', 'ocu-runtime', 'task-plan.ts', 'ask-user-question.ts']) {
    const dest = join(resources, name)
    rmSync(dest, { recursive: true, force: true })
    cpSync(join(source, name), dest, { recursive: true })
  }
  const executable = process.platform === 'win32' ? 'piazza-native.exe' : 'piazza-native'
  console.log(join(release, executable))
}

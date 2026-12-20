import { randomUUID } from 'node:crypto'
import { readFile, stat } from 'node:fs/promises'
import { basename, extname, join } from 'node:path'
import { runFile } from './orchestration-workspace.mjs'

const image = 'node:22-alpine'
const info = (label, status, detail = '', execution = undefined) => ({
  label,
  status,
  detail: detail.toWellFormed().slice(0, 1600),
  ...(execution ? { execution } : {}),
})

async function exists(path) {
  return stat(path).then(() => true, () => false)
}

export async function checkChanges(workspace, files, options = {}) {
  const allowShell = options.allowShell !== false
  const checks = []
  const jsFailures = []
  let jsChecked = 0
  const pyFiles = []
  let hasRust = false
  let hasGo = false
  let hasTs = false

  for (const file of files) {
    const format = extname(file).toLowerCase()
    const base = basename(file)
    const packageJson = ['package.json', 'package-lock.json'].includes(base)
    if (format === '.rs' || base === 'Cargo.toml') hasRust = true
    if (format === '.go' || base === 'go.mod') hasGo = true
    if (['.ts', '.tsx'].includes(format) || base === 'tsconfig.json') hasTs = true
    if (format === '.py') pyFiles.push(file)
    if (!packageJson && !['.js', '.mjs', '.cjs'].includes(format)) continue
    try {
      const path = join(workspace, file)
      if (packageJson) JSON.parse(await readFile(path, 'utf8'))
      else await runFile(process.execPath, ['--check', path], { windowsHide: true, timeout: 10_000 })
      jsChecked++
    } catch (error) {
      if (error.code === 'ENOENT' || String(error.stderr).includes('MODULE_NOT_FOUND')) continue
      jsFailures.push(`${file}: ${error.stderr || error.message}`)
    }
  }

  if (jsFailures.length || jsChecked) {
    checks.push(info(
      '文件语法',
      jsFailures.length ? 'failed' : 'passed',
      jsFailures.length ? jsFailures.join('\n') : `已检查 ${jsChecked} 个 JavaScript / JSON 文件`,
    ))
  }

  if (allowShell && pyFiles.length > 0) {
    checks.push(await checkPython(workspace, pyFiles))
  }

  if (allowShell && (hasRust || await exists(join(workspace, 'Cargo.toml')))) {
    const manifest = await findCargoManifest(workspace, files)
    if (manifest) {
      checks.push(await checkCargo(workspace, manifest))
    }
  }

  if (allowShell && hasGo && await exists(join(workspace, 'go.mod'))) {
    checks.push(await checkGo(workspace))
  }

  if (allowShell && hasTs && await exists(join(workspace, 'tsconfig.json'))) {
    const tscCheck = await checkTypeScript(workspace)
    if (tscCheck) checks.push(tscCheck)
  }

  const scripts = await readFile(join(workspace, 'package.json'), 'utf8')
    .then((value) => JSON.parse(value).scripts, () => null).catch(() => null)
  if (scripts?.test) checks.push(await testProject(workspace))
  else if (checks.length === 0) checks.push(info('项目测试', 'unavailable', '项目副本未配置自动化测试脚本。'))
  return checks
}

async function findCargoManifest(workspace, files) {
  if (await exists(join(workspace, 'Cargo.toml'))) return join(workspace, 'Cargo.toml')
  for (const dir of ['src-native', 'src-tauri']) {
    if (files.some((f) => f.replaceAll('\\', '/').startsWith(`${dir}/`))
      && await exists(join(workspace, dir, 'Cargo.toml'))) {
      return join(workspace, dir, 'Cargo.toml')
    }
  }
  return null
}

async function checkCargo(workspace, manifest) {
  const label = 'Rust 检查 · cargo check'
  try {
    const { stdout, stderr } = await runFile(
      'cargo',
      ['check', '--quiet', '--manifest-path', manifest],
      { cwd: workspace, timeout: 120_000, maxBuffer: 256 * 1024, windowsHide: true },
    )
    return info(label, 'passed', (stdout + '\n' + stderr).trim() || 'cargo check 通过', 'local')
  } catch (error) {
    if (error.code === 'ENOENT') return info(label, 'unavailable', '未检测到本机 cargo 工具链。')
    return info(label, 'failed', String(error.stderr || error.stdout || error.message), 'local')
  }
}

async function checkPython(workspace, pyFiles) {
  const label = 'Python 语法'
  const targets = pyFiles.slice(0, 30).map((f) => join(workspace, f))
  try {
    await runFile('python', ['-m', 'py_compile', ...targets], {
      cwd: workspace, timeout: 20_000, windowsHide: true,
    })
    return info(label, 'passed', `已检查 ${targets.length} 个 Python 文件`, 'local')
  } catch (error) {
    if (error.code === 'ENOENT') return info(label, 'unavailable', '未检测到本机 python 解释器。')
    return info(label, 'failed', String(error.stderr || error.stdout || error.message), 'local')
  }
}

async function checkGo(workspace) {
  const label = 'Go 检查 · go vet'
  try {
    await runFile('go', ['vet', './...'], { cwd: workspace, timeout: 60_000, windowsHide: true })
    return info(label, 'passed', 'go vet 通过', 'local')
  } catch (error) {
    if (error.code === 'ENOENT') return info(label, 'unavailable', '未检测到本机 go 工具链。')
    return info(label, 'failed', String(error.stderr || error.stdout || error.message), 'local')
  }
}

async function checkTypeScript(workspace) {
  const bin = join(workspace, 'node_modules', '.bin', process.platform === 'win32' ? 'tsc.cmd' : 'tsc')
  if (!await exists(bin)) return null
  const label = 'TypeScript 类型检查'
  try {
    await runFile(bin, ['--noEmit'], { cwd: workspace, timeout: 60_000, windowsHide: true })
    return info(label, 'passed', 'tsc --noEmit 通过', 'local')
  } catch (error) {
    return info(label, 'failed', String(error.stdout || error.stderr || error.message), 'local')
  }
}

async function testProject(workspace) {
  const label = '项目测试 · npm test'
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
    !/^DOCKER_(HOST|CONTEXT|TLS|TLS_VERIFY|CERT_PATH)$/i.test(key)))
  const docker = (args, timeout) => runFile('docker', args, { env, timeout, windowsHide: true, maxBuffer: 64 * 1024 })
  try {
    const context = await docker(['context', 'inspect', '--format', '{{.Endpoints.docker.Host}}'], 5000)
    if (!/^(unix:\/\/|npipe:\/\/\/\/\.\/pipe\/)/.test(context.stdout.trim())) {
      return info(label, 'unavailable', '需要本机 Docker 引擎。')
    }
    await docker(['image', 'inspect', image], 5000)
  } catch {
    return info(label, 'unavailable', `需要启动本机 Docker，并准备 ${image} 镜像。`)
  }
  const name = 'piazza-check-' + randomUUID()
  try {
    const { stdout, stderr } = await docker([
      'run', '--name', name, '--rm', '--pull', 'never', '--network', 'none', '--read-only',
      '--cap-drop', 'ALL', '--security-opt', 'no-new-privileges', '--memory', '768m', '--pids-limit', '128',
      '--user', '1000:1000', '--tmpfs', '/tmp:rw,nosuid,nodev,size=384m', '-e', 'HOME=/tmp',
      '--mount', `type=bind,source=${workspace},target=/source,readonly`,
      image, 'timeout', '90', 'sh', '-c', 'mkdir /tmp/project && cp -R /source/. /tmp/project/ && cd /tmp/project && npm test',
    ], 100_000)
    return info(label, 'passed', (stdout + '\n' + stderr).trim(), 'container')
  } catch (error) {
    return info(label, 'failed', String(error.stderr || error.stdout || error.message), 'container')
  } finally {
    await docker(['rm', '--force', name], 5000).catch(() => undefined)
  }
}

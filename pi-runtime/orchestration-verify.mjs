import { randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { basename, extname, join } from 'node:path'
import { runFile } from './orchestration-workspace.mjs'

const image = 'node:22-alpine'
const info = (label, status, detail = '') => ({ label, status, detail: detail.toWellFormed().slice(0, 1600) })

export async function checkChanges(workspace, files) {
  const checks = []
  const failures = []
  let checked = 0
  for (const file of files) {
    const format = extname(file).toLowerCase()
    const packageJson = ['package.json', 'package-lock.json'].includes(basename(file))
    if (!packageJson && !['.js', '.mjs', '.cjs'].includes(format)) continue
    try {
      const path = join(workspace, file)
      if (packageJson) JSON.parse(await readFile(path, 'utf8'))
      else await runFile(process.execPath, ['--check', path], { windowsHide: true, timeout: 10_000 })
      checked++
    } catch (error) {
      if (error.code === 'ENOENT' || String(error.stderr).includes('MODULE_NOT_FOUND')) continue
      failures.push(`${file}: ${error.stderr || error.message}`)
    }
  }
  if (failures.length || checked) {
    checks.push(info('文件语法', failures.length ? 'failed' : 'passed',
      failures.length ? failures.join('\n') : `已检查 ${checked} 个 JavaScript 或 npm 配置文件`))
  }
  const scripts = await readFile(join(workspace, 'package.json'), 'utf8')
    .then((value) => JSON.parse(value).scripts, () => null).catch(() => null)
  if (scripts?.test) checks.push(await testProject(workspace))
  else checks.push(info('项目测试', 'unavailable', '项目副本没有 npm test 脚本。'))
  return checks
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
    return info(label, 'passed', (stdout + '\n' + stderr).trim())
  } catch (error) {
    return info(label, 'failed', String(error.stderr || error.stdout || error.message))
  } finally {
    await docker(['rm', '--force', name], 5000).catch(() => undefined)
  }
}

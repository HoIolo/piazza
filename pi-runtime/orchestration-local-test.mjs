import { execFile, spawn } from 'node:child_process'
import { readFile, rm } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { prepareLocalTest } from './orchestration-workspace.mjs'

const npm = fileURLToPath(new URL('./lib/node_modules/npm/bin/npm-cli.js', import.meta.url))

export async function runLocalTest(request, signal) {
  const cwd = await prepareLocalTest(process.cwd(), process.env.PI_CODING_AGENT_DIR, request.taskId, request.attempt, request.hasPatch)
  try {
    const manifest = JSON.parse(await readFile(join(cwd, 'package.json'), 'utf8'))
    if (!manifest.scripts?.test) throw new Error('当前补丁没有 npm test 脚本。')
    signal.throwIfAborted()
    return await npmTest(cwd, signal)
  } finally {
    await rm(cwd, { recursive: true, force: true }).catch(() => undefined)
  }
}

function npmTest(cwd, signal) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env }
    delete env.PI_CODING_AGENT_DIR
    delete env.PIAZZA_DATA_DIR
    const child = spawn(process.execPath, [npm, 'test'], {
      cwd,
      env,
      windowsHide: true,
      detached: process.platform !== 'win32',
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    let reason = ''
    let output = ''
    const append = (chunk) => { output = (output + chunk).slice(-2400) }
    const stop = (message) => {
      reason = message
      if (child.pid) stopTree(child.pid)
    }
    const abort = () => stop('本机测试已取消。')
    const timer = setTimeout(() => stop('本机测试超过 5 分钟。'), 300_000)
    signal.addEventListener('abort', abort, { once: true })
    child.stdout.setEncoding('utf8').on('data', append)
    child.stderr.setEncoding('utf8').on('data', append)
    child.once('error', reject)
    child.once('close', (code) => {
      clearTimeout(timer)
      signal.removeEventListener('abort', abort)
      const detail = [reason, output.trim()].filter(Boolean).join('\n').toWellFormed().slice(0, 1600)
      resolve({ label: '项目测试 · npm test', status: code === 0 && !reason ? 'passed' : 'failed', detail })
    })
  })
}

function stopTree(pid) {
  if (process.platform === 'win32') {
    const taskkill = join(process.env.SystemRoot ?? 'C:/Windows', 'System32', 'taskkill.exe')
    execFile(taskkill, ['/pid', String(pid), '/t', '/f'], { windowsHide: true, timeout: 3500 }, () => {})
    return
  }
  try { process.kill(-pid, 'SIGKILL') } catch (error) {
    if (error.code !== 'ESRCH') throw error
  }
}

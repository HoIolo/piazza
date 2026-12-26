import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'

import {
  branchAwaitingExplicitSwarm,
  createSwarmExtension,
  createWorkerPathGuard,
  isVerifierPassReply,
} from './swarm.mjs'
import { SwarmKernel } from './swarm-kernel.mjs'
import {
  discardWorkingCopy,
  landWorkingCopy,
  measureWorkingCopy,
  openWorkingCopy,
  undoLanding,
  validatePathClaims,
} from './swarm-workspace.mjs'

function gitSync(cwd, args) {
  return execFileSync('git', ['-c', 'core.autocrlf=false', ...args], {
    cwd,
    encoding: 'utf8',
    windowsHide: true,
  })
}

test('SwarmKernel enforces echo-cut, 3-node cycle breaking, and peer question cap', () => {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-swarm-kernel-'))
  try {
    const events = []
    const kernel = new SwarmKernel({
      agentDir: dir,
      sessionId: 'sess-cycle',
      onChange: (v) => events.push(v),
    })

    kernel.ensureSwarm({ goal: '并发模块协作', workspace: 'copy' })
    kernel.addWorker({ name: 'a', kind: 'general', title: 'A', brief: '任务 A' })
    kernel.addWorker({ name: 'b', kind: 'general', title: 'B', brief: '任务 B' })
    kernel.addWorker({ name: 'c', kind: 'general', title: 'C', brief: '任务 C' })

    // Direct echo-cut (a triggered by b asking b back -> inform, no wake)
    const echo = kernel.postBoard({
      from: 'a',
      to: ['b'],
      intent: 'question',
      text: '反问回去',
      triggeredBy: 'b',
    })
    assert.equal(echo.post.intent, 'inform')
    assert.deepEqual(echo.wake, [])

    // 3-node cycle A -> B -> C -> A must break cleanly via callChain
    const cyclic = kernel.postBoard({
      from: 'c',
      to: ['a'],
      intent: 'question',
      text: '循环回问 A',
      triggeredBy: 'b',
      callChain: new Set(['a', 'b']),
    })
    assert.equal(cyclic.post.intent, 'inform')
    assert.deepEqual(cyclic.wake, [])
    assert.match(cyclic.downgradeNote, /死锁|循环/)

    // Peer question cap: 3 allowed, 4th downgraded
    for (let i = 0; i < 3; i++) {
      const q = kernel.postBoard({ from: 'a', to: ['b'], intent: 'question', text: `q${i}` })
      assert.equal(q.post.intent, 'question')
      assert.deepEqual(q.wake, ['b'])
    }
    const q4 = kernel.postBoard({ from: 'a', to: ['b'], intent: 'question', text: 'q4' })
    assert.equal(q4.post.intent, 'inform')
    assert.deepEqual(q4.wake, [])
    assert.ok(events.length > 0)
    kernel.dispose()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('SwarmKernel persists full working copies, undo snapshots, and counters across restart', async () => {
  const root = mkdtempSync(join(tmpdir(), 'piazza-swarm-restart-'))
  const repo = join(root, 'repo')
  const agentDir = join(root, 'agent')
  mkdirSync(repo, { recursive: true })
  mkdirSync(agentDir, { recursive: true })
  writeFileSync(join(repo, 'alpha.txt'), 'alpha-v1\n', 'utf8')
  writeFileSync(join(repo, 'beta.txt'), 'beta-v1\n', 'utf8')

  try {
    const k1 = new SwarmKernel({ agentDir, sessionId: 'sess-restart' })
    const state = k1.ensureSwarm({ goal: '重启恢复演练', workspace: 'copy' })
    const copyA = await openWorkingCopy(repo, agentDir, state.id, 'alpha')
    const copyB = await openWorkingCopy(repo, agentDir, state.id, 'beta')
    k1.addWorker({ name: 'alpha', kind: 'general', title: '改 alpha', brief: '改 alpha', workingCopy: copyA })
    k1.addWorker({ name: 'beta', kind: 'general', title: '改 beta', brief: '改 beta', workingCopy: copyB })
    k1.syncTasks([
      { action: 'add', title: '任务 1', worker: 'alpha' },
      { action: 'add', title: '任务 2', worker: 'beta' },
    ])

    // Alpha edits and lands BEFORE restart
    writeFileSync(join(copyA.workspace, 'alpha.txt'), 'alpha-v2\n', 'utf8')
    const mA = await measureWorkingCopy(copyA)
    k1.recordWorkerCopy('alpha', mA)
    const landA = await landWorkingCopy(repo, copyA, 'land-alpha-1')
    assert.equal(landA.status, 'landed')
    assert.equal(readFileSync(join(repo, 'alpha.txt'), 'utf8'), 'alpha-v2\n')
    k1.recordLanding({
      id: landA.landingId,
      worker: 'alpha',
      kind: 'landed',
      status: 'applied',
      files: landA.files,
      verified: 'verified',
      undo: landA.undo,
    })

    // Beta edits WITHOUT landing before restart
    writeFileSync(join(copyB.workspace, 'beta.txt'), 'beta-v2\n', 'utf8')
    const mB = await measureWorkingCopy(copyB)
    k1.recordWorkerCopy('beta', mB)
    k1.dispose()

    // Simulate full app restart with brand-new SwarmKernel
    const k2 = new SwarmKernel({ agentDir, sessionId: 'sess-restart' })
    assert.equal(k2.state.phase, 'paused')
    assert.equal(k2.state.tasks.length, 2)
    assert.equal(k2.getMember('beta')._copy?.workspace, copyB.workspace)
    assert.deepEqual(k2.getMember('beta').unlandedFiles, ['beta.txt'])
    assert.equal(k2.state.landings[0].canUndo, true)

    // Counters must continue cleanly (no NaN!)
    k2.syncTasks([{ action: 'add', title: '任务 3', worker: 'beta' }])
    assert.equal(k2.state.tasks[2].id, 3)
    const postAfter = k2.postBoard({ from: 'user', to: ['beta'], intent: 'inform', text: '继续' })
    assert.ok(Number.isInteger(postAfter.post.seq) && postAfter.post.seq >= 2)

    // Land Beta AFTER restart using rehydrated _copy!
    const landB = await landWorkingCopy(repo, k2.getMember('beta')._copy, 'land-beta-after-restart')
    assert.equal(landB.status, 'landed')
    assert.equal(readFileSync(join(repo, 'beta.txt'), 'utf8'), 'beta-v2\n')

    // Undo Alpha's pre-restart landing AFTER restart using rehydrated undoMap!
    const undoRes = await undoLanding(repo, k2.undoMap.get('land-alpha-1'))
    assert.equal(undoRes.ok, true)
    assert.equal(readFileSync(join(repo, 'alpha.txt'), 'utf8'), 'alpha-v1\n')
    k2.markLandingUndone('land-alpha-1')
    assert.equal(k2.state.landings[0].canUndo, false)
    k2.dispose()
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('createWorkerPathGuard blocks out-of-bounds write/edit and allows claimed paths', () => {
  const handlers = new Map()
  const fakePi = { on: (name, fn) => handlers.set(name, fn) }
  const root = join(tmpdir(), 'piazza-guard-root')
  createWorkerPathGuard(root, 'auth', ['src/auth', 'docs/auth.md'])(fakePi)
  const onToolCall = handlers.get('tool_call')
  assert.equal(typeof onToolCall, 'function')

  // Allowed write inside claimed directory & exact claimed file
  assert.equal(onToolCall({ toolName: 'write', input: { path: 'src/auth/jwt.rs' } }), undefined)
  assert.equal(onToolCall({ toolName: 'edit', input: { file_path: join(root, 'docs', 'auth.md') } }), undefined)
  // Read outside claimed paths is always allowed
  assert.equal(onToolCall({ toolName: 'read', input: { path: 'src/api/routes.rs' } }), undefined)

  // Out-of-bounds sibling file blocked
  const blocked = onToolCall({ toolName: 'edit', input: { path: 'src/api/routes.rs' } })
  assert.equal(blocked?.block, true)
  assert.match(blocked?.reason, /越界写入拦截/)

  // Path traversal and .git blocked
  const traversal = onToolCall({ toolName: 'write', input: { path: '../escape.txt' } })
  assert.equal(traversal?.block, true)
  const gitWrite = onToolCall({ toolName: 'write', input: { path: '.git/config' } })
  assert.equal(gitWrite?.block, true)

  // Overlapping claim validation
  const existing = new Map([['auth', ['src/auth']]])
  assert.equal(validatePathClaims(existing, 'api', ['src/auth/jwt.rs']).ok, false)
  assert.equal(validatePathClaims(existing, 'api', ['src/api']).ok, true)
})

test('Git worktree 3-way merge, conflict detection, binary undo, and clean worktree removal', async () => {
  const root = mkdtempSync(join(tmpdir(), 'piazza-swarm-git-'))
  const repo = join(root, 'repo')
  const agentDir = join(root, 'agent')
  mkdirSync(repo, { recursive: true })
  mkdirSync(agentDir, { recursive: true })
  gitSync(repo, ['init', '--quiet'])
  writeFileSync(join(repo, 'shared.txt'), 'line1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\n', 'utf8')
  writeFileSync(join(repo, 'icon.bin'), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x01, 0x02]))
  gitSync(repo, ['add', '.'])
  gitSync(repo, ['-c', 'user.name=Test', '-c', 'user.email=test@local', 'commit', '--quiet', '-m', 'init'])

  try {
    const copy1 = await openWorkingCopy(repo, agentDir, 'sw-git', 'w1')
    const copy2 = await openWorkingCopy(repo, agentDir, 'sw-git', 'w2')
    assert.equal(copy1.isWorktree, true)
    assert.equal(copy2.isWorktree, true)

    // w1 edits line 1 + binary file; w2 edits line 8 + new file
    writeFileSync(join(copy1.workspace, 'shared.txt'), 'LINE1_BY_W1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\n', 'utf8')
    writeFileSync(join(copy1.workspace, 'icon.bin'), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0xff, 0xfe]))
    writeFileSync(join(copy2.workspace, 'shared.txt'), 'line1\nline2\nline3\nline4\nline5\nline6\nline7\nLINE8_BY_W2\n', 'utf8')
    writeFileSync(join(copy2.workspace, 'new.txt'), 'from w2\n', 'utf8')

    // Land w1 then w2: 3-way merge merges non-overlapping edits cleanly!
    const l1 = await landWorkingCopy(repo, copy1, 'land-1')
    assert.equal(l1.status, 'landed')
    const l2 = await landWorkingCopy(repo, copy2, 'land-2')
    assert.equal(l2.status, 'landed')
    const merged = readFileSync(join(repo, 'shared.txt'), 'utf8')
    assert.match(merged, /LINE1_BY_W1/)
    assert.match(merged, /LINE8_BY_W2/)
    assert.deepEqual(readFileSync(join(repo, 'icon.bin')), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0xff, 0xfe]))

    // Add/Add conflict detection on same new file
    writeFileSync(join(copy1.workspace, 'new.txt'), 'conflicting from w1\n', 'utf8')
    const conflictRes = await landWorkingCopy(repo, copy1, 'land-conflict')
    assert.equal(conflictRes.status, 'conflicted')
    assert.deepEqual(conflictRes.conflicts, ['new.txt'])

    // Undo w1 restores exact binary bytes
    const undo1 = await undoLanding(repo, l1.undo)
    assert.equal(undo1.ok, true)
    assert.deepEqual(readFileSync(join(repo, 'icon.bin')), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x01, 0x02]))

    // Discarding worktrees leaves zero leaked worktree entries in git
    await discardWorkingCopy(copy1)
    await discardWorkingCopy(copy2)
    assert.equal(existsSync(copy1.workspace), false)
    const wtList = gitSync(repo, ['worktree', 'list', '--porcelain'])
    const wtCount = wtList.split('\n').filter((line) => line.startsWith('worktree ')).length
    assert.equal(wtCount, 1, `expected only main worktree remaining, got:\n${wtList}`)
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('Non-Git directory detects Modify/Modify conflicts safely', async () => {
  const root = mkdtempSync(join(tmpdir(), 'piazza-swarm-nongit-'))
  const proj = join(root, 'proj')
  const agentDir = join(root, 'agent')
  mkdirSync(proj, { recursive: true })
  mkdirSync(agentDir, { recursive: true })
  writeFileSync(join(proj, 'note.md'), 'original\n', 'utf8')

  try {
    const copy = await openWorkingCopy(proj, agentDir, 'sw-ng', 'editor')
    assert.equal(copy.isWorktree, false)
    writeFileSync(join(copy.workspace, 'note.md'), 'worker edit\n', 'utf8')
    // Meanwhile user modifies main directory directly
    writeFileSync(join(proj, 'note.md'), 'user manual edit\n', 'utf8')

    const res = await landWorkingCopy(proj, copy, 'land-ng-1')
    assert.equal(res.status, 'conflicted')
    assert.deepEqual(res.conflicts, ['note.md'])
    assert.equal(readFileSync(join(proj, 'note.md'), 'utf8'), 'user manual edit\n')
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})

test('isVerifierPassReply interprets structured VERDICT markers and fallback text', () => {
  assert.equal(isVerifierPassReply('全部 12 项测试通过。\nVERDICT: PASS'), true)
  assert.equal(isVerifierPassReply('尽管部分通过，但存在边界问题。\nVERDICT: FAIL'), false)
  assert.equal(isVerifierPassReply('发现严重缺陷：空指针未处理'), false)
})

test('Bundled worker.mjs serves swarm_action RPC over live stdio', async (t) => {
  const bundledWorker = join(process.cwd(), 'src-native', 'resources', 'pi-runtime', 'worker.mjs')
  if (!existsSync(bundledWorker)) {
    t.skip('bundled pi-runtime not prepared yet')
    return
  }
  const dir = mkdtempSync(join(tmpdir(), 'piazza-swarm-rpc-'))
  const child = spawn(process.execPath, [bundledWorker, '--no-session'], {
    cwd: dir,
    env: { ...process.env, PIAZZA_OCU_ENABLED: '0', PI_CODING_AGENT_DIR: join(dir, 'agent') },
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true,
  })
  try {
    const reply = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('worker.mjs RPC timeout')), 15_000)
      let buf = ''
      child.stdout.on('data', (chunk) => {
        buf += chunk.toString('utf8')
        let nl = buf.indexOf('\n')
        while (nl !== -1) {
          const line = buf.slice(0, nl).trim()
          buf = buf.slice(nl + 1)
          if (line.startsWith('{')) {
            try {
              const msg = JSON.parse(line)
              if (msg.type === 'response' && msg.id === 'e2e-swarm-1') {
                clearTimeout(timer)
                resolve(msg)
                return
              }
            } catch { /* ignore */ }
          }
          nl = buf.indexOf('\n')
        }
      })
      child.on('exit', (code) => {
        clearTimeout(timer)
        reject(new Error(`worker exited early with code ${code}`))
      })
      child.stdin.write(JSON.stringify({
        type: 'swarm_action',
        id: 'e2e-swarm-1',
        action: { kind: 'get_view' },
      }) + '\n')
    })
    assert.equal(reply.success, true)
    assert.equal(reply.command, 'swarm_action')
    assert.equal(reply.data.ok, true)
    assert.equal(reply.data.view, null)
  } finally {
    await new Promise((done) => {
      if (child.exitCode !== null) return done()
      child.once('exit', () => done())
      child.kill()
      setTimeout(done, 1500)
    })
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 80 })
  }
})

test('explicit /swarm preserves user prefix, overrides simple-task rule, and persists across continuations', () => {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-swarm-prompt-'))
  try {
    const handlers = new Map()
    const tools = new Map()
    let branchEntries = []
    const ext = createSwarmExtension({
      cwd: dir,
      agentDir: dir,
      settingsManager: null,
      sdk: import.meta.url,
      getSession: () => ({
        sessionManager: {
          getSessionId: () => 's-test',
          getBranch: () => branchEntries,
        },
      }),
      getModelRuntime: () => null,
    })
    ext({
      on(name, fn) { handlers.set(name, fn) },
      registerTool(def) { tools.set(def.name, def) },
    })

    // 1. `/swarm <task>` keeps original text intact (does not strip `/swarm`).
    const input = handlers.get('input')
    assert.equal(input({ text: '/swarm 创建一个 html 文件，不测试' }), undefined)

    // Bare `/swarm` still keeps the `/swarm` prefix visible.
    const bare = input({ text: '/swarm' })
    assert.equal(bare.action, 'transform')
    assert.match(bare.text, /^\/swarm\s+/)

    // 2. First turn receives high-priority directive overriding simple-task shortcut and honoring 不测试.
    const before = handlers.get('before_agent_start')
    const turn1 = before({
      messageType: 'user',
      prompt: '/swarm 创建一个 html 文件，不测试',
      systemPrompt: 'base',
    })
    assert.match(turn1.systemPrompt, /高于「简单任务直接作答」/)
    assert.match(turn1.systemPrompt, /跳过 `verifier`/)

    // 3. Continuation ("继续") after truncation (before swarm_spawn) still carries the directive.
    const turn2 = before({
      messageType: 'user',
      prompt: '继续',
      systemPrompt: 'base',
    })
    assert.match(turn2.systemPrompt, /当前用户已显式输入 `\/swarm`/)

    // 4. Even after session restart (in-memory state cleared), branch history restores awaiting state.
    handlers.get('session_start')()
    branchEntries = [
      { type: 'message', message: { role: 'user', content: [{ type: 'text', text: '/swarm 做个动画，不测试' }] } },
      { type: 'message', message: { role: 'assistant', content: [{ type: 'thinking', thinking: '...' }], stopReason: 'length' } },
    ]
    assert.equal(branchAwaitingExplicitSwarm({ sessionManager: { getBranch: () => branchEntries } }), true)
    const turnAfterWake = before({
      messageType: 'user',
      prompt: '继续吧',
      systemPrompt: 'base',
    })
    assert.match(turnAfterWake.systemPrompt, /当前用户已显式输入 `\/swarm`/)

    // 5. Once `swarm_spawn` has been called on the branch, continuation no longer re-triggers initial directive.
    branchEntries.push({
      type: 'message',
      message: { role: 'assistant', content: [{ type: 'toolCall', name: 'swarm_spawn', arguments: {} }] },
    })
    assert.equal(branchAwaitingExplicitSwarm({ sessionManager: { getBranch: () => branchEntries } }), false)

    // 6. A fresh non-continuation user prompt clears awaiting state.
    const unrelated = before({
      messageType: 'user',
      prompt: '帮我查一下当前目录',
      systemPrompt: 'base',
    })
    assert.doesNotMatch(unrelated.systemPrompt, /当前用户已显式输入 `\/swarm`/)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

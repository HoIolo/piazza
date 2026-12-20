import { getQuickJS } from 'quickjs-emscripten'

// The guest has no host bindings, file system, network, timers or module loader.
// Run each assertion in its own WASM runtime. Only the literal boolean true passes.
function drain(vm, promise) {
  if (vm.runtime.hasPendingJob()) {
    const jobs = vm.runtime.executePendingJobs(256)
    if (jobs.error) {
      jobs.error.dispose()
      return false
    }
  }
  const state = vm.getPromiseState(promise)
  if (state.type === 'pending') return false
  if (state.type === 'rejected') {
    state.error.dispose()
    return false
  }
  try { return !state.notAPromise && vm.eq(state.value, vm.true) }
  finally { if (!state.notAPromise) state.value.dispose() }
}

function evaluate(vm, text, test = false) {
  const result = vm.evalCode('"use strict";\n' + text, 'fixture.js', { type: 'global' })
  if (result.error) {
    result.error.dispose()
    return false
  }
  try { return !test || drain(vm, result.value) }
  finally { result.value.dispose() }
}

function attempt(engine, setup, source, test) {
  const vm = engine.newContext()
  const deadline = performance.now() + 120
  vm.runtime.setMemoryLimit(12 * 1024 * 1024)
  vm.runtime.setMaxStackSize(384 * 1024)
  vm.runtime.setInterruptHandler(() => performance.now() > deadline)
  try {
    if (!evaluate(vm, setup)) throw new Error('Invalid replay dependencies')
    if (!evaluate(vm, source)) return false
    return evaluate(vm, '(async () => (\n' + test + '\n))()', true)
  } finally {
    vm.dispose()
  }
}

export function normalizeAnswer(text) {
  return text.trim().replace(/^\x60{3}(?:js|javascript)?\s*([\s\S]*?)\x60{3}$/i, '$1').trim()
}

export async function grade(task, source) {
  const engine = await getQuickJS()
  const failedTests = []
  const code = normalizeAnswer(source)
  for (const [index, test] of task.tests.entries()) {
    if (!code || code.length > 16000 || !attempt(engine, task.setup ?? '', code, test)) {
      failedTests.push(index + 1)
    }
  }
  const total = task.tests.length
  return { total, passed: total - failedTests.length, success: total > 0 && failedTests.length === 0, failedTests }
}

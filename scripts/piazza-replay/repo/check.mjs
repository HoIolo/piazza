import { reproduce } from './sandbox.mjs'
for (const name of process.argv.slice(2)) {
  if (!/^fixtures-[a-z-]+$/.test(name)) throw Error('Expected fixture name')
  const fixtures = await import('./' + name + '.mjs')
  for (const task of Object.values(fixtures).flat()) {
    const { pre, post } = await reproduce(task)
    console.log(task.id, pre.passed, '->', post.passed, '/', post.total, 'old failures', pre.failedTests, 'new failures', post.failedTests)
    if (pre.success || !post.success) process.exitCode = 1
  }
}

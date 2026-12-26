// This entry point never opens the model registry, credentials or sessions.
// Inspection is local. Only an explicit connectivity test contacts OpenAI.
import { configurePiHttp, proxyPlan, takeSystemProxy } from './system-proxy.mjs'

const target = 'https://api.openai.com/v1/models'

async function check({ address, test }) {
  const snapshot = takeSystemProxy()
  const plan = proxyPlan(address, snapshot)
  if (plan.invalid) return { source: 'invalid' }
  const bypassed = plan.bypass?.(target)
  const route = { source: bypassed ? 'direct' : plan.source }
  if (plan.https && !bypassed) {
    const url = new URL(plan.https)
    route.address = url.protocol + '//' + url.host
  }
  if (!test) return route

  const sdk = import.meta.resolve('@earendil-works/pi-coding-agent')
  const http = await import(new URL('./core/http-dispatcher.js', sdk))
  const settings = {
    getGlobalSettings: () => ({ httpProxy: address }),
    getHttpIdleTimeoutMs: () => 8_000,
  }
  const started = performance.now()
  try {
    configurePiHttp(settings, http, undefined, snapshot)
    const response = await fetch(target, {
      redirect: 'manual', signal: AbortSignal.timeout(8_000),
    })
    route.status = response.status
    route.ms = Math.round(performance.now() - started)
    await response.body?.cancel()
  } catch (error) {
    const code = error.cause?.code
    route.failure = error.name === 'TimeoutError' || code === 'UND_ERR_CONNECT_TIMEOUT' ? 'timeout'
      : code === 'ECONNREFUSED' ? 'refused' : 'unreachable'
  }
  return route
}

try {
  process.stdin.setEncoding('utf8')
  let input = ''
  for await (const chunk of process.stdin) input += chunk
  const { address, test } = JSON.parse(input)
  process.stdout.write(JSON.stringify(await check({ address, test: test === true })))
} catch {
  // Never expose raw proxy URLs or response bodies in diagnostics.
  process.exitCode = 1
}

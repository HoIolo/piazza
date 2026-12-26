const MAX_BODY = 4 * 1024 * 1024
const MAX_MODELS = 4096

class ResponseError extends Error {}

// Only use credentials explicitly configured on this custom endpoint. Never
// inherit a built-in account or execute a shell command during discovery.
function bearer(value) {
  const raw = (value ?? '').trim()
  if (raw.startsWith('!')) throw new Error('自动拉取不执行密钥命令，可使用环境变量或手动填写模型 ID。')
  const ref = raw.match(/^\$(?:\{([A-Za-z_]\w*)\}|([A-Za-z_]\w*))$/u)
  const key = ref ? process.env[ref[1] ?? ref[2]]?.trim() : raw
  if (ref && !key) throw new Error('未找到 API Key 对应的环境变量。')
  if (raw.startsWith('$') && !ref) throw new Error('请检查 API Key 的环境变量格式。')
  if (key && /[\r\n]/u.test(key)) throw new Error('请检查 API Key 格式。')
  return key
}

export function modelUrls(baseUrl) {
  let url
  try { url = new URL(baseUrl.trim()) } catch { throw new Error('请先填写完整的接口地址。') }
  if (!['https:', 'http:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) {
    throw new Error('请使用不含凭据、查询参数和片段的 HTTP 或 HTTPS 接口地址。')
  }
  const endpoint = url.pathname.replace(/\/+$/u, '')
  if (/\/models$/iu.test(endpoint)) return [url.origin + endpoint]
  const path = endpoint.replace(/\/(?:chat\/completions|responses|completions)$/iu, '')
  const root = url.origin + path
  if (!path) return [root + '/v1/models', root + '/models']
  if (/\/v\d+(?:beta\d*)?$/iu.test(path)) return [root + '/models']
  return [root + '/models', root + '/v1/models']
}

async function readModels(response) {
  const limit = () => new ResponseError('接口返回的模型列表过大，请手动填写模型 ID。')
  if (Number(response.headers.get('content-length')) > MAX_BODY) {
    await response.body?.cancel()
    throw limit()
  }
  const chunks = []
  let size = 0
  for await (const chunk of response.body ?? []) {
    size += chunk.length
    if (size > MAX_BODY) throw limit()
    chunks.push(chunk)
  }
  try { return JSON.parse(Buffer.concat(chunks).toString('utf8')) }
  catch { throw new ResponseError('接口未返回 JSON，请检查 Base URL 是否指向 API。') }
}

const clean = (s) => typeof s === 'string' && s.length <= 512 && !/[\x00-\x1f\x7f]/u.test(s) ? s.trim() : ''
const tokens = (n) => Number.isSafeInteger(n) && n > 0 && n <= 100_000_000 ? n : undefined

export function publicModels(payload, lookup = () => undefined) {
  const items = Array.isArray(payload) ? payload : (payload?.data ?? payload?.models)
  if (!Array.isArray(items)) throw new Error('接口没有返回兼容的模型列表，请检查地址或手动填写模型 ID。')
  const result = new Map()
  for (const item of items) {
    const id = clean(typeof item === 'string' ? item : item?.id)
    if (!id || result.has(id)) continue
    if (result.size >= MAX_MODELS) throw new Error('模型数量超过上限，请手动填写模型 ID。')
    const known = lookup(id)
    // Never copy endpoint URLs, headers, arbitrary compatibility options or
    // secrets from either the API response or the SDK into models.json.
    const name = clean(item.name) || clean(item.display_name) || clean(known?.name)
    const input = item.input ?? item.architecture?.input_modalities ?? known?.input
    const model = {
      id, name: name && name !== id ? name : undefined,
      contextWindow: tokens(item.context_length) ?? tokens(item.contextWindow) ?? tokens(known?.contextWindow),
      maxTokens: tokens(item.max_output_tokens) ?? tokens(item.maxTokens) ?? tokens(known?.maxTokens),
      reasoning: typeof item.reasoning === 'boolean' ? item.reasoning : known?.reasoning,
      input: Array.isArray(input) ? (input.includes('image') ? ['text', 'image'] : ['text']) : undefined,
    }
    if (known?.reasoning && model.reasoning && known.thinkingLevelMap) model.thinkingLevelMap = known.thinkingLevelMap
    result.set(id, model)
  }
  if (!result.size) throw new Error('没有获取到模型，可检查密钥权限或手动填写模型 ID。')
  return [...result.values()]
}

export async function discoverModels({ baseUrl, apiKey, api }, signal, lookup) {
  if (!['openai-completions', 'openai-responses'].includes(api)) throw new Error('此协议请手动添加模型。')
  const urls = modelUrls(baseUrl)
  const key = bearer(apiKey)
  const headers = { accept: 'application/json' }
  if (key) headers.authorization = 'Bearer ' + key
  for (const url of urls) {
    let response
    try {
      response = await fetch(url, { headers, redirect: 'manual', signal })
    } catch {
      throw new Error(signal.aborted ? '拉取超时，请重试。' : '无法连接服务商，请检查接口地址或网络。')
    }
    if (response.ok) {
      const payload = await readModels(response).catch(error => {
        if (signal.aborted) throw new Error('拉取超时，请重试。')
        if (error instanceof ResponseError) throw error
        throw new Error('读取模型列表失败，请重试。')
      })
      return publicModels(payload, lookup)
    }
    await response.body?.cancel().catch(() => {})
    const code = response.status
    if (code === 401 || code === 403) throw new Error('无权访问模型列表，请检查 API Key 和账号权限。')
    if (code === 404 || code === 405) continue
    if (code >= 300 && code < 400) throw new Error('接口返回了重定向，请直接填写最终的 API 地址。')
    if (code === 429) throw new Error('请求过于频繁，请稍后重试。')
    throw new Error('拉取模型失败（HTTP ' + code + '），可手动填写模型 ID。')
  }
  throw new Error('未找到模型列表接口，请检查 Base URL 或手动填写模型 ID。')
}

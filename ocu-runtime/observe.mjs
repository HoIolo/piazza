// Window reads are opt-in for pixels unless the driver finds no usable controls.
export function payload(result) {
  try { return JSON.parse(result?.structuredJson ?? '{}') ?? {} } catch { return {} }
}

export function observation(args, mode = 'auto') {
  const rest = { ...args }
  delete rest.mode
  delete rest.screenshot_out_file
  delete rest.session
  delete rest.app
  const visual = mode === 'visual' && rest.include_screenshot !== false
  if (visual) rest.include_accessibility_tree ??= false
  const pixels = rest.include_screenshot ?? (rest.include_accessibility_tree === false)
  if (pixels) rest.max_image_dimension ??= 1280
  if (rest.include_accessibility_tree === false) delete rest.since
  return { ...rest, include_screenshot: pixels }
}

function noControls(state) {
  if (state.truncated || state.since_status === 'diff') return false
  if (state.element_count === 0) return true
  if (!state.tree_markdown) return false
  let titleIndent
  for (const line of state.tree_markdown.split('\n')) {
    const row = /^(\s*)- (?:\[\d+\] )?(\w+)/.exec(line)
    if (!row) continue
    const [, indent, role] = row
    if (indent.length > titleIndent) continue
    titleIndent = undefined
    if (role === 'TitleBar') titleIndent = indent.length
    else if (!/^(Pane|Window)$/i.test(role)) return false
  }
  return true
}

const appName = name => name?.toLowerCase().replace(/\.exe$/, '')

export function reader(call) {
  const visualWindows = new Set()
  function modeFor(args) {
    if (args.query || args.since || args.include_accessibility_tree === true) return 'ui'
    if (args.mode && args.mode !== 'auto') return args.mode
    return visualWindows.has(`${args.pid}:${args.window_id}`) ? 'visual' : 'auto'
  }

  async function read(args, signal) {
    let target = args
    if (!args.window_id || !args.pid) {
      if (!args.app && !args.pid && !args.window_id) throw Error('Supply app or pid and window_id')
      const list = await call('list_windows', { app: args.app, pid: args.pid }, { signal })
      if (list.isError) return list
      const matches = (payload(list).windows ?? []).filter(w =>
        (!args.app || appName(w.app_name) === appName(args.app)) &&
        (!args.window_id || w.window_id === args.window_id) && (!args.pid || w.pid === args.pid))
      if (matches.length !== 1) {
        return { ...list, text: 'Select one window by pid and window_id.\n' + list.text, isError: true }
      }
      target = { ...args, pid: matches[0].pid, window_id: matches[0].window_id }
    }
    const key = `${target.pid}:${target.window_id}`
    const mode = modeFor(target)
    const opts = observation(target, mode)
    let result = await call('get_window_state', opts, { signal })
    if (result.isError) return result
    const fallback = mode === 'auto' && target.include_screenshot === undefined &&
      !opts.include_screenshot && noControls(payload(result))
    if (fallback) {
      result = await call('get_window_state', observation(target, 'visual'), { signal })
    }
    if (!result.isError && result.images.length && (fallback || opts.include_accessibility_tree === false)) {
      if (visualWindows.size >= 128) visualWindows.delete(visualWindows.values().next().value)
      visualWindows.add(key)
      result.text = `pid=${target.pid} window_id=${target.window_id} mode=visual\n${result.text || ''}`.trim()
    } else if (mode === 'ui') visualWindows.delete(key)
    return result
  }
  return { read, modeFor }
}

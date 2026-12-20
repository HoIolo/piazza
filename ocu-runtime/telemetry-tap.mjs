// Piazza owns the preview and virtual cursor. Never forward typed text or script source.
import net from 'node:net'
import { payload } from './observe.mjs'

const port = Number(process.env.PIAZZA_OCU_EVENT_PORT || 0)
const token = process.env.PIAZZA_OCU_EVENT_TOKEN
const windows = new Map()
let socket

function emit(payload) {
  if (!port || !token) return
  if (!socket || socket.destroyed) {
    socket = net.createConnection({ host: '127.0.0.1', port })
    socket.on('error', () => {})
    socket.unref()
  }
  socket.write(JSON.stringify({ token, ts: Date.now(), ...payload }) + '\n')
}

const labels = {
  launch_app: '正在打开应用', get_window_state: '正在观察界面', verify_state: '正在验证界面',
  invoke_menu: '正在操作菜单', wait_for: '正在等待界面', expect: '正在验证界面',
  zoom: '正在查看局部', run_steps: '正在执行操作', run_script: '正在执行桌面脚本',
  click: '正在点击', double_click: '正在双击', right_click: '正在右键点击',
  drag: '正在拖拽', type_text: '正在输入文本', set_value: '正在填写内容',
  press_key: '正在按键', hotkey: '正在按快捷键', scroll: '正在滚动', move_cursor: '正在移动光标',
}

function remember(data) {
  const state = data.observation?.state ?? data
  const items = Array.isArray(state.windows) ? state.windows : [state]
  for (const item of items) {
    const id = item?.window_id
    if (!id || !item.app_name) continue
    const prev = windows.get(id)
    const next = { name: item.app_name, pid: item.pid }
    if (item.screenshot_width && item.screenshot_height && item.window_bounds) {
      next.scaleX = item.window_bounds.width / item.screenshot_width
      next.scaleY = item.window_bounds.height / item.screenshot_height
    } else if (prev?.pid === item.pid && item.bounds) {
      Object.assign(next, { scaleX: prev.scaleX, scaleY: prev.scaleY })
    }
    if (windows.size >= 128) windows.delete(windows.keys().next().value)
    windows.set(id, next)
  }
}

function point(item, window) {
  const x = item.x ?? item.from_x
  const y = item.y ?? item.from_y
  if (!Number.isFinite(x) || !Number.isFinite(y) || item.from_zoom) return
  const desktop = item.scope === 'desktop'
  const sx = desktop ? 1 : window?.scaleX ?? 1
  const sy = desktop ? 1 : window?.scaleY ?? 1
  return {
    x: x * sx, y: y * sy, space: desktop ? 'screen' : 'window',
    ...(Number.isFinite(item.to_x) && Number.isFinite(item.to_y)
      ? { toX: item.to_x * sx, toY: item.to_y * sy } : {}),
  }
}

function target(tool, args, meta) {
  const first = args.steps?.[0]
  const action = first?.tool ?? (first?.wait_for ? 'wait_for' : first?.expect ? 'expect' : tool)
  const item = first?.args ?? first ?? args
  const id = item.window_id ?? meta.window_id ?? args.window_id
  const windowId = Number.isSafeInteger(id) && id > 0 ? id : undefined
  const window = windows.get(windowId)
  const appName = window?.name || item.app || args.app ||
    (tool === 'launch_app' && args.name) || (windowId && `Window ${windowId}`)
  if (!appName || !labels[tool]) return
  const coords = point(item, window)
  const globalControl = (item.delivery_mode ?? args.delivery_mode) === 'foreground'
  const prefix = meta.total > 1 ? `${meta.index}/${meta.total} · ` : ''
  const label = prefix + (labels[action] ?? labels[tool])
  return { tool, appName, windowId, label, coords, globalControl, driverCursor: meta.driverCursor }
}

// Windows UIA reports the resolved screen point after an element invocation.
// Send only its coordinates, never the element label or driver message.
function resolvedPoint(info, step) {
  if (info.coords || !step?.ok || !['click', 'double_click', 'right_click'].includes(step.tool)) return
  const match = /\bscreen \((-?\d+),\s*(-?\d+)\)/.exec(step.message)
  if (match) return { space: 'screen', x: Number(match[1]), y: Number(match[2]) }
}

export function watch(tool, args, meta = {}) {
  const info = target(tool, args, meta)
  if (info) emit({ event: 'action_start', ...info })
  return result => {
    if (!port) return
    const data = payload(result)
    remember(data)
    if (!info) return
    const step = data.steps?.[0]
    const windowId = step?.target?.window?.window_id ?? data.window_id ?? info.windowId
    const ok = Boolean(result && !result.isError && step?.ok !== false)
    const image = result?.images?.[0]
    const screenshot = image?.mimeType === 'image/png'
      ? { data: image.dataBase64, mimeType: image.mimeType } : undefined
    emit({
      event: 'action_end', ...info, windowId, ok, screenshot,
      resolvedCoords: resolvedPoint(info, step), label: ok ? info.label : info.label + '失败',
    })
  }
}

export function disconnect() {
  emit({ event: 'mcp_exit' })
  socket?.end()
}

// Only expose the desktop tools supported by this driver build.
const descriptions = {
  list_apps: 'List running apps. Skip if the target is known.',
  list_windows: 'Locate windows when the target is ambiguous. Reuse known pid and window_id.',
  launch_app: 'Launch a requested application.',
  get_window_state: 'Read by app name or pid + window_id. Returns text by default, one screenshot for empty controls or mode=visual. Use since:"latest" for changes. Each read replaces old element tokens.',
  run_steps: 'Default desktop action. Batch known steps with one pid+window_id or app. E.g. [{tool:"click",args:{role:"button",name:"Search"}},{tool:"type_text",args:{text:"..."}}]. Use wait_for and expect, not sleeps. Stop on failure. A final observation is included unless the final step already checks the result. For games use mode=visual and current window screenshot coordinates. Only take foreground with permission.',
  verify_state: 'Wait for a condition when no action is needed. Otherwise use expect within run_steps.',
  zoom: 'Inspect a small area in the latest window screenshot.',
  invoke_menu: 'Invoke an exact application menu path in one call. Ambiguous or missing items fail.',
  run_script: null,
}

const mode = {
  type: 'string', enum: ['auto', 'ui', 'visual'],
  description: 'auto: remember visual windows. ui: controls and diffs. visual: one screenshot, skip UI tree.',
}

function configureRead(schema) {
  const props = schema.properties
  schema.required = schema.required?.filter(k => !['pid', 'window_id'].includes(k))
  props.app = { type: 'string', description: 'Exact app name when only one window matches.' }
  props.mode = mode
  const hints = {
    query: 'Case-insensitive text filter; use a|b for either.',
    since: 'Prior snapshot ID or latest for a diff.',
    include_screenshot: 'Explicit false enforces text only. True adds an image.',
    max_image_dimension: 'Screenshot long edge in pixels. Default 1280.',
    timeout_ms: 'Accessibility walk budget in milliseconds.',
  }
  for (const [key, description] of Object.entries(hints)) {
    if (props[key]) props[key].description = description
  }
  if (props.include_screenshot) delete props.include_screenshot.default
}

function configureScript(props) {
  props.window_id = { type: 'integer', description: 'Window for live preview. Select it in the script too.' }
  props.state_key = {
    type: 'string', description: 'Optional session slot. Read prior JSON via piazzaState (initial null); return the new value, up to 16 KiB. No secrets.',
  }
  props.reset_state = { type: 'boolean', description: 'Clear all session slots before running.' }
}

export async function catalog(driver) {
  const { tools } = JSON.parse(await driver.listToolsJson())
  return tools.filter(t => Object.hasOwn(descriptions, t.name)).map(tool => {
    const { name, inputSchema, annotations } = tool
    const props = inputSchema.properties
    delete props.session
    delete props.screenshot_out_file
    delete props.max_dimension
    inputSchema.required = inputSchema.required?.filter(k => k !== 'session')
    if (name === 'get_window_state') configureRead(inputSchema)
    if (name === 'run_steps') {
      props.mode = mode
      props.skip_observation = { type: 'boolean', description: 'Skip the automatic final read.' }
      props.observe.description = 'One final get_window_state. Use {} for changes or {include_screenshot:true} for pixels.'
      props.steps.items.properties.args.description = 'Click: element_token, role/name or x,y; click action:"expand" for a dropdown. type_text: text. press_key: key. hotkey: keys. scroll: direction,amount. drag: from_x,from_y,to_x,to_y. set_value: value.'
    }
    if (name === 'run_script') configureScript(props)
    const description = descriptions[name] ?? tool.description
      .replace(/ Batching rules: .*$/, '')
      .replace('and a per-call log', 'and diagnostics for failed calls')
    return { name, inputSchema, annotations, description }
  })
}

export function toolResult(result) {
  const content = []
  if (result.text) content.push({ type: 'text', text: result.text })
  for (const image of result.images) {
    if (!content.some(item => item.data === image.dataBase64)) {
      content.push({ type: 'image', data: image.dataBase64, mimeType: image.mimeType })
    }
  }
  if (!content.length) content.push({ type: 'text', text: result.errorCode ?? result.structuredJson ?? 'OK' })
  return { content, isError: result.isError }
}

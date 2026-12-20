// Compare actual text, never substitute a cached file. Keep Pi's original
// continuation footer and structured results for downstream tools.
function eligible(input, content, details) {
  if (content?.length !== 1 || content[0]?.type !== 'text') return
  if (typeof input?.path !== 'string' || input.path.length > 2048) return
  return !details?.truncation?.firstLineExceedsLimit
}

function windowOf({ input, content, details }) {
  if (!eligible(input, content, details)) return
  const raw = content[0].text
  if (typeof raw !== 'string' || raw.length < 800 || raw.length > 60000) return
  const start = input.offset ?? 1
  if (!Number.isSafeInteger(start) || start < 1) return
  const text = raw.replace(/\n\n\[(?:\d+ more lines in file|Showing lines [^\]\n]+)\. Use offset=\d+ to continue\.\]$/, '')
  const lines = text.split('\n')
  if (lines.length > 2001) return
  return { start, end: start + lines.length, lines, footer: raw.slice(text.length) }
}

function sameBatch(first, now) {
  if (!first || first.start !== now.start || first.end !== now.end || first.footer !== now.footer) return
  if (!now.lines.every((line, index) => line === first.lines[index])) return
  return '[与本批同一文件第 ' + now.start + '–' + (now.end - 1) + ' 行的读取结果相同]' + now.footer
}

function compact(before, now) {
  if (!before || now.start < before.start || now.end <= before.end) return
  const overlap = before.end - now.start
  if (overlap < 12) return
  for (let i = 0; i < overlap; i++) {
    if (now.lines[i] !== before.lines[now.start - before.start + i]) return
  }
  // Keep the last three matching lines as context for the new block.
  const skip = overlap - 3
  if (now.lines.slice(0, skip).join('\n').length < 800) return
  const at = now.start + skip
  const note = '[第 ' + now.start + '–' + (at - 1) + ' 行与上一批同文件一致，以下从第 ' + at + ' 行开始]\n'
  return { text: note + now.lines.slice(skip).join('\n') + now.footer, skip }
}

// Only the previous read-only turn is eligible. Exact rereads and narrower
// selections are intentional. Do not hide them or force a third tool call.
export function readWindows() {
  let previous = new Map(), current = new Map()
  return {
    advance() {
      previous = current
      current = new Map()
    },
    observe(event) {
      const now = windowOf(event)
      if (!now) return
      const path = event.input.path
      const duplicate = sameBatch(current.get(path), now)
      if (duplicate) return { content: [{ type: 'text', text: duplicate }], structuredContent: event.structuredContent }
      const match = compact(previous.get(path), now)
      if (match) {
        now.lines = now.lines.slice(match.skip)
        now.start += match.skip
      }
      if (current.size < 8) current.set(path, now)
      if (match) return { content: [{ type: 'text', text: match.text }], structuredContent: event.structuredContent }
    },
  }
}

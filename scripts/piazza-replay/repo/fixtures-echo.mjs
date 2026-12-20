// Exercise the original event reducer and the actual JSX for a user message.
// Only the leaf components, hooks and JSX element factory are substitutes.
const setup = String.raw`
  const jsx = (type, props) => ({ type, props })
  mock('react/jsx-runtime', { jsx, jsxs:jsx, Fragment:'fragment' })
  mock('react', { useState:v => [v, () => {}], useMemo:f => f(), useCallback:f => f })
  mock('lucide-react', {})
  mock('src/shared/components/ImagePreview', { MessageImages:'images' })
  mock('src/shared/components/MessageFiles', { MessageFiles:'files' })
  mock('src/store/chat', { useChatActions:() => ({}) })
  mock('src/features/chat/components/UserEditForm', {})
  mock('src/shared/utils/format', { formatTimestamp:String })
  mock('src/rpc/types', { isDialogRequest:() => false })
  const { UserMessage } = requireFile('src/features/chat/components/UserMessage.tsx')
  const { reduceEvent } = requireFile('src/store/chat/reducer.ts')
  const { emptySnapshot } = requireFile('src/store/chat/types.ts')
  const hint = '[Image: original 2048x1152, displayed at 1280x720. Multiply coordinates by 1.6 to map to original image.]'
  const image = { type:'image', mimeType:'image/png', data:'abc' }
  const text = value => ({ type:'text', text:value })
  const user = content => ({ role:'user', content, timestamp:20 })
  const echo = content => ({ ...user(content), timestamp:10, local:true, localId:'abc' })
  function commit(messages, message) {
    return reduceEvent({ ...emptySnapshot(), messages }, { type:'message_end', message }).messages
  }
  function render(message) {
    const result = { text:'', files:[], images:[] }
    function visit(node) {
      if (Array.isArray(node)) return node.forEach(visit)
      if (typeof node === 'string') { result.text += node; return }
      if (node?.type === 'images') result.images.push(...node.props.images)
      if (node?.type === 'files') result.files.push(...node.props.files)
      if (node?.props) visit(node.props.children)
    }
    visit(UserMessage({ message }))
    return result
  }
`

const check = body => '(() => {' + body + '})()'
const echo = {
  id: 'chat-attachment', commit: 'c11ba77', title: '图片和模板提问重复且显示坐标说明',
  issue: '发一张大图再附一句提问，聊天里会冒出两个气泡，底下还多出一行像 ' +
    '[Image: original 1920x1080, displayed at 960x540. Multiply coordinates by 2 to map to original image.] ' +
    '的英文。用斜杠模板提问也有双气泡。希望同一次提问只显示一次，保留正常的正文和附件，把这行内部提示藏起来。',
  setup,
  tests: [
    check(`
      const messages = commit([echo([text('这是什么'), image])], user([text('这是什么'), image, text(hint)]))
      if (messages.length !== 1 || messages[0].local) return false
      const row = render(messages[0])
      return row.text === '这是什么' && row.images.length === 1 && row.images[0].data === 'abc'
    `),
    check(`
      const messages = commit([echo('/review')], user('请审查本次修改'))
      return messages.length === 1 && !messages[0].local && render(messages[0]).text === '请审查本次修改'
    `),
    check(`
      const previous = user('重复问题')
      const messages = commit([previous, echo('重复问题')], user('重复问题'))
      return messages.length === 2 && messages.every(item => !item.local && render(item).text === '重复问题')
    `),
    check(String.raw`
      const row = render(user('[log.txt]\n正常文件\n[/log.txt]\n\n请检查\n\n'+hint))
      return row.text === '请检查' && row.files.length === 1 && row.files[0].content === '正常文件'
    `),
    check(`
      const row = render(user([image, text(hint), image, text(hint)]))
      return row.images.length === 2 && !row.text
    `),
    check(`
      const body = '这是我复制的原文 ' + hint
      return render(user(body)).text === body
    `),
    "render(user('[Image: my-vacation.png]')).text === '[Image: my-vacation.png]'",
    check(`
      const messages = commit([echo('仍在等待')], { role:'assistant', content:[], timestamp:21 })
      return messages.length === 2 && messages[0].local && messages[1].role === 'assistant'
    `),
    check(`
      const messages = commit([echo('先发送'), echo('后发送')], user('先发送的模板正文'))
      return messages.length === 2 && messages.some(m => m.local && m.content === '后发送')
        && messages.some(m => !m.local && m.content === '先发送的模板正文')
    `),
  ],
}

export const echoBugs = [echo]

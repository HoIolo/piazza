function change(initial, next, setup, check) {
  return `(async () => {
    const render = () => {
      cursor = 0
      const hook = useProjectTrust()
      mounted = true
      return hook
    }
    const settle = async () => { for (let i = 0; i < 24; ++i) await Promise.resolve() }
    saved.defaultProjectTrust = '${initial}'
    render()
    await settle()
    const start = render()
    if (start.level !== '${initial}') return false
    ${setup}
    start.change('${next}')
    const saving = render().saving
    await settle()
    const end = render()
    return (saving || '${initial}' === '${next}') && !end.saving && (${check})
  })()`
}

export const trust = {
  id: 'project-trust',
  commit: 'ac5a2b4',
  file: 'src/shared/hooks/useProjectTrust.ts',
  title: '项目信任档位未生效',
  issue: '项目信任切换后界面显示新档位，但当前会话仍使用旧设置。进程只在启动时读取设置。' +
    '完成保存后让档位变更对当前会话生效。重复选择相同档位、读写失败均不要重连。' +
    '保留现有 hook 接口、加载已保存的档位、保存中状态和其他设置的最新值。支持 ask、always、never。',
  before: ['useProjectTrust'],
  after: ['useProjectTrust'],
  setup: `
    const values = []
    let mounted = false, cursor = 0
    function useState(initial) {
      const i = cursor++
      if (!(i in values)) values[i] = initial
      return [values[i], value => { values[i] = typeof value === 'function' ? value(values[i]) : value }]
    }
    function useEffect(fn) { if (!mounted) fn() }
    function useCallback(fn, deps) {
      const i = cursor++
      const old = values[i]
      if (!deps || !old || deps.some((v,k) => v !== old.deps[k])) values[i] = { fn, deps }
      return values[i].fn
    }
    let saved = { theme:'light' }, fault
    const events = []
    async function readAppSettings() {
      if (fault === 'read') throw new Error('read failed')
      return { ...saved }
    }
    async function writeAppSettings(settings) {
      await Promise.resolve()
      if (fault === 'write') throw new Error('write failed')
      saved = { ...settings }
      events.push('saved')
    }
    const useAppStore = { getState: () => ({ reconnectSession: () => events.push('reconnect') }) }
  `,
  tests: [
    change('ask', 'always', '', "end.level === 'always' && saved.defaultProjectTrust === 'always' && String(events) === 'saved,reconnect'"),
    change('never', 'ask', '', "String(events) === 'saved,reconnect' && saved.defaultProjectTrust === 'ask'"),
    change('always', 'always', '', "!events.includes('reconnect')"),
    change('ask', 'never', "fault = 'write'", "events.length === 0 && saved.defaultProjectTrust === 'ask'"),
    change('never', 'always', "fault = 'read'", "events.length === 0 && saved.defaultProjectTrust === 'never'"),
    change('ask', 'never', "saved.theme = 'dark'", "saved.theme === 'dark' && saved.defaultProjectTrust === 'never'"),
  ],
}

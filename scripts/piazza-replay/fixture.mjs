import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { recallKey } from '../../pi-runtime/evolution-eval.mjs'

export const repo = fileURLToPath(new URL('../../', import.meta.url))
export function git(...args) {
  return execFileSync('git', args, { cwd: repo, encoding: 'utf8', windowsHide: true, maxBuffer: 4_194_304 })
}

const cache = new Map()
function declaration(ref, file, name) {
  if (!/^src\/[\w./-]+\.tsx?$/.test(file)) throw new Error('Unexpected source path')
  const key = ref + ':' + file
  if (!cache.has(key)) {
    const source = git('show', key)
    cache.set(key, ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true))
  }
  const ast = cache.get(key)
  const node = ast.statements.find(s => {
    if (ts.isFunctionDeclaration(s)) return s.name?.text === name
    return ts.isVariableStatement(s) && s.declarationList.declarations.some(d => d.name.getText() === name)
  })
  if (!node) throw new Error('Missing declaration ' + name + ' in ' + key)
  return node.getText(ast).replace(/^export\s+(?:default\s+)?/, '')
}

function extract(ref, file, selectors) {
  const code = selectors.map(sel => typeof sel === 'string' ?
    declaration(ref, file, sel) : declaration(ref, sel.file, sel.name)).join('\n')
  const result = ts.transpileModule(code, {
    fileName: 'source.tsx', reportDiagnostics: true,
    compilerOptions: { target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.React, removeComments: true },
  })
  if (result.diagnostics.length) throw new Error('Could not extract ' + ref + ':' + file)
  return result.outputText.trim()
}

export function materialize(task) {
  if (!/^[a-f0-9]{7,40}$/.test(task.commit)) throw new Error('Expected a Git commit')
  const [revision, parent] = git('show', '-s', '--format=%H %P', task.commit).trim().split(' ')
  const broken = extract(parent, task.file, task.before)
  const fixed = extract(revision, task.file, task.after)
  if (broken === fixed) throw new Error('Unchanged function in ' + task.id)
  return { ...task, revision, parent, broken, fixed, testHash: recallKey([task.setup, task.tests]) }
}

import ts from 'typescript'
import { grade } from '../judge.mjs'
import { snapshot } from './snapshot.mjs'

// This function is serialized and executed only inside the isolated QuickJS guest.
function modules(sources) {
  const mocks = new Map(), cached = new Map()
  function resolve(name, parent) {
    if (!name.startsWith('.')) return name.replace(/^@\//, 'src/')
    const stack = parent.split('/').slice(0, -1)
    for (const part of name.split('/')) {
      if (part === '..') stack.pop()
      else if (part !== '.') stack.push(part)
    }
    return stack.join('/')
  }
  function load(request, parent = '') {
    const path = resolve(request, parent)
    const names = [path, path + '.ts', path + '.tsx', path + '/index.ts', path + '/index.tsx']
    const name = names.find(n => Object.hasOwn(sources, n)) || path
    for (const key of [path, name, name.replace(/\.tsx?$/, '')]) {
      if (mocks.has(key)) return mocks.get(key)
    }
    if (name.endsWith('.css')) return new Proxy({}, { get: (_, k) => k === 'default' ? {} : String(k) })
    if (!Object.hasOwn(sources, name)) throw Error('Missing ' + name)
    if (cached.has(name)) return cached.get(name).exports
    const mod = { exports: {} }
    cached.set(name, mod)
    const fn = new Function('module', 'exports', 'require', sources[name])
    fn(mod, mod.exports, spec => load(spec, name))
    return mod.exports
  }
  globalThis.mock = (name, value) => mocks.set(resolve(name, ''), value)
  globalThis.requireFile = name => load(name)
}

const compiled = new Map()
function compile(name, text) {
  const key = name + '\0' + text
  if (compiled.has(key)) return compiled.get(key)
  const result = ts.transpileModule(text, {
    fileName: name, reportDiagnostics: true,
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS,
      jsx: ts.JsxEmit.ReactJSX, esModuleInterop: true, removeComments: true },
  })
  if (result.diagnostics.length) throw Error('Syntax error in ' + name)
  compiled.set(key, result.outputText)
  return result.outputText
}

export function compiledFiles(files) {
  const sources = {}
  for (const [name, text] of files) {
    if (name.endsWith('.css') || name.endsWith('.d.ts')) continue
    sources[name] = compile(name, text)
  }
  return sources
}

export async function judge(task, files) {
  const setup = '(' + modules.toString() + ')(' + JSON.stringify(compiledFiles(files)) + ')'
  return grade({ setup, tests: task.tests }, task.setup)
}

export async function reproduce(task) {
  const before = snapshot(task.commit + '^')
  const after = snapshot(task.commit)
  const pre = await judge(task, before.files)
  const post = await judge(task, after.files)
  return { before, after, pre, post }
}

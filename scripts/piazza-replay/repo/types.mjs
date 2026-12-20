import { createHash } from 'node:crypto'
import { lstatSync, readFileSync, readdirSync } from 'node:fs'
import { join, posix } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parentPort, workerData, Worker } from 'node:worker_threads'
import ts from 'typescript'

const base = '/piazza'
const vendor = base + '/node_modules'
const options = {
  target: ts.ScriptTarget.ES2022, lib: ['lib.es2022.d.ts', 'lib.dom.d.ts', 'lib.dom.iterable.d.ts'],
  module: ts.ModuleKind.ESNext, moduleResolution: ts.ModuleResolutionKind.Bundler,
  moduleDetection: ts.ModuleDetectionKind.Force, isolatedModules: true, jsx: ts.JsxEmit.ReactJSX,
  allowImportingTsExtensions: true, useDefineForClassFields: true, noEmit: true, skipLibCheck: true,
  strict: true, noUnusedLocals: true, noUnusedParameters: true, noFallthroughCasesInSwitch: true,
  noUncheckedSideEffectImports: true, baseUrl: base, paths: { '@/*': ['src/*'] },
  types: ['vite/client', 'node', 'react', 'react-dom'],
}

// Freeze the available declarations before parsing any submitted code. Even
// absolute imports and /// references can never trigger host filesystem I/O.
function declarations() {
  const root = fileURLToPath(new URL('../../../node_modules', import.meta.url))
  if (lstatSync(root).isSymbolicLink()) throw Error('Unexpected package link')
  const entries = new Map()
  function visit(disk, virtual) {
    for (const entry of readdirSync(disk, { withFileTypes: true })) {
      const name = entry.name
      if (name.startsWith('.') || entry.isSymbolicLink()) continue
      const path = join(disk, name)
      const key = virtual + '/' + name
      if (entry.isDirectory()) visit(path, key)
      else if (entry.isFile() && /^(?:package\.json|.+\.d\.[cm]?ts)$/.test(name)) {
        entries.set(key, readFileSync(path, 'utf8'))
      }
    }
  }
  visit(root, vendor)
  return entries
}

const absolute = name => posix.resolve(base, name)
let previous, dependencies
const nodes = new Map()
let revision = 0

function compilerHost(files) {
  const readFile = name => files.get(absolute(name))
  return {
    readFile, fileExists: name => files.has(absolute(name)),
    getSourceFile(name, language, _, fresh) {
      const text = readFile(name)
      if (text === undefined) return
      const cached = nodes.get(name)
      if (!fresh && cached?.text === text) return cached
      const source = ts.createSourceFile(name, text, language, true)
      source.version = String(++revision)
      nodes.set(name, source)
      return source
    },
    writeFile() { throw Error('Type checking only') },
    getCurrentDirectory: () => base,
    getDefaultLibFileName: () => vendor + '/typescript/lib/lib.d.ts',
    getCanonicalFileName: name => name, useCaseSensitiveFileNames: () => true, getNewLine: () => '\n',
  }
}

const results = new Map()
function inspect(input) {
  const hash = createHash('sha256')
  const files = new Map(dependencies ??= declarations())
  const roots = []
  for (const [path, body] of input) {
    if (!/^src\/(?:[\w.-]+\/)*[\w.-]+\.tsx?$/.test(path) || path.split('/').includes('..')) continue
    const name = absolute(path)
    hash.update(JSON.stringify([name, body]))
    files.set(name, body)
    roots.push(name)
  }
  const key = hash.digest('hex')
  if (results.has(key)) return results.get(key)
  for (const path of nodes.keys()) if (!files.has(absolute(path))) nodes.delete(path)
  const host = compilerHost(files)
  previous = ts.createSemanticDiagnosticsBuilderProgram(roots, options, host, previous)
  const all = [...previous.getSyntacticDiagnostics(), ...previous.getSemanticDiagnostics()]
  const issues = all.map(({ file, code, messageText, start, length }) => ({
    file: posix.relative(base, file?.fileName ?? base), code,
    detail: ts.flattenDiagnosticMessageText(messageText, '\n'),
    span: file?.text.slice(start, start + Math.min(length, 128)),
  }))
  if (results.size >= 16) results.delete(results.keys().next().value)
  results.set(key, issues)
  return issues
}

function added(files, original) {
  const counts = new Map()
  for (const item of inspect(original)) {
    const key = JSON.stringify(item)
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  return inspect(files).filter(item => {
    const key = JSON.stringify(item)
    if (!counts.get(key)) return true
    counts.set(key, counts.get(key) - 1)
    return false
  }).map(({ file, code }) => ({ file, code })).sort((a, b) => {
    if (a.file === b.file) return a.code - b.code
    return a.file < b.file ? -1 : 1
  })
}

if (workerData === import.meta.url) {
  parentPort.on('message', ([files, original]) => parentPort.postMessage(added(files, original)))
}

// A single bounded worker keeps the compiler off the model's response loop.
let worker, queue = Promise.resolve()
function dispatch(files, original) {
  worker ??= new Worker(new URL(import.meta.url), {
    workerData: import.meta.url, execArgv: [], env: {}, resourceLimits: { maxOldGenerationSizeMb: 768 },
  })
  const task = worker
  return new Promise((resolve, reject) => {
    const fail = () => {
      clearTimeout(timer)
      worker = undefined
      void task.terminate()
      reject(Error('Static validation could not complete'))
    }
    const timer = setTimeout(fail, 45_000)
    task.ref()
    task.once('error', fail)
    task.once('message', issues => {
      clearTimeout(timer)
      task.off('error', fail)
      task.unref()
      resolve(issues)
    })
    task.postMessage([files, original])
  })
}

export async function typeErrors(files, original) {
  const edited = new Map(files)
  const initial = new Map(original)
  const run = queue.then(() => dispatch(edited, initial))
  queue = run.catch(() => {})
  return run
}

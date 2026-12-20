// A bounded numeric language. Model output is data, never source code for a JS VM.
// Only the primitive arguments from the fixed test vectors are visible.
const binary = new Map([
  ['||', [1, (a, b) => a || b]], ['&&', [2, (a, b) => a && b]],
  ['===', [3, (a, b) => a === b]], ['!==', [3, (a, b) => a !== b]],
  ['<', [4, (a, b) => a < b]], ['>', [4, (a, b) => a > b]],
  ['<=', [4, (a, b) => a <= b]], ['>=', [4, (a, b) => a >= b]],
  ['+', [5, (a, b) => a + b]], ['-', [5, (a, b) => a - b]],
  ['*', [6, (a, b) => a * b]], ['/', [6, (a, b) => a / b]], ['%', [6, (a, b) => a % b]],
])
const unary = new Map([['!', (v) => !v], ['-', (v) => -v], ['+', (v) => +v]])
const functions = new Map([
  ['Math.abs', Math.abs], ['Math.floor', Math.floor], ['Math.ceil', Math.ceil],
  ['Math.round', Math.round], ['Math.trunc', Math.trunc], ['Math.min', Math.min], ['Math.max', Math.max],
])

function invalid() {
  throw new SyntaxError('Invalid benchmark expression')
}

function tokenize(source) {
  if (typeof source !== 'string' || source.length > 512) invalid()
  const text = source.trim().replace(/^\x60{3}(?:js|javascript)?\s*([\s\S]*?)\x60{3}$/i, '$1').trim()
    .replace(/^return[ \t]+/, '').replace(/;$/, '').trim()
  if (/\+\+|--/.test(text)) invalid()
  const pattern = /\s*(Math\.[A-Za-z]+|[A-Za-z_]\w*|(?:0|[1-9]\d*)(?:\.\d+)?|===|!==|<=|>=|&&|\|\||[()+*/%!:?,<>-])/y
  const tokens = []
  while (pattern.lastIndex < text.length) {
    const match = pattern.exec(text)
    if (!match || tokens.length >= 128) invalid()
    tokens.push(match[1])
  }
  return tokens
}

function literalOrParameter(token, params) {
  if (token === 'true' || token === 'false') return () => token === 'true'
  const pos = params.indexOf(token)
  if (pos >= 0) return (values) => values[pos]
  const number = Number(token)
  if (!Number.isFinite(number)) invalid()
  return () => number
}

export function parseRepair(text, params) {
  const tokens = tokenize(text)
  let index = 0
  const take = (token) => {
    if (tokens[index] !== token) return false
    index++
    return true
  }
  function call(name) {
    if (!take('(')) invalid()
    const args = [expression()]
    while (take(',')) args.push(expression())
    if (!take(')') || args.length > 8) invalid()
    if (args.length !== 1 && name !== 'Math.min' && name !== 'Math.max') invalid()
    const fn = functions.get(name)
    return (values) => fn(...args.map((arg) => arg(values)))
  }
  function atom() {
    const token = tokens[index++]
    if (token === '(') {
      const value = expression()
      if (!take(')')) invalid()
      return value
    }
    if (unary.has(token)) {
      const operand = atom()
      return (values) => unary.get(token)(operand(values))
    }
    if (functions.has(token)) return call(token)
    return literalOrParameter(token, params)
  }
  function expression(min = 0) {
    let left = atom()
    while (binary.has(tokens[index]) && binary.get(tokens[index])[0] >= min) {
      const [priority, apply] = binary.get(tokens[index++])
      const a = left
      const b = expression(priority + 1)
      // Eager evaluation is safe: operands are pure, bounded and side-effect free.
      left = (values) => apply(a(values), b(values))
    }
    if (min > 0 || !take('?')) return left
    const yes = expression()
    if (!take(':')) invalid()
    const no = expression()
    return (values) => left(values) ? yes(values) : no(values)
  }
  const result = expression()
  if (index !== tokens.length) invalid()
  return result
}

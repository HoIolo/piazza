// Rebuild with Node and @resvg/resvg-js 2.6.2, pngjs 7.0.0 installed beside this script.
// The strips are embedded directly by CPUI. No rasterizer ships with Piazza.
const fs = require('node:fs')
const path = require('node:path')
const { Resvg } = require('@resvg/resvg-js')
const { PNG } = require('pngjs')
const panda = require('./panda.cjs')
const perch = require('./perch.cjs')

const out = path.resolve(__dirname, '../../src-native/assets/mascot')
fs.mkdirSync(out, { recursive: true })
function build(draw, prefix, width, height, name, count) {
  const strip = new PNG({ width: count * width, height })
  for (let i = 0; i < count; i++) {
    const svg = draw(name, i / (count - 1), height)
    const frame = new Resvg(svg).render().asPng()
    if (name === 'idle' && i === 0) fs.writeFileSync(path.join(out, prefix + 'rest.png'), frame)
    // CPUI and PNG use straight alpha. resvg's raw pixel buffer is premultiplied.
    const rgba = PNG.sync.read(frame).data
    for (let row = 0; row < height; row++) {
      const start = row * width * 4
      const end = start + 4 * width
      const outer = row === 0 || row === height - 1
      if (
        rgba[start + 3] ||
        rgba[end - 1] ||
        (outer && rgba.subarray(start, end).some((v, x) => x % 4 === 3 && v))
      ) {
        throw Error('Clipped ' + name + ' at frame ' + i)
      }
      strip.data.set(rgba.subarray(start, end), (row * count + i) * width * 4)
    }
  }
  fs.writeFileSync(
    path.join(out, prefix + name + '.png'),
    PNG.sync.write(strip, { deflateStrategy: 0 }),
  )
}

for (const [name, count] of Object.entries({ idle: 20, wave: 30, hop: 25 })) {
  build(panda, '', 200, 200, name, count)
}
const actions = { idle: 20, type: 14, watch: 24, love: 30, sleep: 32, joy: 22 }
for (const [name, count] of Object.entries(actions)) {
  build(perch, 'pet-', 192, 96, name, count)
}

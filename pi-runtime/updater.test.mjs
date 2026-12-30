import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { checkUpdate, compareSemver, downloadAsset, selectAsset } from './updater.mjs'

test('compareSemver orders standard tags and ignores prefixes', () => {
  assert.equal(compareSemver('v0.6.0', '0.5.0'), 1)
  assert.equal(compareSemver('0.5.1', '0.5.0'), 1)
  assert.equal(compareSemver('0.5.0', 'v0.5.0'), 0)
  assert.equal(compareSemver('0.4.9', '0.5.0'), -1)
  assert.equal(compareSemver('1.0.0', '0.99.99'), 1)
})

test('selectAsset chooses platform-specific installers accurately', () => {
  const assets = [
    { name: 'Piazza_0.6.0_universal.dmg', browser_download_url: 'https://example/mac.dmg', size: 10 },
    { name: 'Piazza_0.6.0_x64-windows.zip', browser_download_url: 'https://example/win.zip', size: 20 },
  ]
  assert.equal(selectAsset(assets, 'win32', 'x64')?.name, 'Piazza_0.6.0_x64-windows.zip')
  assert.equal(selectAsset(assets, 'darwin', 'arm64')?.name, 'Piazza_0.6.0_universal.dmg')
  assert.equal(selectAsset(assets, 'linux', 'x64'), null)
})

test('checkUpdate and downloadAsset talk cleanly to a local mock release server', async () => {
  const payload = Buffer.alloc(64 * 1024, 0x5a)
  const server = createServer((req, res) => {
    if (req.url === '/releases/latest') {
      res.writeHead(200, { 'Content-Type': 'application/json' })
      res.end(
        JSON.stringify({
          tag_name: 'v0.6.0',
          name: 'Piazza v0.6.0',
          body: '### 新特性\n- 加入小熊猫更新弹窗',
          published_at: '2026-12-27T00:00:00Z',
          html_url: 'https://github.com/HoIolo/piazza/releases/tag/v0.6.0',
          assets: [
            {
              name: 'Piazza_0.6.0_x64-windows.zip',
              browser_download_url: `http://127.0.0.1:${server.address().port}/download/win.zip`,
              size: payload.byteLength,
            },
          ],
        }),
      )
      return
    }
    if (req.url === '/download/win.zip') {
      res.writeHead(200, { 'Content-Length': String(payload.byteLength) })
      res.end(payload)
      return
    }
    res.writeHead(404)
    res.end()
  })
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
  const port = server.address().port
  const dir = await mkdtemp(join(tmpdir(), 'piazza-updater-test-'))
  try {
    const info = await checkUpdate({
      currentVersion: '0.5.0',
      endpoint: `http://127.0.0.1:${port}/releases/latest`,
      platform: 'win32',
      arch: 'x64',
    })
    assert.equal(info.hasUpdate, true)
    assert.equal(info.version, '0.6.0')
    assert.equal(info.assetName, 'Piazza_0.6.0_x64-windows.zip')

    const same = await checkUpdate({
      currentVersion: '0.6.0',
      endpoint: `http://127.0.0.1:${port}/releases/latest`,
      platform: 'win32',
      arch: 'x64',
    })
    assert.equal(same.hasUpdate, false)

    const ticks = []
    const dl = await downloadAsset({
      url: info.assetUrl,
      destDir: dir,
      fileName: info.assetName,
      onProgress: (p) => ticks.push(p),
    })
    assert.equal(dl.size, payload.byteLength)
    assert.ok(ticks.length >= 1)
    const saved = await readFile(dl.path)
    assert.equal(saved.equals(payload), true)
  } finally {
    server.close()
    await rm(dir, { recursive: true, force: true })
  }
})

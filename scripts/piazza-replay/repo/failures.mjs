const labels = {
  'chat-elapsed': [
    '实时显示完成用时', '消息时间戳不变', '重开保留单轮用时', '重开后分轮计时', '中间进展与最终消息', '未完成时无耗时', '旧快照兼容', '时长非负',
  ],
  'chat-attachment': [
    '带图回显去重并保留图片', '模板展开后去重', '保留之前的同文消息', '保留附件并去除坐标说明', '多图不留内部说明',
    '不删除用户正文中引用的坐标说明', '保留普通图片标签', '助手回复不吞用户占位',
    '两条待发消息中仅替换第一条模板的回显，保留第二条',
  ],
  'chat-guidance': [
    '结束后才到的引导仍归原轮', '同文引导逐条认领', '不同问题不误并', '发送失败清理', '切走会话清理', '重置时清理',
    '普通排队消息仍分轮', '模板展开兼容', '空闲发送正常提问',
  ],
  'scroll-stream': [
    '未操作时持续跟随', '长高后轻滚不被拉回', '轻滚后连续增长仍停住', '方向键上翻停住', '历史刻度跳转停住',
    '明显上滚后停住', '主动滚到底恢复跟随', '切回会话恢复位置', '被动滚动不解除跟随', '保存阅读位置',
  ],
  'resume-click': [
    '先点继续再就绪，投递到新连接', '切走会话取消', '暂停失效取消', '已开始回答时取消', '存在未确认消息时取消',
    '等待中有反馈', '就绪可直接继续', '切走后屏蔽旧错误', '当前会话报错', '其他禁用条件保持有效',
  ],
  'idle-recovery': [
    '闲置时恢复', '反复失败停止重试', '回答期间不自动重连', '压缩期间不自动重连', '隔离后台断开', '卡住时手动重连',
    '历史查询超时', '状态查询超时', '启动卡住能退出加载', '切换超时恢复或报错', '模型列表超时', '模型列表正常加载',
  ],
}

function failureRows({ item, pairs }) {
  if (labels[item.id].length !== item.post.total) throw Error('Test labels changed')
  return labels[item.id].flatMap((name, i) => {
    const misses = arm => pairs.filter(p => p[arm].result.failedTests.includes(i + 1)).length
    const a = misses('baseline')
    const b = misses('trial')
    if (!a && !b) return []
    const kind = item.pre.failedTests.includes(i + 1) ? '原缺陷' : '原先通过'
    return ['| ' + [item.title, i + 1, name, kind, a + '/' + pairs.length, b + '/' + pairs.length].join(' | ') + ' |']
  })
}

export function failures(rows) {
  return [
    '## 失败用例明细', '',
    '下表按每条断言统计失败次数。仅列出任意一组有失败的用例，原先通过的断言若失败，说明该补丁可能引入回退。', '',
    '| 问题 | 编号 | 检查行为 | 原有表现 | 基线失败 | 试验失败 |',
    '|---|---:|---|---|---:|---:|', ...rows.flatMap(failureRows), '',
  ].join('\n')
}

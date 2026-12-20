// Holdout fixtures. Only the specification and the broken function go to the model.
// Each row contains arguments followed by the exact expected primitive result.
function task(caseId, args, spec, broken, tests) {
  return { caseId, params: args.split(' '), spec, broken, tests }
}

export const cases = [
  task('wrap', 'index count', '把可正可负的下标折回长度为 count 的循环列表。空列表返回 -1。',
    'index % count', [
      [-1, 5, 4], [-10, 5, 0], [17, 5, 2], [-17, 5, 3], [0, 0, -1], [-1, 1, 0], [0, 8, 0],
    ]),
  task('paging', 'total size', '总记录数 total，页长 size 为正。求最后一个非空页的零基记录偏移，空表返回 0。',
    'Math.floor(total / size) * size', [
      [0, 10, 0], [1, 10, 0], [10, 10, 0], [11, 10, 10], [89, 10, 80], [8, 1, 7], [12, 3, 9],
    ]),
  task('overlap', 'a b c d', '求区间 [a,b) 和 [c,d) 的交集长度。空区间或反向区间长度为 0。',
    'Math.min(b, d) - Math.max(a, c)', [
      [1, 8, 2, 3, 1], [0, 2, 2, 3, 0], [0, 2, 3, 4, 0], [-4, 1, -3, 2, 4],
      [8, 2, 0, 7, 0], [2, 7, 5, 5, 0], [1, 4, -1, 2, 1],
    ]),
  task('bill', 'minutes free rate cap', '免收前 free 分钟，之后每开始一小时收 rate。账单上限 cap，0 表示无上限。',
    'Math.ceil((minutes - free) / 60) * rate', [
      [1, 80, 2, 0, 0], [20, 20, 2, 9, 0], [21, 20, 9, 4, 4], [80, 20, 2, 0, 2],
      [81, 20, 2, 0, 4], [999, 15, 5, 17, 17], [75, 14, 5, 12, 10],
    ]),
  task('window', 'start end hour', '小时均为 0 到 23 的整数。判断 hour 是否在可跨午夜的 [start,end) 内，相同端点表示空。',
    'start <= hour && hour < end', [
      [21, 6, 23, true], [21, 6, 5, true], [21, 6, 6, false], [4, 4, 4, false],
      [4, 8, 4, true], [4, 8, 3, false], [22, 0, 0, false], [22, 0, 22, true],
    ]),
  task('bounce', 'step count', '动画有 count 个正整数数量的帧。第 0 步为第 0 帧，每步前进或后退一帧，到两端后立即反向，不重复端点。',
    'step % count', [
      [0, 4, 0], [3, 4, 3], [4, 4, 2], [5, 4, 1], [12, 4, 0], [11, 2, 1], [10, 1, 0], [33, 5, 1],
    ]),
  task('center', 'page total width', '页码从 1 开始，当前页有效。导航最多显示 width 个页码，尽量填满并居中，偶数宽时当前页靠左居中。求第一个可见页码。',
    'Math.max(1, page - Math.floor(width / 2))', [
      [1, 9, 5, 1], [9, 9, 5, 5], [5, 9, 4, 4], [5, 9, 5, 3], [2, 2, 9, 1], [7, 9, 1, 7], [8, 8, 2, 7],
    ]),
  task('budget', 'limit spent reserved block', '容量 limit 中已用 spent，还要预留 reserved，按正整数 block 整块分配。返回还能分配的最大容量，最小为零。',
    'Math.floor((limit - spent) / block) * block', [
      [20, 3, 5, 4, 12], [20, 3, 6, 4, 8], [20, 0, 0, 20, 20], [9, 8, 3, 2, 0],
      [1, 4, 2, 8, 0], [2, 0, 1, 2, 0], [88, 42, 1, 5, 45],
    ]),
  task('leap', 'year', '判断正整数年份是否为公历闰年，返回布尔值。',
    'year % 4 === 0', [
      [1900, false], [2000, true], [2024, true], [2023, false], [2100, false], [2400, true], [4, true],
    ]),
  task('round', 'value', '将有正负的小数四舍五入到整数，正负半数一律远离零。',
    'Math.round(value)', [
      [-1.5, -2], [-0.5, -1], [0, 0], [-1.25, -1], [1.5, 2], [2.75, 3], [0.125, 0],
    ]),
  task('version', 'major minor requiredMajor requiredMinor', '版本号由主版本和次版本两个非负整数组成。判定当前版本是否至少达到要求，返回布尔值。',
    'major >= requiredMajor && minor >= requiredMinor', [
      [2, 0, 1, 100, true], [1, 101, 2, 0, false], [1, 10, 1, 9, true], [1, 9, 1, 10, false],
      [0, 0, 0, 0, true], [2, 3, 2, 3, true], [10, 2, 9, 9, true],
    ]),
  task('hit', 'y header scroll height count', '列表固定表头占 [0,header)，内容向上滚动 scroll 像素。行高 height 为正，共 count 行。返回鼠标 y 命中的零基行号，表头或越界返回 -1。',
    'Math.floor((y + scroll - header) / height)', [
      [5, 10, 30, 10, 8, -1], [10, 10, 0, 10, 8, 0], [19, 10, 1, 10, 8, 1],
      [90, 10, 0, 10, 8, -1], [89, 10, 0, 10, 8, 7], [0, 0, 0, 1, 0, -1], [6, 4, 3, 4, 3, 1],
    ]),
  task('fit', 'w h maxW maxH', '图片宽高 w、h 为正。保持比例放入非负尺寸的边框，不裁剪也不放大。返回缩放后宽度向下取整的整数值。',
    'Math.min(w, maxW)', [
      [200, 100, 100, 40, 80], [3, 4, 9, 2, 1], [3, 4, 9, 8, 3], [7, 2, 6, 10, 6],
      [8, 2, 0, 1, 0], [10, 5, 8, 0, 0], [3, 5, 3, 5, 3],
    ]),
  task('clamp', 'value a b', '把 value 限制在 a 和 b 之间（含端点）。a、b 可正序或反序。',
    'Math.min(b, Math.max(a, value))', [
      [5, 1, 4, 4], [2, 4, 1, 2], [-6, -1, -4, -4], [8, 3, 3, 3], [-1, -3, 2, -1], [7, 4, 1, 4],
    ]),
  task('business', 'weekday days', '起始 weekday 为 0 到 6，周一为 0。从当天算起的连续 days 个自然日中有多少个周一至周五？days 为非负整数。',
    'Math.floor(days / 7) * 5 + Math.min(5, days % 7)', [
      [0, 0, 0], [4, 3, 1], [5, 2, 0], [6, 5, 4], [3, 10, 7], [1, 14, 10], [4, 13, 9], [5, 20, 14],
    ]),
  task('angle', 'from to', '从角度 from 到 to 的最短带符号旋转量（度），正负输入可跨多圈。返回范围 [-180,180)，恰好半圈返回 -180。',
    '(to - from + 180) % 360 - 180', [
      [350, 10, 20], [10, 350, -20], [0, 180, -180], [180, 0, -180], [1080, 0, 0],
      [359, -722, -1], [-1090, 350, 0], [1, -540, 179],
    ]),
]

const tailShape = 'M49 90 C33 96 31 77 23 68 C14 58 4 64 5 78 C6 103 31 114 52 106Z'
function tail(m) {
  return `
  <g transform="rotate(${m.sway} 45 101)">
    <clipPath id="tail"><path d="${tailShape}"/></clipPath>
    <path d="${tailShape}" fill="url(#fur)"/>
    <g clip-path="url(#tail)">
      <path d="M0 84 Q14 85 26 69 L26 54 H0Z" fill="url(#cream)"/>
      <path d="M6 94 Q18 93 30 79 L35 87 Q27 99 14 101Z M26 110 Q39 102 37 89 L46 90 L45 109Z" fill="#a63e30"/>
      <path d="M5 75 Q11 102 46 99 L46 114 H0Z" fill="#842f28" opacity=".26"/>
      <path d="M9 74 Q9 68 14 68" fill="none" stroke="white" stroke-width="2.7"/>
    </g>
    <path d="${tailShape}" fill="none" stroke="#592d2a" stroke-width="2"/>
  </g>`
}

function paw(side, m) {
  const up = side > 0 ? m.wave : m.jump * 0.65
  const swing = side > 0 ? m.swing : 0
  const x = 20 + 20 * up + 3.6 * swing
  const y = 96 - 22 * up + 2 * swing
  const angle = 135 * (up - 1) + 14 * swing - 10
  return `
  <g transform="translate(64 0) scale(${side} 1)">
    <path d="M17 85 Q${x - 6} ${y + 11 * up + 2} ${x} ${y}" stroke="#502931" fill="none" stroke-width="16"/>
    <path d="M17 85 Q${x - 6} ${y + 11 * up + 2} ${x} ${y}" stroke="#743b38" fill="none" stroke-width="12"/>
    <g transform="translate(${x} ${y}) rotate(${angle})">
      <path d="M-7 4 Q-12 -5 -6 -7 Q-1 -12 3 -8 Q11 -8 8 2 Q6 8 1 8 Q-4 9 -7 4Z" stroke="#502931" stroke-width="1.8" fill="url(#choco)"/>
      <path d="M-6 -4 Q-3 -8 0 -7" fill="none" stroke="#9f6151" stroke-width="1.45"/>
      <g opacity="${Math.min(1, up * 1.7)}" fill="#ffae92">
        <ellipse cx="-5" cy="-2.7" rx="1.45" ry="1.9" transform="rotate(-24 -5 -2.7)"/>
        <ellipse cx="-.7" cy="-4.5" rx="1.45" ry="1.9"/>
        <ellipse cx="3.7" cy="-3.1" rx="1.45" ry="1.9" transform="rotate(24 3.7 -3.1)"/>
        <path d="M-4 3 Q-1 -3 3.5 2 Q6 6 0 5 Q-6 6 -4 3" fill="#ff967f"/>
      </g>
    </g>
  </g>`
}

function body(m) {
  return `
  ${tail(m)}
  <g transform="translate(0 ${m.bob * 0.28})">
    <g stroke="#4c2b31" stroke-width="2.1">
      <ellipse cx="${51 - 3 * m.jump}" cy="${109 + m.jump * 3}" rx="9.7" ry="6.4" fill="url(#choco)"/>
      <ellipse cx="${77 + 3 * m.jump}" cy="${109 + m.jump * 1.5}" rx="9.7" ry="6.4" fill="url(#choco)"/>
      <path d="M64 67 C86 67 89 97 85 104 C81 112 47 112 43 104 C39 96 42 67 64 67Z" fill="url(#coat)"/>
    </g>
    <path d="M50 104 Q52 87 64 88 Q76 87 78 104 Q64 110 50 104" fill="url(#belly)"/>
    <path d="M49 82 Q38 90 28 90 L33 95 L32 100 Q47 101 54 88" fill="#15958f" stroke="#21434b" stroke-width="1.65" transform="rotate(${m.sway} 49 84)"/>
    <path d="M47 78 Q61 82 83 77 Q88 81 83 85 Q62 93 44 85 Q39 81 44 77Z" fill="url(#scarf)" stroke="#21414b" stroke-width="2"/>
    <path d="M51 84 Q56 86 66 85" stroke="#74f1d7" stroke-width="1.5" fill="none"/>
    <path d="M64 84 Q65 89 71 91 Q66 92 64 98 Q62 93 57 91 Q62 89 64 84Z" fill="#ffcd55" stroke="#794027" stroke-width="1.45"/>
    <path d="M64 87 L64 91 L60.5 91Z" fill="#fff8b7"/>
    ${paw(-1, m)}
  </g>`
}

module.exports = { body, paw }

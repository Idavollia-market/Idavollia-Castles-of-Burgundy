/** 贸易账册。按授权投影查看各领地的货物和路线，预填当前席位可用的货物行动。 */
'use strict'

let view, orders = [], estateIndex = 0, selectedGood, readOnly = true
const chooser = $('estate')
chooser.addEventListener('change', () => {
  estateIndex = Number(chooser.value)
  selectedGood = undefined
  $('sales').open = false
  renderLedger()
})

function renderLedger() {
  const state = view.public_state
  const estate = state.estates[estateIndex]
  const own = state.seats.find(s => s.id === view.viewer_id)
  const permitted = !readOnly && own?.estate === estateIndex ? orders : []
  const goods = $('goods'), trades = $('trades'), route = $('route'), sales = $('sales')
  goods.replaceChildren()
  trades.replaceChildren()
  route.replaceChildren()
  $('status').textContent = panel.busy ? '行动处理中…' : ''
  $('account').textContent = estate.name + ' · 累计售出 ' + estate.sold_count + ' 件'
  if (state.solo) {
    const empty = estate.cells.filter(n=>!n).length
    const gap = Math.max(0,state.target-state.seats[0].score)
    $('account').textContent += ' · 待建 '+empty+' 格 · 距积分奖励 '+gap+' 分 · 本轮后余 '+Math.max(0,25-state.round)+' 轮'
  }
  estate.goods.forEach((quantity, i) => {
    const options = permitted.filter(o => matches(o, 'goods-' + i))
    const label = (i + 1) + ' 点 ×' + quantity
    const item = el(options.length ? 'button' : 'span', 'commodity')
    item.append(imageOf('goods_' + (i + 1)), el('span', '', label))
    if (options.length) {
      item.type = 'button'
      item.disabled = panel.busy
      item.dataset.good = String(i)
      item.setAttribute('aria-label', label + '，选择货物行动')
      item.setAttribute('aria-pressed', String(selectedGood === i))
      item.addEventListener('click', () => {
        selectedGood = selectedGood === i ? undefined : i
        renderLedger()
      })
    }
    goods.append(item)
    if (selectedGood !== i) return
    for (const order of options) {
      const action = el('button', 'order', order.label)
      action.type = 'button'
      action.dataset.actionType = order.type
      action.disabled = panel.busy
      action.setAttribute('aria-pressed', String(panel.choice === order.label))
      action.addEventListener('click', () => {
        if (panel.submit(order)) renderLedger()
      })
      trades.append(action)
    }
  })
  $('route-section').hidden = !estate.route?.length
  estate.route?.forEach((card, i) => {
    const row = el('li')
    const placed = (estate.route_sales ?? []).slice(i * 3, i * 3 + 3).map(g => (g + 1) + '点')
    row.append(imageOf('route_' + card, '商路 ' + (card + 1)),
      el('small', '', placed.length ? placed.join('、') : '尚未放置'))
    route.append(row)
  })
  const sold = view.private_state?.sold_by_estate?.[estateIndex]
    ?? (own?.estate === estateIndex ? view.private_state?.sold : null)
  sales.hidden = !Array.isArray(sold)
  if (sales.hidden) sales.open = false
  sales.querySelector('p').textContent = sales.hidden ? '' : counts(sold)
}

const panel = connectPanel('ledger', (data, update) => {
  view = data.view
  readOnly = update.readOnly
  orders = readOnly ? [] : panelOrders(view)
  const state = view.public_state
  if (update.scopeChanged || !state.estates[estateIndex]) {
    estateIndex = state.seats.find(s => s.id === view.viewer_id)?.estate ?? 0
    $('sales').open = false
  }
  if (update.changed && update.submitted !== 'page') selectedGood = undefined
  chooser.replaceChildren(...state.estates.map((estate, i) => new Option(estate.name, String(i))))
  chooser.value = String(estateIndex)
  chooser.hidden = state.estates.length < 2
  renderLedger()
}, error => {
  renderLedger()
  $('status').textContent = error
})

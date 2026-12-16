/** 公国面板公共接口。每个页面独立挂载，仅读取宿主发送的席位投影并提交其中列出的行动。 */
'use strict'

const $ = id => document.getElementById(id)
const artUrl = id => './assets/' + id + '.webp'
function el(tag, cls, text) {
  const item = document.createElement(tag)
  if (cls) item.className = cls
  if (text !== undefined) item.textContent = text
  return item
}
function imageOf(art, alt = '') {
  const img = el('img')
  img.src = artUrl(art)
  img.alt = alt
  img.draggable = false
  return img
}
function counts(values) {
  return values.flatMap((v,i) => v ? [(i+1) + '点×' + v] : []).join('、') || '无'
}
function panelOrders(view) {
  const leaves = view.ui_directives.flatMap(d => d.component === 'row' ? d.children : [d])
  const scene = leaves.find(d => d.component === 'table_scene')
  const cards = scene?.zones.find(z => z.id === 'choices')?.cards || []
  const art = new Map(cards.map(c => [c.alt, c.asset_id]))
  return view.allowed_actions.flatMap(action => {
    const field = action.payload_schema.properties.choice
    return field.enum.map((label,i) => ({
      type:action.action_type, category:action.label, label, art:art.get(label),
      target:field['x-board-targets']?.[i], origin:field['x-board-sources']?.[i],
      pageTargets:field['x-page-targets']?.[i],
    }))
  })
}
function matches(order, key) {
  return !!key && (order.target === key || order.origin === key || order.pageTargets?.includes(key))
}

/** 请求在权威投影推进或宿主拒绝后解锁；两页各自只接收自己发起的请求结果。 */
function connectPanel(panelId, onView, onRejected) {
  let current, pending, requestNumber = 0, readOnly = true
  function submit(order) {
    const action = current?.allowed_actions.find(a => a.action_type === order.type)
    if (pending || readOnly || !action?.payload_schema.properties.choice.enum.includes(order.label)) return false
    pending = {id:panelId + '-' + ++requestNumber, type:order.type}
    parent.postMessage({type:'action_submit', request_id:pending.id, action_type:order.type,
      payload:{choice:order.label}, expected_phase_seq:current.phase_seq}, '*')
    return true
  }
  window.addEventListener('message', ({source, data}) => {
    if (source !== parent || !data) return
    if (data.type === 'view_sync' && data.view) {
      const previous = current
      const nextReadOnly = data.read_only !== false
      const scopeChanged = previous?.room_id !== data.view.room_id ||
        previous?.viewer_id !== data.view.viewer_id || nextReadOnly !== readOnly
      const changed = scopeChanged || previous?.phase_seq !== data.view.phase_seq
      const submitted = scopeChanged ? undefined : pending?.type
      if (changed) pending = undefined
      current = data.view
      readOnly = nextReadOnly
      onView(data, {previous, scopeChanged, changed, submitted, readOnly})
    } else if (data.type === 'action_result' && pending && data.request_id === pending.id && !data.ok) {
      pending = undefined
      onRejected(data.error || '请重新选择当前合法行动。')
    }
  })
  const root = $('stage')
  new ResizeObserver(() => {
    parent.postMessage({type:'resize', height:Math.ceil(root.getBoundingClientRect().height)}, '*')
  }).observe(root)
  parent.postMessage({type:'ready'}, '*')
  return {submit, get pending() { return !!pending }}
}

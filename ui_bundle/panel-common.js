/** 公国面板公共接口。每个页面独立挂载，仅读取宿主发送的席位投影并预填其中列出的行动。 */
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
  return view.allowed_actions.flatMap(action => {
    const field = action.payload_schema.properties.choice
    return field.enum.map((label,i) => ({
      type:action.action_type, category:action.label, label, art:field['x-art']?.[i],
      die:field['x-dice']?.[i], reward:field['x-region-award']?.[i],
      target:field['x-board-targets']?.[i], origin:field['x-board-sources']?.[i],
      pageTargets:field['x-page-targets']?.[i],
    }))
  })
}
function matches(order, key) {
  return !!key && (order.target === key || order.origin === key || order.pageTargets?.includes(key))
}

// 同一面板可以反复改选。仅在宿主切换阶段时更新版图与账册，并按 layout_mode 切换高度上报。
function connectPanel(panelId, onView, onStatus) {
  let current, readOnly = true
  let selectedType
  let heightMode = 'auto'
  let lastHeight = 0
  const root = $('stage')
  document.documentElement.dataset.layoutHeight = heightMode

  function reportResize(force = false) {
    if (!root || heightMode !== 'auto') return
    const height = Math.ceil(root.getBoundingClientRect().height)
    if (!Number.isFinite(height) || height <= 0) return
    if (force || lastHeight === 0 || Math.abs(height - lastHeight) >= 2) {
      lastHeight = height
      parent.postMessage({type:'resize', height}, '*')
    }
  }

  const draft = window.connectDraft((state, message) => {
    selectedType = state.action_type
    onStatus(message)
    reportResize()
  })
  function submit(order) {
    const action = current?.allowed_actions.find(a => a.action_type === order.type)
    if (draft.busy || readOnly || !action?.payload_schema.properties.choice.enum.includes(order.label)) return false
    return !!draft.update(order.type, {choice:order.label})
  }
  window.addEventListener('message', ({source, data}) => {
    if (source !== parent || !data) return
    if (data.type === 'layout_mode' && (data.height === 'auto' || data.height === 'allocated')) {
      heightMode = data.height
      document.documentElement.dataset.layoutHeight = heightMode
      if (heightMode === 'auto') {
        lastHeight = 0
        reportResize(true)
        requestAnimationFrame(() => reportResize(true))
      }
      return
    }
    if (data.type === 'view_sync' && data.view) {
      const previous = current
      const nextReadOnly = data.read_only !== false
      const scopeChanged = previous?.room_id !== data.view.room_id ||
        previous?.viewer_id !== data.view.viewer_id || nextReadOnly !== readOnly
      const changed = scopeChanged || previous?.phase_seq !== data.view.phase_seq
      const submitted = scopeChanged ? undefined : selectedType
      if (changed) selectedType = undefined
      current = data.view
      readOnly = nextReadOnly
      onView(data, {previous, scopeChanged, changed, submitted, readOnly})
      reportResize()
    }
  })
  if (typeof ResizeObserver === 'function') {
    new ResizeObserver(() => reportResize()).observe(root)
  }
  window.addEventListener('resize', () => reportResize())
  parent.postMessage({ type: 'ready' }, '*')
  requestAnimationFrame(() => reportResize())
  return {submit, get busy() { return draft.busy }, get choice() { return draft.state.payload?.choice }}
}

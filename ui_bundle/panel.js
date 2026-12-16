/** 公国牌桌。按宿主的席位投影绘制地图、仓库与郡县，通过公开位置索引连接点选和合法行动。 */
'use strict'

const colors = ['黑', '黄', '橙', '绿', '蓝', '红']
const grapeColors = ['#44364b', '#ad8f24', '#b86527', '#557d43', '#476c89', '#9c4551']
const terrain = {r:'城堡', e:'矿区', b:'水域', t:'城镇', g:'牧场', y:'修道院'}
const marketNames = ['一号补给区','二号补给区','三号补给区','四号补给区','五号补给区','六号补给区','黑市','葡萄园补给区','葡萄商店','旅店']
let view, state, readOnly = true
let orders = [], tab = 'estate', estateIndex = 0, group = '', selection, notice = ''
function button(cls, label, fn) {
  const item = el('button', cls, label)
  item.type = 'button'
  item.addEventListener('click', fn)
  return item
}
function pieceInfo(n) {
  if (n >= 80) {
    const a = Math.floor((n - 80) / 6), b = (n - 80) % 6
    return { art:'vine_' + Math.min(a,b) + '_' + Math.max(a,b), name:colors[a] + '·' + colors[b] + '葡萄', detail:'双片占用两格仓位。种植时可翻转两色的位置。' }
  }
  return { art:'tile_' + n, ...(tileCatalog[n] || {name:'空格', detail:''}) }
}
function die(value, spent = false, white = false) {
  const item = el('span', 'die' + (spent ? ' spent' : '') + (white ? ' white' : ''), ['–','⚀','⚁','⚂','⚃','⚄','⚅'][value] || '–')
  item.title = (white ? '白骰' : '行动骰') + ' ' + value + ' 点' + (spent ? '，已使用' : '')
  item.setAttribute('aria-label', item.title)
  return item
}
function pick(key, name, detail = '', action) {
  selection = {key,name,detail,action}
  group = ''
  render()
  if (window.matchMedia('(max-width:680px)').matches) $('prompt').scrollIntoView({block:'nearest'})
}
function bindPosition(item, key, title, description = '') {
  item.dataset.instanceId = key
  item.title = title + (description ? ' · ' + description : '')
  item.setAttribute('aria-label', title)
  if (!readOnly && orders.some(o => matches(o,key))) item.classList.add('legal')
  if (selection?.key === key) item.classList.add('chosen')
  item.addEventListener('click', () => pick(key,title,description))
}
function piece(n, key, prefix = '') {
  const info = pieceInfo(n), node = el('button','piece' + (n ? '' : ' empty'))
  node.type = 'button'
  bindPosition(node,key,prefix + (n ? info.name : '空格'),info.detail)
  if (n) node.append(imageOf(info.art))
  return node
}
function resource(art, label, value) {
  const item = el('span','resource')
  if (art) item.append(imageOf(art))
  item.append(el('span','',label + ' ' + value))
  return item
}
function submit(order) {
  if (!panel.submit(order)) return
  scheduler.preempt()
  notice = '已提交，等待裁决'
  renderOrders()
}
function renderHeader() {
  const phase = view.phase, active = state.seats?.[state.active]
  $('mode').textContent = phase === 'mode' ? '特别版' : state.mode
  const clock = $('clock')
  clock.replaceChildren()
  if (state.round) clock.append(el('strong','', '阶段 ' + state.season + '　·　第 ' + state.round + ' / 25 轮'),el('small','',state.solo ? '目标 ' + state.target + ' 分' : '本阶段余 ' + (state.goods_queue?.length ?? 0) + ' 件待发货物'))
  else clock.append(el('strong','','开局准备'))
  const row = $('seats')
  row.replaceChildren()
  const ids = state.track?.length ? state.track : state.seats.map((_,i) => i)
  for (const i of ids) {
    const p = state.seats[i], isActive = p && state.active === i && !state.result
    const node = el('span','seat' + (isActive ? ' current' : ''))
    if (p) {
      node.dataset.anchor = 'seat:' + p.id
      node.append(el('strong','',p.name),el('span','',state.round ? p.score + ' 分' : (state.team ? state.estates[p.estate]?.name || '' : '')))
    } else if (state.bot) node.textContent = 'Châteauma　' + state.bot.score + ' 分'
    row.append(node)
  }
  $('speaker').textContent = state.result ? '对局结束' : (readOnly ? '只读视角' : active?.name || '') + (active && readOnly ? ' · ' + active.name + '行动' : '')
  $('prompt').textContent = state.result ? state.result.summary : state.prompt
  const dice = $('dice')
  dice.replaceChildren()
  if (active && state.round) dice.append(die(active.dice[0],active.used[0]),die(active.dice[1],active.used[1]),el('small','','白骰'),die(state.white,false,true))
}
function renderTabs() {
  const tabs = $('tabs')
  tabs.replaceChildren()
  if (!state.estates.length || view.phase === 'map') return
  const available = [['estate','公国领地']]
  if (state.round) available.push(['market','补给区'])
  if (state.flags.includes('葡萄园')) available.push(['vine','葡萄园'])
  if (state.bot) available.push(['bot','自动机'])
  if (!available.some(([id]) => id === tab)) tab = 'estate'
  for (const [id,title] of available) {
    const item = button('tab' + (tab === id ? ' active' : ''),title,() => {tab=id;selection=undefined;group='';render()})
    item.setAttribute('aria-pressed',String(tab === id))
    tabs.append(item)
  }
}
function renderSetup(root) {
  const hero = el('div','hero')
  const title = view.phase === 'mode' ? '选择玩法' : view.phase === 'map' ? '选择公国版图' : state.mode
  hero.append(el('div','hero-title',title))
  const text = view.phase === 'options' ? (state.flags.join('、') || '基础组件') : (view.phase === 'map' ? '点击版图查看，再确认使用。' : '用两颗骰子建设公国，沿河道与商路扩展领地。')
  hero.append(el('p','',text))
  if (view.phase === 'options' && state.solo) hero.append(el('p','','起始目标　' + state.target + ' 分'))
  if (view.phase === 'options' && state.mode === '自动机对局') {
    hero.append(el('p','','郡县计分　' + ['入门','普通','困难'][state.tier] + '　修正　' + (['A','B','C','D'].filter((_,i) => state.modifiers & (1 << i)).join('、') || '无')))
  }
  root.append(hero)
  if (view.phase !== 'mode' && view.phase !== 'map') return
  const gallery = el('div','gallery')
  for (const o of orders) {
    const node = button('',undefined,() => pick(o.label,o.label,'',o))
    node.append(imageOf(o.art || 'cover'),el('span','',o.label))
    gallery.append(node)
  }
  root.append(gallery)
}
function estateHeader(root, e) {
  const head = el('div','board-head')
  head.append(el('h3','',e.name + ' · ' + e.map + ' 号领地'))
  if (state.estates.length > 1) {
    const select = el('select')
    select.setAttribute('aria-label','查看领地')
    state.estates.forEach((other,i) => {
      const opt = el('option','',other.name)
      opt.value = i
      opt.selected = i === estateIndex
      select.append(opt)
    })
    select.addEventListener('change',() => {estateIndex=Number(select.value);selection=undefined;render()})
    head.append(select)
  }
  const res = el('div','resources')
  res.append(resource('worker','工人',e.workers),resource('silver','银币',e.silver),resource(null,'得分',e.score),resource(null,'已建设',e.cells.filter(Boolean).length + '/' + e.cells.length))
  if (!state.round) res.append(resource(null,'起始货物',counts(e.goods)))
  if (e.team_end_bonus) res.append(resource(null,'团队终局加分',e.team_end_bonus))
  root.append(head,res)
}
function shelves(root, e) {
  const frame = el('div','shelves')
  function rack(title, key, tiles) {
    const node = el('div','shelf')
    node.dataset.instanceId = key
    const heading = button('chip',title,() => pick(key,title))
    node.append(heading)
    if (!tiles.length) node.append(el('small','','空'))
    tiles.forEach((t,i) => node.append(piece(t,key+'-'+i)))
    frame.append(node)
  }
  rack(state.team ? '共享仓' : '领地仓','store-'+estateIndex,e.store)
  if (state.team) state.seats.forEach((p,i) => {if (p.estate === estateIndex) rack(p.name+'的个人仓','personal-'+i,p.store)})
  root.append(frame)
}
function estateBoard(root, e) {
  const isTeam = e.map === 31 || e.map === 32, isSolo = e.map === 33 || e.map === 34
  const [w,h,step] = isTeam ? [1340,850,93] : isSolo ? [1286,1000,140] : [700,635,100]
  const field = el('div','field')
  field.style.setProperty('--ratio',w+'/'+h)
  field.style.setProperty('--width',(step/w*100)+'%')
  field.style.setProperty('--board','url("'+artUrl('board_'+e.map)+'")')
  field.style.setProperty('--max-width',isTeam ? '820px' : '570px')
  for (const [i,site] of (state.maps[e.map] || []).entries()) {
    const [x,y,land,dieValue] = site, n = e.cells[i], info = pieceInfo(n)
    const title = (i+1)+'号 '+terrain[land]+' · '+dieValue+'点' + (n ? ' · '+info.name : '')
    const node = el('button','hex')
    node.type = 'button'
    node.style.left = (x/w*100)+'%'
    node.style.top = (y/h*100)+'%'
    const shield = e.shields.find(([loc]) => loc === i)?.[1]
    bindPosition(node,'estate-'+estateIndex+'-'+i,title, [info.detail,shield && shieldCatalog[shield]].filter(Boolean).join(' '))
    if (n) node.append(imageOf(info.art),el('span','cell-no',String(i+1)))
    if (shield) {const crest=imageOf('shield_'+shield);crest.className='crest';node.append(crest)}
    field.append(node)
  }
  root.append(field)
}
function market(root,e) {
  shelves(root,e)
  const grid=el('div','stock-grid')
  state.market.forEach((row,d)=>{
    if (d>=6 && !row.length) return
    const area=el('div','stock')
    const head=el('div','stock-head')
    head.append(el('span','',marketNames[d]))
    if (d<6) {
      const port=el('button','piece')
      bindPosition(port,'port-'+d,marketNames[d]+'装货')
      port.append(die(d+1))
      head.append(port)
    }
    area.append(head)
    const stock=el('div','stock-row')
    row.forEach((t,i)=>stock.append(piece(t,'stock-'+d+'-'+i,'第'+(i+1)+'格 · ')))
    area.append(stock)
    if (d<6) {
      area.append(el('p','stock-foot','货物　'+counts(state.depots[d])))
      for (const [i,s] of state.shields[d].entries()) {
        const item=el('button','piece')
        bindPosition(item,'shield-'+d+'-'+i,'盾徽 '+s,shieldCatalog[s])
        item.append(imageOf('shield_'+s))
        area.append(item)
      }
    }
    grid.append(area)
  })
  root.append(grid)
  root.append(el('p','stock-foot','本阶段待发货物　'+(state.goods_queue.map(n=>n+1).join('、')||'无')))
  if (!state.solo) {
    const names=['城堡','矿区','水域','城镇','牧场','修道院','哨所']
    const awards=state.awards.slice(0,state.flags.includes('边境哨所')?7:6)
    root.append(el('p','stock-foot','剩余奖励板块　'+awards.map((used,i)=>names[i]+'×'+(2-used)).join('　')))
  }
}
function vineyard(root,e) {
  const plot=el('div','vine-plot')
  state.vine_spaces.forEach(([face,...halves],i)=>{
    const n=e.vines[i], a=n ? Math.floor((n-80)/6) : 0, b=n ? (n-80)%6 : 0
    halves.forEach(([x,y,reward],k)=>{
      const color=[a,b][k], dot=el('button','grape'+(n?' filled':''),n?colors[color]:'')
      dot.style.left=(x/568*100)+'%'
      dot.style.top=(y/840*100)+'%'
      if (n) dot.style.setProperty('--grape',grapeColors[color])
      bindPosition(dot,'vine-'+estateIndex+'-'+i,'葡萄园 '+(i+1)+' · '+face+'点',reward+(n?' · '+colors[color]+'葡萄':''))
      if (k) dot.removeAttribute('data-instance-id')
      plot.append(dot)
    })
  })
  root.append(plot)
  root.append(el('p','stock-foot','葡萄藤奖励　'+(e.vine_tokens.map((n,i)=>n?colors[i]+' ×'+n:'').filter(Boolean).join('、')||'无')))
  shelves(root,e)
}
function botBoard(root,b) {
  const head=el('div','board-head')
  head.append(el('h3','','Châteauma · '+b.board+' 号领地'),el('small','','郡县牌库 '+b.deck_count+' 张'))
  const stats=el('div','resources')
  stats.append(resource('silver','银币',b.silver),resource(null,'得分',b.score),resource(null,'黑背储备',b.wild_count),resource(null,'盾徽',b.shields),resource(null,'葡萄藤',b.vines))
  if (b.die) stats.append(die(b.die))
  const counties=el('div','counties')
  for (const county of b.counties) {
    const section=el('div','subsection')
    section.append(el('h3','','郡县 '+county.number),imageOf('county_'+county.number,'郡县卡 '+county.number))
    const row=el('div','stock-row')
    county.pieces.forEach((n,i)=>row.append(piece(n,'county-'+county.number+'-'+i)))
    section.append(row)
    counties.append(section)
  }
  root.append(head,stats,counties)
  for (const [title,tiles] of [['公国',b.duchy],['储备',b.reserve]]) {
    const section=el('div','subsection'), row=el('div','stock-row')
    section.append(el('h3','',title+' · '+tiles.length+' 块'))
    tiles.forEach((t,i)=>row.append(piece(t,title+i)))
    section.append(row)
    root.append(section)
  }
  root.append(el('p','stock-foot','货物　'+counts(b.goods)))
}
function renderSurface() {
  const root=$('surface'), scroll=root.scrollTop
  root.replaceChildren()
  if (!state.estates.length || view.phase==='map') {renderSetup(root);return}
  if (tab==='bot' && state.bot) botBoard(root,state.bot)
  else {
    const e=state.estates[estateIndex] || state.estates[0]
    estateHeader(root,e)
    if (tab==='market') market(root,e)
    else if (tab==='vine') vineyard(root,e)
    else {estateBoard(root,e);shelves(root,e)}
  }
  root.scrollTop=scroll
}
function renderOrders() {
  const detail=$('detail'), filters=$('filters'), choices=$('choices')
  detail.replaceChildren();filters.replaceChildren();choices.replaceChildren()
  if (selection) {
    const clear=button('', '清除',()=>{selection=undefined;group='';render()})
    detail.append(clear,el('strong','',selection.name),el('p','',selection.detail))
  }
  let available=orders
  if (selection) available=orders.filter(o=>selection.action ? o.type===selection.action.type && o.label===selection.action.label : matches(o,selection.key))
  const navigation=available.filter(o=>o.type==='page')
  available=available.filter(o=>o.type!=='page')
  const categories=new Map(available.map(o=>[o.type,o.category]))
  if (categories.size>1) {
    for (const [key,label] of [['','全部'],...categories]) {
      const filter=button('chip'+(group===key?' active':''),label,()=>{group=key;renderOrders()})
      filters.append(filter)
    }
  }
  if (!readOnly) for (const o of navigation) {
    const item=button('chip',o.label,()=>submit(o))
    item.disabled=panel.pending
    filters.append(item)
  }
  if (!readOnly) for (const o of available) {
    if (group && o.type!==group) continue
    const item=button('order'+(o.type==='begin'?' primary':''),undefined,()=>submit(o))
    item.dataset.actionType=o.type
    item.disabled=panel.pending
    if (o.art) item.append(imageOf(o.art))
    item.append(el('span','',o.label))
    choices.append(item)
  }
  const waiting=state.result ? state.result.summary : readOnly || !orders.length ? '当前视角可查看公开桌面。' : selection && !available.length ? (navigation.length?'选择上方行动页查看此位置的行动。':'此位置当前没有可执行行动。') : ''
  $('status').textContent=notice || waiting || state.summary
}
function render() {
  if (!view) return
  renderHeader();renderTabs();renderSurface();renderOrders()
}
const scheduler=window.AtpSandboxMotion.createSandboxMotionScheduler({
  root:$('stage'),
  onGroup({cues,anchors}) {
    $('flyers').replaceChildren()
    $('motion').hidden=false
    $('motion').querySelector('span').textContent=cues.map(c=>c.title).filter(Boolean).join(' · ')
    for (const cue of cues) if (cue.card_asset) window.AtpSandboxMotion.spawnFlyer($('flyers'),anchors,cue,artUrl)
  },
  onComplete() { $('flyers').replaceChildren();$('motion').hidden=true },
})
$('motion').querySelector('button').addEventListener('click',()=>scheduler.skip())
window.addEventListener('keydown',e=>{if(e.key==='Escape' && selection){selection=undefined;group='';render()}})
const panel = connectPanel('map', (data, update) => {
  view = data.view
  state = view.public_state
  readOnly = update.readOnly
  orders = panelOrders(view)
  if (update.changed) {
    if (update.submitted === 'select_tile') tab = orders.some(o => o.type === 'plant') ? 'vine' : 'estate'
    if (update.submitted !== 'page') selection = undefined
    group = ''
    notice = ''
  }
  const newPhase = view.phase !== update.previous?.phase
  if (update.scopeChanged || newPhase || view.active_speaker_id !== update.previous?.active_speaker_id) {
    const own = state.seats.find(p => p.id === view.viewer_id)
    estateIndex = (view.phase === 'castle' ? state.seats[state.active]?.estate : own?.estate ?? state.seats[state.active]?.estate) ?? 0
    if (newPhase && view.phase === 'play') tab = 'market'
  }
  render()
  scheduler.schedule(update.scopeChanged ? null : data.presentation, data.speed)
}, error => {
  notice = error
  renderOrders()
})

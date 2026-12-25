/** 公国牌桌。按宿主的席位投影绘制地图、仓库与郡县，通过公开位置索引连接点选和合法行动。 */
'use strict'

const colors = ['黑', '黄', '橙', '绿', '蓝', '红']
const grapeColors = ['#44364b', '#ad8f24', '#b86527', '#557d43', '#476c89', '#9c4551']
const terrain = {r:'城堡', e:'矿区', b:'水域', t:'城镇', g:'牧场', y:'修道院'}
const marketNames = ['一号补给区','二号补给区','三号补给区','四号补给区','五号补给区','六号补给区','黑市','葡萄园补给区','葡萄商店','旅店']
let view, state, readOnly = true
let chosenDie = 0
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
  if (!readOnly && orders.some(o => (!chosenDie || o.die===chosenDie) && matches(o,key))) item.classList.add('legal')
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
  notice = ''
  renderOrders()
}
function renderHeader() {
  const phase = view.phase, active = state.seats?.[state.active]
  $('mode').textContent = state.mode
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
  if (active && state.round) {
    for (const index of [1,2]) {
      const face = die(active.dice[index-1],active.used[index-1])
      if (readOnly || !orders.some(o=>o.die===index)) { dice.append(face); continue }
      const filter = button('die-filter','',()=>{
        chosenDie = chosenDie===index ? 0 : index
        group='';selection=undefined;render()
      })
      filter.setAttribute('aria-label','按第 '+index+' 颗骰子筛选 · '+face.title)
      filter.setAttribute('aria-pressed', String(chosenDie===index))
      filter.append(face); dice.append(filter)
    }
    dice.append(el('small','','白骰'),die(state.white,false,true))
  }
}
function renderTabs() {
  const tabs = $('tabs')
  tabs.replaceChildren()
  if (!state.estates.length || view.phase === 'map') return
  const available = [['estate','公国领地']]
  if (state.round) available.push(['market','补给区'])
  if ((state.flags ?? []).includes('葡萄园')) available.push(['vine','葡萄园'])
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
  hero.append(el('div','hero-title','选择公国版图'))
  hero.append(el('p','','点击版图查看，再确认使用。'))
  root.append(hero)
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
// 版图中心只供本地贴图使用。1–30 号共用普通领地布局。
const boardCenters = {
  "30": [[200,58],[300,58],[400,58],[500,58],[150,145],[250,145],[350,145],[450,145],[550,145],[100,231],[200,231],[300,231],[400,231],[500,231],[600,231],[50,318],[150,318],[250,318],[350,318],[450,318],[550,318],[650,318],[100,404],[200,404],[300,404],[400,404],[500,404],[600,404],[150,491],[250,491],[350,491],[450,491],[550,491],[200,578],[300,578],[400,578],[500,578]],
  "31": [[250,203],[343,203],[436,203],[529,203],[808,203],[901,203],[994,203],[1087,203],[203,283],[296,283],[389,283],[482,283],[575,283],[761,283],[854,283],[947,283],[1040,283],[1133,283],[157,363],[250,363],[343,363],[436,363],[529,363],[622,363],[715,363],[808,363],[901,363],[994,363],[1087,363],[1180,363],[110,443],[203,443],[296,443],[389,443],[482,443],[575,443],[668,443],[761,443],[854,443],[947,443],[1040,443],[1133,443],[1226,443],[157,523],[250,523],[343,523],[436,523],[529,523],[622,523],[715,523],[808,523],[901,523],[994,523],[1087,523],[1180,523],[203,603],[296,603],[389,603],[482,603],[575,603],[761,603],[854,603],[947,603],[1040,603],[1133,603],[250,683],[343,683],[436,683],[529,683],[808,683],[901,683],[994,683],[1087,683]],
  "32": [[477,68],[570,68],[663,68],[756,68],[849,68],[942,68],[1035,68],[244,148],[337,148],[523,148],[616,148],[709,148],[802,148],[895,148],[988,148],[1081,148],[198,229],[291,229],[384,229],[477,229],[756,229],[942,229],[1128,229],[151,309],[244,309],[430,309],[523,309],[616,309],[709,309],[802,309],[895,309],[988,309],[1174,309],[291,390],[384,390],[477,390],[756,390],[942,390],[1035,390],[1128,390],[151,470],[244,470],[430,470],[523,470],[616,470],[709,470],[802,470],[895,470],[988,470],[1174,470],[198,550],[291,550],[384,550],[477,550],[756,550],[942,550],[1128,550],[244,631],[337,631],[523,631],[616,631],[709,631],[802,631],[895,631],[988,631],[1081,631],[477,711],[570,711],[663,711],[756,711],[849,711],[942,711],[1035,711]],
  "33": [[375,220],[515,220],[711,220],[851,220],[991,220],[1131,220],[305,340],[445,340],[585,340],[781,340],[921,340],[1061,340],[1201,340],[375,460],[515,460],[851,460],[991,460],[1131,460],[222,655],[362,655],[708,655],[848,655],[988,655],[1128,655],[153,777],[293,777],[638,777],[778,777],[918,777],[1058,777],[1198,777],[83,898],[223,898],[708,898],[848,898],[988,898],[1128,898]],
  "34": [[458,94],[618,94],[785,94],[925,94],[1065,94],[1205,94],[371,218],[547,218],[777,270],[999,270],[302,340],[442,340],[618,340],[372,465],[512,465],[929,475],[1069,475],[785,511],[278,599],[715,630],[855,630],[1029,637],[430,658],[570,658],[75,785],[215,785],[355,785],[495,785],[750,785],[926,785],[1066,785],[1206,785],[145,905],[285,905],[425,905],[997,905],[1137,905]]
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
    const [x,y] = boardCenters[Math.max(30, e.map)][i]
    const [land,dieValue] = site, n = e.cells[i], info = pieceInfo(n)
    const title = (i+1)+'号 '+terrain[land]+' · '+dieValue+'点' + (n ? ' · '+info.name : '')
    const node = el('button','hex')
    node.type = 'button'
    node.style.left = (x/w*100)+'%'
    node.style.top = (y/h*100)+'%'
    const shield = (e.shields ?? []).find(([loc]) => loc === i)?.[1]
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
    const awards=state.awards.slice(0,(state.flags ?? []).includes('边境哨所')?7:6)
    root.append(el('p','stock-foot','剩余奖励板块　'+awards.map((used,i)=>names[i]+'×'+(2-used)).join('　')))
  }
}
function vineyard(root,e) {
  const plot=el('div','vine-plot')
  ;(state.vine_spaces ?? []).forEach(([face,...halves],i)=>{
    const n=e.vines?.[i], a=n ? Math.floor((n-80)/6) : 0, b=n ? (n-80)%6 : 0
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
  root.append(el('p','stock-foot','葡萄藤奖励　'+((e.vine_tokens ?? []).map((n,i)=>n?colors[i]+' ×'+n:'').filter(Boolean).join('、')||'无')))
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
  // 翻页不消耗骰子，筛选时仍需保留其他行动页的入口。
  let available=chosenDie ? orders.filter(o=>o.type==='page' || o.die===chosenDie) : orders
  if (selection) available=available.filter(o=>selection.action ? o.type===selection.action.type && o.label===selection.action.label : matches(o,selection.key))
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
    item.disabled=panel.busy
    item.setAttribute('aria-pressed', String(panel.choice === o.label))
    filters.append(item)
  }
  if (!readOnly) for (const o of available) {
    if (group && o.type!==group) continue
    const item=button('order'+(o.type==='begin'?' primary':''),undefined,()=>submit(o))
    item.dataset.actionType=o.type
    item.disabled=panel.busy
    item.setAttribute('aria-pressed', String(panel.choice === o.label))
    if (o.art) item.append(imageOf(o.art))
    item.append(el('span','',o.label+(o.reward ? ' · 完成区域 +'+o.reward+' 分（含阶段奖）' : '')))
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
  orders = readOnly ? [] : panelOrders(view)
  if (update.changed) {
    if (update.submitted === 'select_tile') tab = orders.some(o => o.type === 'plant') ? 'vine' : 'estate'
    chosenDie = 0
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

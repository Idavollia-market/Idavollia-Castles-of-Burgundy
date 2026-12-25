//! 从公开桌面和有权查看的售货记录构造投影。供应袋、未翻的货物和郡县牌库不进入模型或面板。
use super::{
    actions::{Offer, Op, Source, group_name},
    state::*,
    tile::*,
};
use plugin_sdk::{CueBuilder, PresentationBuilder, abi::*};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn motion(events: &[GameEvent]) -> Option<Presentation> {
    let last = events.last()?;
    let mut p = PresentationBuilder::new(format!("burgundy-{}", last.seq));
    for e in events {
        let q = &e.payload;
        if let (Some(from), Some(to), Some(art)) =
            (q["from"].as_str(), q["to"].as_str(), q["asset"].as_str())
        {
            p.push(
                CueBuilder::new(MotionKind::Move)
                    .from(BoardAnchor::instance(from))
                    .to(BoardAnchor::instance(to))
                    .card_asset(art)
                    .title(q["label"].as_str().unwrap_or("移动板块")),
            );
        } else if e.event_type == "dice_rolled" {
            p.next_group().push(
                CueBuilder::new(MotionKind::Roll)
                    .to(BoardAnchor::zone("dice"))
                    .title("新一轮掷骰")
                    .result(q["white"].to_string()),
            );
        }
    }
    p.build()
}
impl Game {
    pub(super) fn estate_total(&self, id: usize) -> u16 {
        self.players
            .iter()
            .filter(|p| p.estate == id)
            .map(|p| p.points)
            .sum::<u16>()
            + self.estates[id].team_end_bonus
    }
    fn prompt(&self) -> String {
        if self.selection.is_some() {
            return "为所选板块选择落点".into();
        }
        if let Some(t) = self.tasks.last() {
            return match t {
                Task::Bonus(b) => b.name(),
                Task::Store(..) => "为领取的板块选择仓位",
                Task::Ship => "选择商船装货的补给区",
                Task::SecondPort(_) => "可从相邻补给区再次装货",
                Task::Load { .. } => "为剩余仓位选择货物",
                Task::SoloExchange => "可用五件货物交换黑背万能片",
                Task::PayGoods(_) => "选择交付的货物",
                Task::PointWindow => "可用银币购买胜利分",
                Task::Tribute(_) => "先为盾徽纳贡，再领取矿井收入",
                Task::ShieldGoods => "选择从全部补给区领取的货物",
                Task::Direct(_) => "领取板块并直接放入领地",
                Task::VinePair(..) => "安排两项葡萄园奖励的顺序",
                Task::VineAward => "选择葡萄藤奖励标记",
                Task::WildAnimal(_) => "为鹅选择一类牲畜计分",
                Task::ChooseEffect(_) => "选择先结算的效果",
                _ => "结算奖励",
            }
            .into();
        }
        match self.stage {
            Stage::Map => "选择公国版图",
            Stage::Castle => "选择起始城堡",
            Stage::Play => "使用骰子经营领地",
            Stage::Upkeep => "阶段结算",
            Stage::Over => "终局",
        }
        .into()
    }
    pub fn public(&self) -> Value {
        let estates: Vec<Value> = self.estates.iter().enumerate().map(|(i,e)| {
            let mut estate = json!({
                "name": self.estate_name(i), "map": e.map, "cells": e.cells, "store": e.store,
                "workers": e.workers, "silver": e.silver, "goods": e.goods, "score": self.estate_total(i),
                "team_end_bonus": e.team_end_bonus, "sold_count": e.sold.iter().sum::<u8>(),
                "bonuses": e.awards, "border": e.border, "shields": e.shields, "copy": e.copy,
                "route": e.route, "route_sales": e.route_sales, "vines": e.vines, "vine_tokens": e.vine_tokens
            });
            estate.as_object_mut().unwrap().retain(|key, value| match key.as_str() {
                "vines" | "vine_tokens" => self.flag(VINES),
                "shields" | "route" | "route_sales" => !value.as_array().is_some_and(|a| a.is_empty()),
                _ => !value.is_null(),
            });
            estate
        }).collect();
        let mut maps = BTreeMap::new();
        for e in &self.estates {
            maps.entry(e.map).or_insert_with(|| {
                let m = e.layout();
                let cells: Vec<_> = m
                    .sites()
                    .iter()
                    .enumerate()
                    .map(|(i, s)| json!([m.lands()[i] as char, s.die, e.areas[i]]))
                    .collect();
                json!(cells)
            });
        }
        let seats: Vec<_> = self.players.iter().enumerate().map(|(i,p)| json!({
            "id": self.seats[i].actor_id, "name": self.seats[i].display_name, "estate": p.estate,
            "dice": p.dice, "used": p.used, "steps": p.steps, "score": p.points, "store": p.store
        })).collect();
        let bot = self.bot.as_ref().map(|b| json!({
            "board": if self.modifiers & 11 != 0 {36} else {35}, "tier": self.tier,
            "die": b.die, "steps": b.steps, "silver": b.silver, "goods": b.goods,
            "score": if self.stage == Stage::Over {b.final_points()} else {b.score},
            "reserve": b.reserve, "wild_count": b.wild.len(), "duchy": b.duchy, "filled": b.filled,
            "deck_count": b.deck.len(), "counties": b.cards.iter().map(|c|json!({
                "number":c.number, "pieces":c.shown()
            })).collect::<Vec<_>>(), "shields": b.shields, "vines": b.vines, "border": b.borders
        }));
        let vine_spaces: Vec<_> = VINE_SPACES
            .iter()
            .filter(|_| self.flag(VINES))
            .map(|(die, p)| {
                json!([
                    die,
                    [p[0].0, p[0].1, p[0].2.name()],
                    [p[1].0, p[1].1, p[1].2.name()]
                ])
            })
            .collect();
        let mut data = json!({
            "summary": self.summary, "prompt": self.prompt(), "mode": self.mode.name(), "team": self.mode.team(),
            "solo": self.mode.solo(), "active": self.active, "round": self.round, "season": (b'A'+self.phase_number()) as char,
            "target": self.target, "tier": self.tier, "modifiers": self.modifiers,
            "flags": FLAGS.iter().filter(|(f,_)|self.flag(*f)).map(|(_,n)|*n).collect::<Vec<_>>(),
            "white": self.white, "goods_queue": self.current_goods, "track": self.track, "market": self.market,
            "depots": self.depots, "shields": self.shields, "awards": self.awards, "vine_pool": self.vine_pool,
            "estates": estates, "maps": maps, "vine_spaces": vine_spaces, "seats": seats, "bot": bot, "result": self.result
        });
        data.as_object_mut().unwrap().retain(|key, value| {
            !value.is_null()
                && !(matches!(key.as_str(), "flags" | "vine_spaces" | "vine_pool") && value.as_array().is_some_and(|a| a.is_empty()))
                && !(matches!(key.as_str(), "team" | "solo") && value == false)
        });
        data
    }
    pub fn private(&self, v: &ViewerContext) -> Value {
        if self.estates.is_empty() {
            return json!({});
        }
        match v.access {
            ViewerAccess::Player => self
                .seats
                .iter()
                .position(|p| p.actor_id == v.viewer_id)
                .map_or_else(
                    || json!({}),
                    |i| json!({"sold":self.estates[self.players[i].estate].sold}),
                ),
            ViewerAccess::AuthorizedReplay
            | ViewerAccess::AuthorizedSpectator
            | ViewerAccess::GameMaster => {
                json!({"sold_by_estate":self.estates.iter().map(|e|e.sold).collect::<Vec<_>>()})
            }
            _ => json!({}),
        }
    }
    pub fn view(&self, viewer: ViewerContext) -> ProjectedView {
        let phase = self.phase();
        let offers = if viewer.access == ViewerAccess::Player
            && phase.active_speaker_id.as_deref() == Some(&viewer.viewer_id)
        {
            self.choices()
        } else {
            vec![]
        };
        let mut groups: Vec<(&str, Vec<&Offer>)> = vec![];
        for o in &offers {
            if let Some((_, v)) = groups.iter_mut().find(|(k, _)| *k == o.group) {
                v.push(o);
            } else {
                groups.push((o.group, vec![o]));
            }
        }
        let allowed_actions = groups.into_iter().map(|(k,items)| {
            let mut action=AllowedAction{
            action_type: k.into(), label: group_name(k).into(),
            payload_schema: json!({
                "type":"object","additionalProperties":false,"required":["choice"],
                "properties":{"choice":{
                    "type":"string","title":"选择行动","enum":items.iter().map(|o|&o.label).collect::<Vec<_>>(),
                    "x-art":items.iter().map(|o|&o.art).collect::<Vec<_>>(),
                    "x-board-targets":items.iter().map(|o|&o.focus).collect::<Vec<_>>(),
                    "x-board-sources":items.iter().map(|o|o.origin(self)).collect::<Vec<_>>()
                }}
            })
            };
            let field = &mut action.payload_schema["properties"]["choice"];
            let dice:Vec<_> = items.iter().map(|o|match o.op {
                Op::Take(_,pay)|Op::Build(_,_,_,pay)|Op::Plant(_,_,_,_,pay)|Op::Sale(_,pay)|Op::Work(pay) => match pay.source {Source::Die(i)=>i+1,_=>0},
                Op::Change(i,_)=>i+1,
                _=>0
            }).collect();
            if dice.iter().any(|i|*i>0){field["x-dice"]=json!(dice);}
            if k=="build" {
                field["x-region-award"]=json!(items.iter().map(|o|match o.op {
                    Op::Build(r,n,i,_) => self.region_award(self.rack(r)[n],i),
                    Op::Direct(stock,i) => self.region_award(self.stock(stock),i),
                    _=>0
                }).collect::<Vec<_>>());
            }
            if k=="page" {
                action.payload_schema["properties"]["choice"]["x-page-targets"]=json!(items.iter().map(|o|&o.page_targets).collect::<Vec<_>>());
            }
            action
        }).collect();
        // 第一批货物发出后并排挂载贸易账册；窄屏自动纵排，地图在开局、经营和终局之间沿用同一挂载。
        let stage = if self.round > 0 {
            layout(row([
                item(StageComponent::NamedSandboxPanel {
                    panel_id: "map".into(),
                })
                .width(fr(3))
                .height(auto())
                .min_width(520),
                item(StageComponent::NamedSandboxPanel {
                    panel_id: "ledger".into(),
                })
                .width(fr(1))
                .height(auto())
                .min_width(260)
                .max_width(360),
            ]))
        } else {
            layout(
                item(StageComponent::NamedSandboxPanel {
                    panel_id: "map".into(),
                })
                .height(auto()),
            )
        };
        let mut ui = vec![stage];
        let private = self.private(&viewer);
        if let Some(sold) = private.get("sold") {
            ui.push(UiDirective::SecretDrawer {
                entries: vec![SecretEntry {
                    label: "已售货物（1–6 点）".into(),
                    content: sold.to_string(),
                    asset_id: None,
                }],
                press_to_reveal: true,
            });
        }
        ProjectedView {
            room_id: self.room.clone(),
            viewer_id: viewer.viewer_id,
            phase: phase.name,
            phase_seq: 0,
            round_num: phase.round_num,
            floor_mode: phase.floor_mode,
            active_speaker_id: phase.active_speaker_id,
            players: self.seats.clone(),
            public_state: self.public(),
            private_state: private,
            allowed_actions,
            ui_directives: ui,
        }
    }
}

impl Game {
    /// 只提供本席当前报告，跨席标识、旧游标和未知资源一律返回空页。
    pub(crate) fn report(&self, v: &ViewerContext, query: AgentQuery) -> Option<AgentQueryResult> {
        if v.access != ViewerAccess::Player {return None;}
        let p = self.seats.iter().position(|s| s.actor_id==v.viewer_id)?;
        let key = "duchy";
        let id = format!("{key}-{p}");
        let title = "领地建设手册";
        Some(match query {
            AgentQuery::Describe => AgentQueryResult::Description { resources: vec![ResourceDescriptor {
                key:key.into(),label:title.into(),description:"个人与共享仓库板块效果、各区域待建格和当前阶段奖励".into()
            }] },
            AgentQuery::List { resource, cursor, limit } => AgentQueryResult::List {
                items: if resource==key && cursor.is_none() && limit>0 {
                    vec![ResourceSummary {id,title:title.into(),summary:"个人与共享仓库板块效果、各区域待建格和当前阶段奖励".into()}]
                } else {vec![]}, next:None
            },
            AgentQuery::Get { resource, id: requested, cursor, limit } => AgentQueryResult::Detail {
                items: if resource==key && requested==id && cursor.is_none() && limit>0 {
                    let content = self.report_text(p);
                    vec![ResourceChunk {id,title:title.into(),content}]
                } else {vec![]}, next:None
            }
        })
    }

    fn report_text(&self, p: usize) -> String {
        let Some(estate)=self.estates.get(self.players[p].estate) else {return "请先选择起始领地。".into()};
        let mut notes=vec![format!("本阶段完成区域额外得 {} 分。以下为本席可见仓库。",self.season_points())];
        for tile in self.players[p].store.iter().chain(&estate.store).filter(|t|t.0!=0) {
            notes.push(format!("{}：{}",tile.name(),tile.detail()));
        }
        let mut areas = BTreeMap::<u8,Vec<String>>::new();
        let map=estate.layout();
        for (i,_) in estate.cells.iter().enumerate().filter(|(_,t)| t.0==0) {
            areas.entry(estate.areas[i]).or_default().push(format!("{}({}点)",i+1,map.sites()[i].die));
        }
        for (area, sites) in areas {
            notes.push(format!("区域{area} 待建格 {}",sites.join("、")));
        }
        notes.join("\n")
    }
}

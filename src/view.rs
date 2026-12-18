//! 从公开桌面和有权查看的售货记录构造投影。供应袋、未翻的货物和郡县牌库不进入模型或面板。
use super::{
    actions::{Offer, group_name},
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
fn card(
    art: String,
    label: String,
    detail: Option<String>,
    anchor: Option<String>,
    pick: Option<TablePick>,
) -> TableCard {
    TableCard {
        instance_id: anchor,
        asset_id: art,
        alt: label.clone(),
        caption: Some(label),
        detail,
        detail_placement: None,
        face_down: false,
        pick,
    }
}
fn zone(id: &str, label: String, slot: TableSlot, cards: Vec<TableCard>) -> TableZone {
    TableZone {
        id: id.into(),
        slot,
        label,
        when_field: None,
        count: None,
        order_field: None,
        cards,
        drops: None,
        tokens: None,
    }
}
fn stock_card(t: Tile, anchor: String) -> TableCard {
    card(
        t.art(),
        t.name(),
        Some(t.detail().into()),
        Some(anchor),
        None,
    )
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
            Stage::Mode => "选择玩法",
            Stage::Options => "设置扩展与难度",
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
    fn reference(&self, id: usize) -> TableCard {
        let e = &self.estates[id];
        let m = e.layout();
        let fields = e
            .cells
            .iter()
            .enumerate()
            .filter(|(_, t)| t.0 != 0)
            .map(|(i, t)| format!("{} {}", i + 1, t.name()))
            .collect::<Vec<_>>()
            .join("、");
        let shelves = e
            .store
            .iter()
            .map(|t| t.name())
            .collect::<Vec<_>>()
            .join("、");
        card(
            format!("board_{}", m.0),
            format!("{}领地 · {} 号版图", self.estate_name(id), e.map),
            Some(format!(
                "已建设：{fields}。领地仓：{shelves}。银币 {}，工人 {}，货物（1–6 点）{:?}",
                e.silver, e.workers, e.goods
            )),
            None,
            None,
        )
    }
    fn table(&self, offers: &[Offer]) -> UiDirective {
        let seats = self
            .seats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let p = &self.players[i];
                let mut shown = vec![];
                if let Some(e) = self.estates.get(p.estate) {
                    if self.players.iter().position(|a| a.estate == p.estate) == Some(i) {
                        if let Some(j) = e.last_placed {
                            let t = e.cells[j];
                            let mut c = stock_card(t, format!("estate-{}-{j}", p.estate));
                            c.caption = Some(format!("{}号 {}", j + 1, t.name()));
                            shown.push(c);
                        }
                        let mut storage = card(
                            "tile_1".into(),
                            "领地仓".into(),
                            Some(
                                e.store
                                    .iter()
                                    .map(|t| t.name())
                                    .collect::<Vec<_>>()
                                    .join("、"),
                            ),
                            Some(format!("store-{}", p.estate)),
                            None,
                        );
                        storage.caption = Some(format!(
                            "仓位 {} 格",
                            e.store.iter().map(|t| t.size()).sum::<usize>()
                        ));
                        shown.push(storage);
                    }
                    if self.mode.team() {
                        shown.push(card(
                            "tile_1".into(),
                            "个人仓".into(),
                            Some(
                                p.store
                                    .iter()
                                    .map(|t| t.name())
                                    .collect::<Vec<_>>()
                                    .join("、"),
                            ),
                            Some(format!("personal-{i}")),
                            None,
                        ));
                    }
                }
                TableSeat {
                    actor_id: s.actor_id.clone(),
                    status: format!(
                        "{} 分 · 航位 {} · 骰 {}{} / {}{}",
                        p.points,
                        p.steps,
                        p.dice[0],
                        if p.used[0] { "已用" } else { "" },
                        p.dice[1],
                        if p.used[1] { "已用" } else { "" }
                    ),
                    badges: vec![],
                    dimmed: false,
                    concealed: 0,
                    back_asset: None,
                    token_asset: None,
                    shown,
                    tokens: None,
                }
            })
            .collect();
        let mut zones = vec![];
        if !self.estates.is_empty() {
            let mut refs = Vec::new();
            for (i, e) in self.estates.iter().enumerate() {
                refs.push(self.reference(i));
                if !e.route.is_empty() {
                    let sold = e
                        .route_sales
                        .iter()
                        .map(|n| (n + 1).to_string())
                        .collect::<Vec<_>>()
                        .join("、");
                    for (k, n) in e.route.iter().enumerate() {
                        refs.push(card(
                            format!("route_{n}"),
                            format!("{} · 商路 {}", self.estate_name(i), k + 1),
                            Some(format!("已按从左至右的顺序放入：{sold}")),
                            None,
                            None,
                        ));
                    }
                }
                if self.flag(VINES) {
                    let vines = e
                        .vines
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| t.0 != 0)
                        .map(|(j, t)| format!("{}格 {}", j + 1, t.name()))
                        .collect::<Vec<_>>()
                        .join("、");
                    refs.push(card(
                        "vineyard".into(),
                        format!("{} · 葡萄园", self.estate_name(i)),
                        Some(format!(
                            "种植：{vines}。黑、黄、橙、绿、蓝、红标记 {:?}。",
                            e.vine_tokens
                        )),
                        None,
                        None,
                    ));
                }
            }
            if let Some(bot) = &self.bot {
                let visible = |ts: &[Tile]| {
                    ts.iter()
                        .map(|t| if t.0 == 0 { "空格".into() } else { t.name() })
                        .collect::<Vec<_>>()
                        .join("、")
                };
                refs.push(card(
                    format!("board_{}", if self.modifiers & 11 == 0 { 35 } else { 36 }),
                    "Châteauma 公国".into(),
                    Some(format!(
                        "{} 分，银币 {}，货物 {:?}。公国：{}。储备：{}，黑背 {} 块。",
                        if self.stage == Stage::Over {
                            bot.final_points()
                        } else {
                            bot.score
                        },
                        bot.silver,
                        bot.goods,
                        visible(&bot.duchy),
                        visible(&bot.reserve),
                        bot.wild.len()
                    )),
                    None,
                    None,
                ));
                for c in &bot.cards {
                    refs.push(card(
                        format!("county_{}", c.number),
                        format!("郡县 {}", c.number),
                        Some(visible(&c.shown())),
                        None,
                        None,
                    ));
                }
            }
            zones.push(zone(
                "duchies",
                "领地及仓库".into(),
                TableSlot::Reference,
                refs,
            ));
        }
        if self.round > 0 {
            for (d, row) in self.market.iter().enumerate() {
                let mut cards = row
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.0 != 0)
                    .map(|(i, &t)| stock_card(t, format!("stock-{d}-{i}")))
                    .collect::<Vec<_>>();
                if let Some(shields) = self.shields.get(d) {
                    cards.extend(shields.iter().enumerate().map(|(i, &n)| {
                        card(
                            format!("shield_{n}"),
                            format!("盾徽 {n}"),
                            Some(super::tile_text::SHIELD_TEXT[n as usize].into()),
                            Some(format!("shield-{d}-{i}")),
                            None,
                        )
                    }));
                }
                if !cards.is_empty() || d < 6 {
                    let mut label = Self::market_name(d);
                    if d < 6 {
                        let goods: Vec<_> = self.depots[d]
                            .iter()
                            .enumerate()
                            .filter(|(_, n)| **n > 0)
                            .map(|(i, n)| format!("{}点×{n}", i + 1))
                            .collect();
                        if !goods.is_empty() {
                            label.push_str(&format!(" · 货物 {}", goods.join("、")));
                        }
                        if !self.shields[d].is_empty() {
                            label.push_str(&format!(" · 盾徽 {:?}", self.shields[d]));
                        }
                    }
                    zones.push(zone(&format!("depot-{d}"), label, TableSlot::Pile, cards));
                }
            }
            zones.push(zone(
                "dice",
                format!(
                    "白骰 {} · 本阶段待发货物 {:?}",
                    self.white,
                    self.current_goods.iter().map(|v| v + 1).collect::<Vec<_>>()
                ),
                TableSlot::Center,
                vec![],
            ));
        }
        if !offers.is_empty() {
            let cards = offers
                .iter()
                .map(|o| {
                    card(
                        o.art.clone(),
                        o.label.clone(),
                        None,
                        None,
                        Some(TablePick {
                            action_type: o.group.into(),
                            field: "choice".into(),
                            value: json!(o.label),
                            requires: vec![],
                            target_ids: vec![],
                            primary: true,
                            await_drop: None,
                            hint: None,
                            confirm: Some(true),
                        }),
                    )
                })
                .collect();
            zones.push(zone("choices", self.prompt(), TableSlot::Choices, cards));
        }
        UiDirective::TableScene {
            center_note: None,
            seats,
            zones,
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
                    "x-board-targets":items.iter().map(|o|&o.focus).collect::<Vec<_>>(),
                    "x-board-sources":items.iter().map(|o|o.origin(self)).collect::<Vec<_>>()
                }}
            })
            };
            if k=="page" {
                action.payload_schema["properties"]["choice"]["x-page-targets"]=json!(items.iter().map(|o|&o.page_targets).collect::<Vec<_>>());
            }
            action
        }).collect();
        let mut ui = vec![UiDirective::NamedSandboxPanel {
            panel_id: "map".into(),
        }];
        let mut children = Vec::new();
        // 第一批货物发出后开放账册；地图在开局、经营和终局之间沿用同一挂载。
        if self.round > 0 {
            children.push(UiDirective::NamedSandboxPanel {
                panel_id: "ledger".into(),
            });
        }
        children.push(self.table(&offers));
        if !offers.is_empty() {
            children.push(UiDirective::ActionBar);
        }
        ui.push(UiDirective::Row { children });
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

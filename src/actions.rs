//! 当前席位的合法动作枚举。标准牌桌、沙盒、AI、校验与兜底共用同一份候选。
use super::{state::*, tile::*};
use plugin_sdk::abi::*;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Source {
    Die(usize),
    Bonus,
    Black,
    Monastery,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pay {
    pub source: Source,
    pub workers: u16,
}
impl Pay {
    fn text(self, g: &Game) -> String {
        let s = match self.source {
            Source::Die(i) => format!(
                "骰{}·{}点",
                "①②".chars().nth(i).unwrap(),
                g.players[g.active].dice[i]
            ),
            Source::Bonus => "奖励".into(),
            Source::Black => "2 银币".into(),
            Source::Monastery => "修道院六".into(),
        };
        if self.workers == 0 {
            s
        } else {
            format!("{s}＋{}工人", self.workers)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Op {
    Mode(Mode),
    Begin,
    Toggle(u16),
    Preset(u16),
    Tier(usize),
    Modifier(u8),
    Target(u16),
    Map(u8),
    Start(usize),
    Take(Stock, Pay),
    Build(Rack, usize, usize, Pay),
    Plant(Rack, usize, usize, bool, Pay),
    Sale(usize, Pay),
    Work(Pay),
    Keep(Rack),
    Drop(Rack, usize),
    End,
    Skip,
    Port(usize),
    Load(usize),
    ShieldGoods(usize),
    Exchange(usize),
    PayGood(usize),
    Direct(Stock, usize),
    Animal(usize),
    Order(bool),
    FirstEffect(usize),
    Page(usize),
    Select(Selection),
    CancelSelection,
    Token(usize),
    Building(Tile),
    PayPoints(u16),
    BuyWorkers,
    Shield {
        port: usize,
        index: usize,
        cell: usize,
        workers: u16,
    },
    Change(usize, u8),
    Copy(usize),
    Tribute(u8, u8),
    Recover,
}
#[derive(Clone, Debug)]
pub(super) struct Offer {
    pub op: Op,
    pub group: &'static str,
    pub label: String,
    pub art: String,
    pub focus: String,
    pub rank: i16,
    pub page_targets: Vec<String>,
}
impl Offer {
    pub fn action(&self) -> GameAction {
        GameAction {
            action_type: self.group.into(),
            payload: json!({"choice":self.label}),
            client_req_id: None,
            expected_phase_seq: None,
        }
    }
    pub fn origin(&self, g: &Game) -> String {
        match self.op {
            Op::Build(r, k, ..) | Op::Plant(r, k, ..) | Op::Drop(r, k) => {
                format!("{}-{k}", g.rack_anchor(r))
            }
            Op::Direct(Stock(d, i), _) => format!("stock-{d}-{i}"),
            Op::Shield { port, index, .. } => format!("shield-{port}-{index}"),
            Op::Sale(k, _) | Op::PayGood(k) | Op::ShieldGoods(k) | Op::Load(k) => {
                format!("goods-{k}")
            }
            _ => String::new(),
        }
    }
}
fn add(
    v: &mut Vec<Offer>,
    op: Op,
    group: &'static str,
    label: impl Into<String>,
    art: impl Into<String>,
    focus: impl Into<String>,
    rank: i16,
) {
    v.push(Offer {
        op,
        group,
        label: label.into(),
        art: art.into(),
        focus: focus.into(),
        rank,
        page_targets: Vec::new(),
    });
}
pub(super) fn group_name(g: &str) -> &'static str {
    match g {
        "page" => "其他行动",
        "select_tile" => "选择板块",
        "cancel_selection" => "重选板块",
        "mode" => "玩法",
        "configure" => "开局设置",
        "begin" => "开始设置领地",
        "map" => "选择领地",
        "start" => "起始城堡",
        "take" => "领取板块",
        "build" => "建设领地",
        "plant" => "种植葡萄",
        "sale" => "出售货物",
        "workers" => "招募工人",
        "buy" => "购买板块",
        "store" => "选择仓位",
        "drop" => "腾出仓位",
        "end" => "结束回合",
        "skip" => "放弃奖励",
        "port" => "选择补给区",
        "goods" => "选择货物",
        "exchange" => "交换万能片",
        "reward" => "领取奖励",
        "shield" => "盾徽",
        "adjust" => "调整骰子",
        "tribute" => "支付贡金",
        "target" => "单人目标",
        "recover" => "取回城堡",
        _ => "行动",
    }
}
impl Game {
    pub fn choices(&self) -> Vec<Offer> {
        let mut v = vec![];
        match self.stage {
            Stage::Mode => {
                let n = self.players.len();
                let mut modes = vec![];
                if n >= 2 {
                    modes.push(Mode::Individual);
                }
                if n == 1 {
                    modes.extend([Mode::SoloBasic, Mode::SoloAdvanced]);
                }
                if n == 4 {
                    modes.extend([Mode::TeamBasic, Mode::TeamAdvanced]);
                }
                if n < 4 {
                    modes.push(Mode::Automa);
                }
                for m in modes {
                    let art = if m == Mode::Automa {
                        "board_35".into()
                    } else if m.board() > 1 {
                        format!("board_{}", m.board())
                    } else {
                        "cover".into()
                    };
                    add(&mut v, Op::Mode(m), "mode", m.name(), art, "setup", 1);
                }
            }
            Stage::Options => {
                add(
                    &mut v,
                    Op::Begin,
                    "begin",
                    "按当前设置开局",
                    "tile_1",
                    "setup",
                    0,
                );
                let edition = self.flags & CHINESE_TEAM;
                let all =
                    (self.supported() & !(LINK_CASTLE | REDUCED_VINES | CHINESE_TEAM)) | edition;
                for (f, n) in [(edition, "仅基础组件"), (all, "启用本模式的全部扩展组件")]
                {
                    if f != self.flags {
                        add(&mut v, Op::Preset(f), "configure", n, "cover", "setup", 1);
                    }
                }
                for (f, n) in FLAGS {
                    if self.supported() & f != 0 {
                        add(
                            &mut v,
                            Op::Toggle(f),
                            "configure",
                            format!("{}{}", if self.flag(f) { "关闭" } else { "启用" }, n),
                            "cover",
                            "setup",
                            2,
                        );
                    }
                }
                if self.mode.solo() {
                    for t in (5..=100).step_by(5) {
                        if t != self.target {
                            add(
                                &mut v,
                                Op::Target(t),
                                "target",
                                format!("初始目标 {t} 分"),
                                "tile_1",
                                "setup",
                                3,
                            );
                        }
                    }
                }
                if self.mode == Mode::Automa {
                    for (i, n) in ["入门", "普通", "困难"].iter().enumerate() {
                        if i != self.tier {
                            add(
                                &mut v,
                                Op::Tier(i),
                                "configure",
                                format!("郡县得分：{n}"),
                                "county_1",
                                "setup",
                                2,
                            );
                        }
                    }
                    for (i, n) in [
                        "A · 预填五格",
                        "B · 三枚起始板块",
                        "C · 自动机先手",
                        "D · 额外行动格",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let b = 1 << i;
                        add(
                            &mut v,
                            Op::Modifier(b),
                            "configure",
                            format!(
                                "{}修正 {n}",
                                if self.modifiers & b == 0 {
                                    "启用"
                                } else {
                                    "关闭"
                                }
                            ),
                            "board_36",
                            "setup",
                            2,
                        );
                    }
                }
            }
            Stage::Map => {
                for n in (1..=30).chain([0]) {
                    add(
                        &mut v,
                        Op::Map(n),
                        "map",
                        if n == 0 {
                            "随机领地".into()
                        } else {
                            format!("领地 {n:02}")
                        },
                        if n == 0 {
                            "cover".into()
                        } else {
                            format!("board_{n}")
                        },
                        "setup",
                        1,
                    );
                }
            }
            Stage::Castle => {
                let m = self.estate().layout();
                for i in m.starts(self.flag(CHINESE_TEAM)) {
                    add(
                        &mut v,
                        Op::Start(i),
                        "start",
                        format!("起始城堡 · {}", m.cell_name(i)),
                        "tile_1",
                        self.cell_anchor(i),
                        if i == 18 { 0 } else { 1 },
                    );
                }
            }
            Stage::Play | Stage::Upkeep => {
                if let Some(task) = self.tasks.last() {
                    self.task_options(task, &mut v);
                } else if self.stage == Stage::Play {
                    self.die_options(None, &mut v);
                    if self.players[self.active].used == [true, true] {
                        add(&mut v, Op::End, "end", "结束本回合", "tile_1", "turn", 30);
                    }
                }
                if self.selection.is_none()
                    && self.stage == Stage::Play
                    && self.tasks.last().is_none_or(|t| {
                        matches!(
                            t,
                            Task::Bonus(_) | Task::Ship | Task::SecondPort(_) | Task::Direct(_)
                        )
                    })
                {
                    self.extra_options(&mut v);
                }
            }
            Stage::Over => {}
        }
        if self.selection.is_some() {
            v.retain(|o| matches!(o.op, Op::Build(..) | Op::Plant(..) | Op::Direct(..)));
            add(
                &mut v,
                Op::CancelSelection,
                "cancel_selection",
                "重新选择板块",
                "tile_1",
                "turn",
                80,
            );
        }
        v.sort_by_key(|o| o.rank);
        // 大仓库和共享版图会产生许多「骰子 × 板块 × 落点」组合。每页只投递一组完整动作，
        // 其余页保留位置索引，使直接点击任一合法位置仍能抵达对应动作。
        const PAGE_SIZE: usize = 40;
        if v.len() <= PAGE_SIZE || !matches!(self.stage, Stage::Play | Stage::Upkeep) {
            return v;
        }
        let pages = v.len().div_ceil(PAGE_SIZE);
        let current = self.action_page.min(pages - 1);
        let mut navigation = Vec::new();
        for (i, page) in v.chunks(PAGE_SIZE).enumerate() {
            if i == current {
                continue;
            }
            let mut targets = std::collections::BTreeSet::new();
            for o in page {
                targets.insert(o.focus.clone());
                let origin = o.origin(self);
                if !origin.is_empty() {
                    targets.insert(origin);
                }
            }
            add(
                &mut navigation,
                Op::Page(i),
                "page",
                format!("行动第 {} / {pages} 页", i + 1),
                "tile_1",
                "pages",
                90,
            );
            navigation.last_mut().unwrap().page_targets = targets.into_iter().collect();
        }
        let mut page: Vec<_> = v
            .into_iter()
            .skip(current * PAGE_SIZE)
            .take(PAGE_SIZE)
            .collect();
        page.extend(navigation);
        page
    }
    pub fn cell_anchor(&self, i: usize) -> String {
        format!("estate-{}-{i}", self.estate_id())
    }
    pub fn rack_anchor(&self, r: Rack) -> String {
        match r {
            Rack::Own => format!("personal-{}", self.active),
            Rack::Shared => format!("store-{}", self.estate_id()),
        }
    }
    fn distance(&self, face: u8, need: u8, free: u8) -> u16 {
        let d = face.abs_diff(need);
        let d = d.min(6 - d).saturating_sub(free);
        u16::from(if self.mon(8) { d.div_ceil(2) } else { d })
    }
    fn pays(&self, need: &[u8], adjust: u8, b: Option<Bonus>) -> Vec<Pay> {
        let p = &self.players[self.active];
        let dice: Vec<(Source, u8)> = if let Some(b) = b {
            vec![(
                Source::Bonus,
                if b == Bonus::White { self.white } else { 0 },
            )]
        } else {
            (0..2)
                .filter(|&i| !p.used[i])
                .map(|i| (Source::Die(i), p.dice[i]))
                .collect()
        };
        dice.into_iter()
            .filter_map(|(s, face)| {
                let workers = if need.is_empty() || face == 0 {
                    0
                } else {
                    need.iter()
                        .map(|&n| self.distance(face, n, adjust))
                        .min()
                        .unwrap_or(0)
                };
                (workers <= self.estate().workers).then_some(Pay { source: s, workers })
            })
            .collect()
    }
    fn die_options(&self, b: Option<Bonus>, v: &mut Vec<Offer>) {
        let free = b.is_none() || matches!(b, Some(Bonus::Any | Bonus::Castle | Bonus::White));
        let e = self.estate();
        let layout = e.layout();
        if free || b == Some(Bonus::Place) {
            for rack in [Rack::Shared, Rack::Own] {
                for (k, &t) in self.rack(rack).iter().enumerate() {
                    let which = Selection::Stored(rack, k);
                    if self.selection.is_some_and(|s| s != which) {
                        continue;
                    }
                    if self.selection.is_none()
                        && e.store.len() + self.players[self.active].store.len() > 5
                    {
                        let possible = if t.grapes().is_some() {
                            VINE_SPACES.iter().enumerate().any(|(i, (die, _))| {
                                self.can_plant(i) && !self.pays(&[*die], 0, b).is_empty()
                            })
                        } else {
                            let adjust = self.build_adjust(t);
                            layout.sites().iter().enumerate().any(|(i, s)| {
                                self.can_place(t, i) && !self.pays(&[s.die], adjust, b).is_empty()
                            })
                        };
                        if possible {
                            add(
                                v,
                                Op::Select(which),
                                "select_tile",
                                format!("选择{}第{}格的{}", rack.name(), k + 1, t.name()),
                                t.art(),
                                format!("{}-{k}", self.rack_anchor(rack)),
                                1,
                            );
                        }
                        continue;
                    }
                    if let Some((a, z)) = t.grapes() {
                        for (i, (die, _)) in VINE_SPACES.iter().enumerate() {
                            if !self.can_plant(i) {
                                continue;
                            }
                            for pay in self.pays(&[*die], 0, b) {
                                for flip in [false, true] {
                                    if flip && a == z {
                                        continue;
                                    }
                                    add(
                                        v,
                                        Op::Plant(rack, k, i, flip, pay),
                                        "plant",
                                        format!(
                                            "{} · {}{} {} → 葡萄园 {}{}",
                                            pay.text(self),
                                            rack.name(),
                                            k + 1,
                                            t.name(),
                                            i + 1,
                                            if flip { " 翻转" } else { " 正向" }
                                        ),
                                        t.art(),
                                        format!("vine-{}-{i}", self.estate_id()),
                                        2 + pay.workers as i16,
                                    );
                                }
                            }
                        }
                    } else {
                        for (i, s) in layout.sites().iter().enumerate() {
                            if !self.can_place(t, i) {
                                continue;
                            }
                            for pay in self.pays(&[s.die], self.build_adjust(t), b) {
                                add(
                                    v,
                                    Op::Build(rack, k, i, pay),
                                    "build",
                                    format!(
                                        "{} · {}{} {} → {}",
                                        pay.text(self),
                                        rack.name(),
                                        k + 1,
                                        t.name(),
                                        layout.cell_name(i)
                                    ),
                                    t.art(),
                                    self.cell_anchor(i),
                                    1 + pay.workers as i16,
                                );
                            }
                        }
                    }
                }
            }
        }
        if self.selection.is_some() {
            return;
        }
        if free
            || matches!(
                b,
                Some(
                    Bonus::Market
                        | Bonus::Workshop
                        | Bonus::Church
                        | Bonus::Take
                        | Bonus::Black
                        | Bonus::Vine
                )
            )
        {
            for (d, row) in self.market.iter().enumerate() {
                let allowed = match b {
                    Some(Bonus::Black) => matches!(d, BLACK | VINE_STORE | INN_DEPOT),
                    Some(Bonus::Vine) => d == VINE_DEPOT,
                    _ => d < 6 || (free && d == VINE_DEPOT),
                };
                if !allowed {
                    continue;
                }
                for (i, &t) in row.iter().enumerate() {
                    if t.0 == 0 {
                        continue;
                    }
                    let matches = match b {
                        Some(Bonus::Market) => b"bg".contains(&t.land()),
                        Some(Bonus::Church) => b"rey".contains(&t.land()),
                        Some(Bonus::Workshop) => t.land() == b't',
                        _ => true,
                    };
                    if !matches {
                        continue;
                    }
                    let need = if d == VINE_DEPOT && self.count() < 4 {
                        vec![(2 * i + 1) as u8, (2 * i + 2) as u8]
                    } else if d == VINE_DEPOT {
                        vec![(i + 1) as u8]
                    } else {
                        vec![(d + 1) as u8]
                    };
                    for p in self.pays(&need, u8::from(self.mon(12)), b) {
                        self.offer_take(v, Stock(d, i), p);
                    }
                }
            }
        }
        if free || b == Some(Bonus::Sell) {
            for (g, &amount) in e.goods.iter().enumerate() {
                if amount > 0 {
                    for p in self.pays(&[g as u8 + 1], 0, b) {
                        add(
                            v,
                            Op::Sale(g, p),
                            "sale",
                            format!("{} · 出售 {} 点货物 ×{}", p.text(self), g + 1, amount),
                            format!("goods_{}", g + 1),
                            "goods",
                            if amount > 1 { 4 } else { 12 } + p.workers as i16,
                        );
                    }
                }
            }
        }
        if free {
            for p in self.pays(&[], 0, b) {
                add(
                    v,
                    Op::Work(p),
                    "workers",
                    format!("{} · 招募工人", p.text(self)),
                    "worker",
                    "workers",
                    if e.workers < 2 { 7 } else { 24 },
                );
            }
        }
        if b == Some(Bonus::Castle) && e.shield(11) {
            self.shield_options(v, true);
        }
    }
    fn offer_take(&self, v: &mut Vec<Offer>, s: Stock, p: Pay) {
        let t = self.stock(s);
        let room = self.fits(Rack::Shared, t) || (self.mode.team() && self.fits(Rack::Own, t));
        let priority = if !room {
            45
        } else if t.grapes().is_some()
            || self
                .estate()
                .layout()
                .sites()
                .iter()
                .enumerate()
                .any(|(i, _)| self.can_place(t, i))
        {
            8
        } else {
            18
        };
        let group = if matches!(p.source, Source::Black | Source::Monastery) {
            "buy"
        } else {
            "take"
        };
        add(
            v,
            Op::Take(s, p),
            group,
            format!(
                "{} · {}第{}格 · {}",
                p.text(self),
                Self::market_name(s.0),
                s.1 + 1,
                t.name()
            ),
            t.art(),
            format!("stock-{}-{}", s.0, s.1),
            priority + p.workers as i16,
        );
    }
    fn build_adjust(&self, t: Tile) -> u8 {
        u8::from(match t.land() {
            b't' => self.mon(9),
            b'b' | b'g' => self.mon(10),
            b'r' | b'e' | b'y' => self.mon(11),
            _ => false,
        })
    }
    fn shield_options(&self, v: &mut Vec<Offer>, bonus: bool) {
        let p = &self.players[self.active];
        if !bonus && p.used.iter().any(|v| *v) {
            return;
        }
        for (d, row) in self.shields.iter().enumerate() {
            let workers = if bonus {
                0
            } else {
                p.dice
                    .iter()
                    .map(|&a| self.distance(a, d as u8 + 1, 0))
                    .sum()
            };
            if workers > self.estate().workers {
                continue;
            }
            for (i, &n) in row.iter().enumerate() {
                for (cell, _) in self
                    .estate()
                    .cells
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| **t == CASTLE)
                {
                    add(
                        v,
                        Op::Shield {
                            port: d,
                            index: i,
                            cell,
                            workers,
                        },
                        "shield",
                        format!(
                            "{} · 盾徽 {n} → {} 号城堡（{} 工人）",
                            if bonus {
                                "城堡奖励"
                            } else {
                                "使用双骰"
                            },
                            cell + 1,
                            workers
                        ),
                        format!("shield_{n}"),
                        self.cell_anchor(cell),
                        11 + workers as i16,
                    );
                }
            }
        }
    }
    fn extra_options(&self, v: &mut Vec<Offer>) {
        let e = self.estate();
        if !self.bought && e.silver >= 2 {
            for d in [BLACK, VINE_STORE, INN_DEPOT] {
                for (i, t) in self.market[d].iter().enumerate() {
                    if t.0 != 0 {
                        self.offer_take(
                            v,
                            Stock(d, i),
                            Pay {
                                source: Source::Black,
                                workers: 0,
                            },
                        );
                    }
                }
            }
        }
        if self.mon(6) && !self.used_six && e.workers >= 2 {
            for d in 0..6 {
                for (i, t) in self.market[d].iter().enumerate() {
                    if t.land() == b't' {
                        self.offer_take(
                            v,
                            Stock(d, i),
                            Pay {
                                source: Source::Monastery,
                                workers: 2,
                            },
                        );
                    }
                }
            }
        }
        if self.mon(28) && e.silver > 0 {
            add(
                v,
                Op::BuyWorkers,
                "workers",
                "支付 1 银币换 2 名工人",
                "worker",
                "workers",
                40,
            );
        }
        if e.shield(6) && e.copy.is_none() {
            for i in 0..self.estates.len() + usize::from(self.bot.is_some()) {
                if i != self.estate_id() {
                    add(
                        v,
                        Op::Copy(i),
                        "shield",
                        format!("复制{}的修道院", self.estate_name(i)),
                        "shield_6",
                        "turn",
                        6,
                    );
                }
            }
        }
        if self.tasks.is_empty() {
            let p = &self.players[self.active];
            self.shield_options(v, false);
            if e.shield(16) && !self.changed {
                for i in 0..2 {
                    if !p.used[i] {
                        for face in 1..=6 {
                            if p.dice[i] != face {
                                add(
                                    v,
                                    Op::Change(i, face),
                                    "adjust",
                                    format!("盾徽 16 · 将第 {} 颗骰子调为 {face}", i + 1),
                                    "shield_16",
                                    "dice",
                                    28,
                                );
                            }
                        }
                    }
                }
            }
            if self.flag(LINK_CASTLE)
                && (11..=18).contains(&e.map)
                && self.retired_castles > 0
                && p.used == [false; 2]
                && p.points >= 5
            {
                add(
                    v,
                    Op::Recover,
                    "recover",
                    "消耗两骰与 5 分取回一枚城堡",
                    "tile_1",
                    "store",
                    32,
                );
            }
        }
    }
    pub fn estate_name(&self, e: usize) -> String {
        if e == self.estates.len() {
            return "自动机".into();
        }
        if self.mode.team() {
            return format!("{}队", if e == 0 { "金狮" } else { "蓝鹭" });
        }
        self.players
            .iter()
            .position(|p| p.estate == e)
            .map(|i| self.seats[i].display_name.clone())
            .unwrap_or_default()
    }
    pub fn loadable(&self, d: usize) -> Vec<usize> {
        let g = &self.estate().goods;
        let types = g.iter().filter(|&&n| n > 0).count();
        (0..6)
            .filter(|&i| self.depots[d][i] > 0 && (self.mode.solo() || g[i] > 0 || types < 3))
            .collect()
    }
    fn task_options(&self, t: &Task, v: &mut Vec<Offer>) {
        let e = self.estate();
        let mut skip = false;
        match *t {
            Task::Bonus(b) => {
                if b == Bonus::Crane {
                    for n in 6..=14 {
                        let t = Tile(n);
                        if t == WHITE && !self.flag(WHITE_TILES) {
                            continue;
                        }
                        add(
                            v,
                            Op::Building(t),
                            "reward",
                            format!("吊车 · {}", t.name()),
                            t.art(),
                            "turn",
                            3,
                        );
                    }
                } else {
                    self.die_options(Some(b), v);
                }
                skip = true;
            }
            Task::Store(t, _) => {
                for r in [Rack::Shared, Rack::Own] {
                    if self.capacity(r) == 0
                        || self.receiving_rack.is_some_and(|reserved| reserved != r)
                    {
                        continue;
                    }
                    if self.fits(r, t) {
                        add(
                            v,
                            Op::Keep(r),
                            "store",
                            format!("{}收入{}", t.name(), r.name()),
                            t.art(),
                            self.rack_anchor(r),
                            2,
                        );
                    } else {
                        for (i, &old) in self.rack(r).iter().enumerate() {
                            add(
                                v,
                                Op::Drop(r, i),
                                "drop",
                                format!("弃掉{}第{}格的{}", r.name(), i + 1, old.name()),
                                old.art(),
                                self.rack_anchor(r),
                                25,
                            );
                        }
                    }
                }
            }
            Task::Ship | Task::SecondPort(_) => {
                for d in 0..6 {
                    if let Task::SecondPort(first) = *t
                        && (d + 1) % 6 != first
                        && (first + 1) % 6 != d
                    {
                        continue;
                    }
                    let qty: u8 = self.loadable(d).iter().map(|&i| self.depots[d][i]).sum();
                    add(
                        v,
                        Op::Port(d),
                        "port",
                        format!("到 {} 号补给区装货（可取 {} 件）", d + 1, qty),
                        "tile_3",
                        format!("port-{d}"),
                        12 - i16::from(qty),
                    );
                }
                skip = matches!(t, Task::SecondPort(_));
            }
            Task::Load { port, .. } => {
                for g in self.loadable(port) {
                    add(
                        v,
                        Op::Load(g),
                        "goods",
                        format!("装载 {} 点货物 ×{}", g + 1, self.depots[port][g]),
                        format!("goods_{}", g + 1),
                        "goods",
                        5,
                    );
                }
            }
            Task::ShieldGoods => {
                for g in 0..6 {
                    if (0..6).any(|d| self.loadable(d).contains(&g)) {
                        add(
                            v,
                            Op::ShieldGoods(g),
                            "goods",
                            format!("从所有补给区收取 {} 点货物", g + 1),
                            format!("goods_{}", g + 1),
                            "goods",
                            5,
                        );
                    }
                }
                skip = true;
            }
            Task::SoloExchange => {
                if e.goods.iter().sum::<u8>() >= 5 {
                    for (i, t) in self.market[BLACK].iter().enumerate() {
                        if t.0 != 0 {
                            add(
                                v,
                                Op::Exchange(i),
                                "exchange",
                                format!("交五件货物，将黑市第{}格{}翻为万能片", i + 1, t.name()),
                                "tile_5",
                                format!("stock-6-{i}"),
                                4,
                            );
                        }
                    }
                }
                skip = true;
            }
            Task::PayGoods(left) => {
                for (i, &g) in e.goods.iter().enumerate() {
                    if g > 0 {
                        add(
                            v,
                            Op::PayGood(i),
                            "goods",
                            format!("交付一件 {} 点货物（还需 {left} 件）", i + 1),
                            format!("goods_{}", i + 1),
                            "goods",
                            5,
                        );
                    }
                }
            }
            Task::Direct(black) => {
                for (d, row) in self.market.iter().enumerate() {
                    if if black {
                        d != BLACK && d != INN_DEPOT
                    } else {
                        d >= 6
                    } {
                        continue;
                    }
                    for (k, &tile) in row.iter().enumerate() {
                        if tile.0 == 0 {
                            continue;
                        }
                        let which = Selection::Direct(Stock(d, k));
                        if self.selection.is_none() {
                            if (0..e.cells.len()).any(|i| self.can_place(tile, i)) {
                                add(
                                    v,
                                    Op::Select(which),
                                    "select_tile",
                                    format!(
                                        "从{}第{}格直接建设{}",
                                        Self::market_name(d),
                                        k + 1,
                                        tile.name()
                                    ),
                                    tile.art(),
                                    format!("stock-{d}-{k}"),
                                    1,
                                );
                            }
                            continue;
                        }
                        if self.selection != Some(which) {
                            continue;
                        }
                        for i in 0..e.cells.len() {
                            if self.can_place(tile, i) {
                                add(
                                    v,
                                    Op::Direct(Stock(d, k), i),
                                    "build",
                                    format!(
                                        "{}第{}格的{} → {}",
                                        Self::market_name(d),
                                        k + 1,
                                        tile.name(),
                                        e.layout().cell_name(i)
                                    ),
                                    tile.art(),
                                    self.cell_anchor(i),
                                    1,
                                );
                            }
                        }
                    }
                }
                skip = true;
            }
            Task::WildAnimal(_) => {
                for (i, n) in ["羊", "牛", "猪", "鹿"].iter().enumerate() {
                    add(
                        v,
                        Op::Animal(i),
                        "reward",
                        format!("鹅与{n}一起计分"),
                        GEESE.art(),
                        "turn",
                        5,
                    );
                }
            }
            Task::VinePair(a, b) => {
                for (flip, first, then) in [(false, a, b), (true, b, a)] {
                    if flip && a == b {
                        continue;
                    }
                    add(
                        v,
                        Op::Order(flip),
                        "reward",
                        format!("先{}，再{}", first.name(), then.name()),
                        "vineyard",
                        "vines",
                        3,
                    );
                }
            }
            Task::VineAward => {
                for (i, q) in self.vine_pool.iter().enumerate() {
                    if *q > 0 {
                        add(
                            v,
                            Op::Token(i),
                            "reward",
                            format!("领取{}葡萄藤奖励", COLORS[i]),
                            "vineyard",
                            "vines",
                            4,
                        );
                    }
                }
            }
            Task::PointWindow => {
                for n in (0..=e.silver.min(self.target - self.players[self.active].points)).rev() {
                    add(
                        v,
                        Op::PayPoints(n),
                        "target",
                        if n == 0 {
                            "保留银币".into()
                        } else {
                            format!("支付 {n} 银币增加 {n} 分")
                        },
                        "silver",
                        "score",
                        if self.players[self.active].points + n == self.target {
                            0
                        } else if n == 0 {
                            5
                        } else {
                            10
                        },
                    );
                }
            }
            Task::Tribute(ref left) => {
                for &n in left {
                    for (method, name) in
                        [(0, "弃置"), (1, "支付 1 银币保留"), (2, "支付 1 工人保留")]
                    {
                        if method == 1 && e.silver == 0
                            || method == 2 && (!e.shield(3) || e.workers == 0)
                        {
                            continue;
                        }
                        add(
                            v,
                            Op::Tribute(n, method),
                            "tribute",
                            format!("{name}盾徽 {n}"),
                            format!("shield_{n}"),
                            "turn",
                            if method == 0 { 8 } else { 2 },
                        );
                    }
                }
            }
            Task::ChooseEffect(ref effects) => {
                for (i, effect) in effects.iter().enumerate() {
                    let name = match effect {
                        Task::Score(points) => format!("获得 {points} 分"),
                        Task::Bonus(b) => b.name().into(),
                        Task::Direct(_) => "从黑市直接建设".into(),
                        Task::Ship => "商船装货".into(),
                        Task::WildAnimal(_) => "选择鹅的计分牲畜".into(),
                        _ => unreachable!("只有同时触发的建设与售货效果可以排序"),
                    };
                    add(
                        v,
                        Op::FirstEffect(i),
                        "reward",
                        format!("先结算第 {} 项 · {name}", i + 1),
                        "tile_1",
                        "turn",
                        2,
                    );
                }
            }
            Task::Score(_) | Task::Income | Task::BeginTribute => {}
        }
        if skip {
            add(v, Op::Skip, "skip", "放弃这项奖励", "tile_1", "turn", 60);
        }
    }
    pub fn resolve(&self, actor: &str, action: &GameAction) -> Option<Offer> {
        if self.stage == Stage::Over || self.seats[self.active].actor_id != actor {
            return None;
        }
        let p = action.payload.as_object()?;
        if p.len() != 1 {
            return None;
        }
        let label = p.get("choice")?.as_str()?;
        self.choices()
            .into_iter()
            .find(|o| o.group == action.action_type && o.label == label)
    }
}

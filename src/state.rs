//! 房间权威局面、供应与回合时钟。所有顺序和抽取只使用宿主的可重放随机源。
use super::{automa::Automa, map::Map, tile::*};
use plugin_sdk::{PluginRng, abi::*};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
pub(super) enum Mode {
    #[default]
    Individual,
    TeamBasic,
    TeamAdvanced,
    SoloBasic,
    SoloAdvanced,
    Automa,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Individual => "个人领地赛",
            Self::TeamBasic => "双人组队 · 基础领地",
            Self::TeamAdvanced => "双人组队 · 进阶领地",
            Self::SoloBasic => "单人挑战 · 33 号领地",
            Self::SoloAdvanced => "单人挑战 · 34 号领地",
            Self::Automa => "自动机对局",
        }
    }
    pub fn solo(self) -> bool {
        matches!(self, Self::SoloBasic | Self::SoloAdvanced)
    }
    pub fn team(self) -> bool {
        matches!(self, Self::TeamBasic | Self::TeamAdvanced)
    }
    pub fn board(self) -> u8 {
        match self {
            Self::TeamBasic => 31,
            Self::TeamAdvanced => 32,
            Self::SoloBasic => 33,
            Self::SoloAdvanced => 34,
            _ => 1,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Stage {
    Map,
    Castle,
    Play,
    Upkeep,
    Over,
}
impl Stage {
    pub fn id(self) -> &'static str {
        match self {
            Self::Map => "map",
            Self::Castle => "castle",
            Self::Play => "play",
            Self::Upkeep => "upkeep",
            Self::Over => "over",
        }
    }
}

pub(super) const EXTRA: u16 = 1;
pub(super) const WHITE_TILES: u16 = 2;
pub(super) const INNS: u16 = 4;
pub(super) const ROUTE: u16 = 8;
pub(super) const SHIELDS: u16 = 16;
pub(super) const VINES: u16 = 32;
pub(super) const BORDER: u16 = 64;
pub(super) const LINK_CASTLE: u16 = 128;
pub(super) const REDUCED_VINES: u16 = 256;
pub(super) const CHINESE_TEAM: u16 = 512;
pub(super) const FLAGS: [(u16, &str); 10] = [
    (EXTRA, "吊车、鹅与修道院 27/28"),
    (WHITE_TILES, "白城堡与修道院 29"),
    (INNS, "旅店"),
    (ROUTE, "贸易路线"),
    (SHIELDS, "盾徽"),
    (VINES, "葡萄园"),
    (BORDER, "边境哨所"),
    (LINK_CASTLE, "11–18 号领地的城堡连接规则"),
    (REDUCED_VINES, "按人数缩减葡萄颜色"),
    (CHINESE_TEAM, "中文扩展册组队规则"),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Player {
    pub estate: usize,
    pub dice: [u8; 2],
    pub used: [bool; 2],
    pub store: Vec<Tile>,
    pub steps: u8,
    pub points: u16,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Estate {
    pub map: u8,
    pub cells: Vec<Tile>,
    pub areas: Vec<u8>,
    pub store: Vec<Tile>,
    pub workers: u16,
    pub silver: u16,
    pub goods: [u8; 6],
    pub sold: [u8; 6],
    pub awards: u8,
    #[serde(default)]
    pub team_end_bonus: u16,
    #[serde(default)]
    pub last_placed: Option<usize>,
    pub border: [bool; 3],
    pub shields: Vec<(usize, u8)>,
    pub copy: Option<usize>,
    pub route: Vec<u8>,
    pub route_sales: Vec<u8>,
    pub vines: [Tile; 12],
    pub vine_tokens: [u8; 6],
}
impl Estate {
    pub fn layout(&self) -> Map {
        Map(self.map)
    }
    pub fn set_map(&mut self, n: u8) {
        self.map = n;
        self.cells = vec![Tile(0); self.layout().sites().len()];
        self.areas = self.layout().areas();
    }
    pub fn space(&self) -> usize {
        self.cells.iter().filter(|t| t.0 == 0).count()
    }
    pub fn count(&self, t: Tile) -> u16 {
        self.cells.iter().filter(|&&v| v == t).count() as u16
    }
    pub fn shield(&self, n: u8) -> bool {
        self.shields.iter().any(|s| s.1 == n)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub(super) enum Rack {
    Own,
    Shared,
}
impl Rack {
    pub fn name(self) -> &'static str {
        if self == Self::Own {
            "个人仓"
        } else {
            "领地仓"
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub(super) struct Stock(pub usize, pub usize);
/// 高分支动作先选一枚实物，再列出该实物的合法落点。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub(super) enum Selection {
    Stored(Rack, usize),
    Direct(Stock),
}
pub(super) const BLACK: usize = 6;
pub(super) const VINE_DEPOT: usize = 7;
pub(super) const VINE_STORE: usize = 8;
pub(super) const INN_DEPOT: usize = 9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) enum Task {
    Bonus(Bonus),
    Store(Tile, Option<Stock>),
    Ship,
    Load { port: usize, second: bool },
    SecondPort(usize),
    ShieldGoods,
    SoloExchange,
    PayGoods(u8),
    Direct(bool),
    BeginTribute,
    Tribute(Vec<u8>),
    Income,
    Score(u16),
    PointWindow,
    VinePair(Bonus, Bonus),
    VineAward,
    WildAnimal(usize),
    ChooseEffect(Vec<Task>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Game {
    pub room: String,
    pub seats: Vec<PlayerSeatView>,
    pub players: Vec<Player>,
    pub estates: Vec<Estate>,
    pub mode: Mode,
    pub stage: Stage,
    pub flags: u16,
    pub tier: usize,
    pub modifiers: u8,
    pub target: u16,
    pub round: u8,
    pub active: usize,
    pub setup_estate: usize,
    #[serde(default)]
    pub random_map: bool,
    pub track: Vec<usize>,
    pub order: VecDeque<usize>,
    pub dues: VecDeque<usize>,
    pub white: u8,
    pub market: Vec<Vec<Tile>>,
    pub bags: Vec<Vec<Tile>>,
    pub depots: [[u8; 6]; 6],
    pub future_goods: Vec<u8>,
    pub current_goods: VecDeque<u8>,
    pub shields: [Vec<u8>; 6],
    pub awards: [u8; 7],
    pub vine_pool: [u8; 6],
    pub retired_castles: u16,
    pub bought: bool,
    pub used_six: bool,
    pub changed: bool,
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub action_page: usize,
    #[serde(default)]
    pub selection: Option<Selection>,
    #[serde(default)]
    pub receiving_rack: Option<Rack>,
    pub bot: Option<Automa>,
    pub result: Option<VictoryResult>,
    pub summary: String,
}
impl Game {
    pub fn lobby(room: String, seats: Vec<PlayerSeatView>) -> Self {
        Self {
            room,
            players: vec![Player::default(); seats.len()],
            seats,
            estates: vec![],
            mode: Mode::Individual,
            stage: Stage::Map,
            random_map: false,
            flags: 0,
            tier: 1,
            modifiers: 0,
            target: 50,
            round: 0,
            active: 0,
            setup_estate: 0,
            track: vec![],
            order: VecDeque::new(),
            dues: VecDeque::new(),
            white: 0,
            market: vec![vec![]; 10],
            bags: vec![vec![]; 8],
            depots: [[0; 6]; 6],
            future_goods: vec![],
            current_goods: VecDeque::new(),
            shields: Default::default(),
            awards: [0; 7],
            vine_pool: [0; 6],
            retired_castles: 0,
            bought: false,
            used_six: false,
            changed: false,
            tasks: vec![],
            action_page: 0,
            selection: None,
            receiving_rack: None,
            bot: None,
            result: None,
            summary: String::new(),
        }
    }
    pub fn flag(&self, f: u16) -> bool {
        self.flags & f != 0
    }
    pub fn supported(&self) -> u16 {
        let mut f = EXTRA | WHITE_TILES | INNS | ROUTE | SHIELDS | VINES;
        if self.mode.board() == 1 {
            f |= BORDER | LINK_CASTLE;
        }
        if self.mode.team() {
            f |= CHINESE_TEAM;
        }
        if self.mode == Mode::Automa {
            f &= !INNS;
        }
        if self.count() < 4 {
            f |= REDUCED_VINES;
        }
        f
    }
    pub fn count(&self) -> usize {
        if self.mode.solo() {
            2
        } else {
            self.players.len() + usize::from(self.mode == Mode::Automa)
        }
    }
    pub fn estate_id(&self) -> usize {
        self.players[self.active].estate
    }
    pub fn estate(&self) -> &Estate {
        &self.estates[self.estate_id()]
    }
    pub fn estate_mut(&mut self) -> &mut Estate {
        let e = self.estate_id();
        &mut self.estates[e]
    }
    pub fn rack(&self, r: Rack) -> &[Tile] {
        match r {
            Rack::Own => &self.players[self.active].store,
            Rack::Shared => &self.estate().store,
        }
    }
    pub fn rack_mut(&mut self, r: Rack) -> &mut Vec<Tile> {
        match r {
            Rack::Own => &mut self.players[self.active].store,
            Rack::Shared => &mut self.estate_mut().store,
        }
    }
    pub fn capacity(&self, r: Rack) -> usize {
        if r == Rack::Shared && self.estate().shield(4) {
            return usize::MAX;
        }
        if self.mode.team() {
            2
        } else if r == Rack::Shared {
            3
        } else {
            0
        }
    }
    pub fn fits(&self, r: Rack, t: Tile) -> bool {
        self.rack(r).iter().map(|t| t.size()).sum::<usize>() + t.size() <= self.capacity(r)
    }
    pub fn mon_at(&self, e: usize, n: u8) -> bool {
        let t = Tile(40 + n);
        let estate = &self.estates[e];
        estate.cells.contains(&t)
            || (n != 27
                && estate.shield(6)
                && estate.copy.is_some_and(|other| {
                    self.estates.get(other).map_or_else(
                        || {
                            self.bot
                                .as_ref()
                                .is_some_and(|b| b.face_up().any(|v| v == t))
                        },
                        |s| s.cells.contains(&t),
                    )
                }))
    }
    pub fn mon(&self, n: u8) -> bool {
        self.mon_at(self.estate_id(), n)
    }
    pub fn phase(&self) -> Phase {
        Phase {
            name: self.stage.id().into(),
            round_num: u32::from(self.round),
            floor_mode: FloorMode::Sequential,
            active_speaker_id: (self.stage != Stage::Over)
                .then(|| self.seats[self.active].actor_id.clone()),
        }
    }
    pub fn phase_number(&self) -> u8 {
        self.round.saturating_sub(1) / 5
    }
    pub fn season_points(&self) -> u16 {
        10 - u16::from(self.phase_number()) * 2
    }
    pub fn market_name(d: usize) -> String {
        match d {
            BLACK => "黑市".into(),
            VINE_DEPOT => "葡萄园补给区".into(),
            VINE_STORE => "葡萄商店".into(),
            INN_DEPOT => "旅店".into(),
            _ => format!("{}号补给区", d + 1),
        }
    }
    pub fn stock(&self, s: Stock) -> Tile {
        self.market[s.0][s.1]
    }
    pub fn take(&mut self, s: Stock) -> Tile {
        std::mem::take(&mut self.market[s.0][s.1])
    }
    pub fn sale_size(&self) -> u16 {
        self.count() as u16
    }
    pub fn deal(&mut self, rng: &mut impl PluginRng) {
        let n = self.players.len();
        let count = self.count();
        let teams = self.mode.team();
        let estates = if teams { 2 } else { n };
        self.estates = vec![Estate::default(); estates];
        for (i, p) in self.players.iter_mut().enumerate() {
            p.estate = if teams { i / 2 } else { i };
        }
        let first = if teams {
            rng.gen_range_usize(0..2)
        } else {
            rng.gen_range_usize(0..n)
        };
        self.track = if teams {
            vec![
                first * 2,
                (1 - first) * 2,
                first * 2 + 1,
                (1 - first) * 2 + 1,
            ]
        } else {
            (0..n).map(|i| (first + i) % n).collect()
        };
        for (pos, &p) in self.track.iter().enumerate() {
            let e = self.players[p].estate;
            self.estates[e].workers = if teams {
                if e == first { 3 } else { 5 }
            } else if self.mode.solo() {
                2
            } else {
                (pos + 1) as u16
            };
        }
        let mut goods: Vec<u8> = (0..6)
            .flat_map(|v| std::iter::repeat_n(v, if self.mode == Mode::Automa { 6 } else { 7 }))
            .collect();
        rng.shuffle(&mut goods);
        self.future_goods = goods.split_off(goods.len() - 25);
        let mut routes: Vec<u8> = (0..12).collect();
        rng.shuffle(&mut routes);
        let mut colors: Vec<u8> = (0..6).collect();
        rng.shuffle(&mut colors);
        if self.flag(VINES) && self.flag(REDUCED_VINES) {
            colors.truncate(count + 2);
        }
        let mut base_colors = colors.clone();
        if self.flag(VINES) {
            for &c in &colors {
                self.vine_pool[c as usize] = 4;
            }
        }
        let vines = self.flag(VINES);
        let trade = self.flag(ROUTE);
        let map = self.mode.board();
        for e in &mut self.estates {
            e.silver = if teams { 2 } else { 1 };
            e.set_map(map);
            for _ in 0..3 {
                e.goods[goods.pop().unwrap() as usize] += 1;
            }
            if trade {
                let k = 7 - count;
                e.route = routes.split_off(routes.len() - k);
            }
            if vines {
                let c = base_colors.pop().unwrap() as usize;
                e.vine_tokens[c] = 1;
                self.vine_pool[c] -= 1;
            }
        }
        self.bags[0] = vec![CASTLE; 14 - estates];
        self.bags[1] = vec![MINE; 10];
        self.bags[2] = vec![SHIP; 20];
        for b in 6..=13 {
            self.bags[3].extend([Tile(b); 5]);
            self.bags[6].extend([Tile(b); 2]);
        }
        for a in 0..4 {
            let v = 20 + 3 * a;
            self.bags[4].extend([Tile(v), Tile(v), Tile(v + 1), Tile(v + 1), Tile(v + 2)]);
            self.bags[6].extend([Tile(v + 1), Tile(v + 2)]);
        }
        for m in 1..=26 {
            let bag = if [7, 12, 14, 15, 24, 25].contains(&m) {
                6
            } else {
                5
            };
            self.bags[bag].push(Tile(40 + m));
        }
        self.bags[6].extend([MINE; 2]);
        self.bags[6].extend([CASTLE; 2]);
        self.bags[6].extend([SHIP; 6]);
        if self.flag(EXTRA) {
            self.bags[6].extend([CRANE, GEESE]);
            self.bags[5].extend([Tile(67), Tile(68)]);
        }
        if self.flag(WHITE_TILES) {
            self.bags[3].extend([WHITE; 6]);
            self.bags[6].extend([WHITE; 2]);
            self.bags[5].push(Tile(69));
        }
        if vines {
            for &a in &colors {
                for &b in &colors {
                    if a <= b {
                        self.bags[7].extend(std::iter::repeat_n(
                            Tile::vine(a, b),
                            if a == b { 1 } else { 3 },
                        ));
                    }
                }
            }
        }
        for b in &mut self.bags {
            rng.shuffle(b);
        }
        if self.flag(SHIELDS) {
            let mut pool: Vec<u8> = (1..=18)
                .filter(|&i| i != 2 || self.mode != Mode::Automa)
                .collect();
            rng.shuffle(&mut pool);
            for (d, shields) in self.shields.iter_mut().enumerate() {
                shields.push(pool.pop().unwrap());
                if count == 4 || (count == 3 && d % 2 == 1) {
                    shields.push(pool.pop().unwrap());
                }
            }
        }
        if self.mode == Mode::Automa {
            self.init_automa(rng);
            if self.modifiers & 4 != 0 {
                self.track.insert(0, n);
            } else {
                self.track.push(n);
            }
        }
        self.setup_estate = 0;
        self.select_estate(rng);
    }
    fn select_estate(&mut self, rng: &mut impl PluginRng) {
        self.active = self
            .players
            .iter()
            .position(|p| p.estate == self.setup_estate)
            .unwrap();
        if self.mode.board() == 1 {
            if !self.random_map {
                self.stage = Stage::Map;
                return;
            }
            self.estate_mut().set_map(rng.gen_range_usize(1..31) as u8);
        }
        self.prepare_castle(rng);
    }
    pub(super) fn prepare_castle(&mut self, rng: &mut impl PluginRng) {
        self.stage = Stage::Castle;
        if let [only] = self.estate().layout().starts(self.flag(CHINESE_TEAM)).as_slice() {
            self.place_start(*only, rng);
        }
    }
    pub(super) fn place_start(&mut self, i: usize, rng: &mut impl PluginRng) {
        self.estate_mut().cells[i] = CASTLE;
        self.estate_mut().last_placed = Some(i);
        self.setup_estate += 1;
        if self.setup_estate == self.estates.len() {
            self.start_round(rng);
        } else {
            self.select_estate(rng);
        }
    }
    pub fn start_round(&mut self, rng: &mut impl PluginRng) {
        self.round += 1;
        if (self.round - 1).is_multiple_of(5) {
            self.refill();
        }
        self.white = rng.gen_range_usize(1..7) as u8;
        for p in &mut self.players {
            p.used = [false; 2];
            p.dice = [
                rng.gen_range_usize(1..7) as u8,
                rng.gen_range_usize(1..7) as u8,
            ];
        }
        let depot = self.white as usize - 1;
        let g = self.current_goods.pop_front().unwrap();
        self.depots[depot][g as usize] += 1;
        if self.mode.solo() {
            for d in (0..6).map(|i| (i + depot) % 6) {
                if let Some(t) = self.market[d].iter_mut().find(|t| t.0 != 0) {
                    *t = Tile(0);
                    break;
                }
            }
        }
        self.order = self.track.clone().into();
        self.next_turn(rng);
    }
    pub fn next_turn(&mut self, rng: &mut impl PluginRng) {
        while let Some(i) = self.order.pop_front() {
            if i == self.players.len() {
                self.automa_turn(rng);
                continue;
            }
            self.active = i;
            self.stage = Stage::Play;
            self.changed = false;
            self.bought = false;
            self.used_six = false;
            return;
        }
        if !self.round.is_multiple_of(5) {
            self.start_round(rng);
            return;
        }
        self.dues = (0..self.estates.len()).collect();
        self.next_upkeep(rng);
    }
    pub fn next_upkeep(&mut self, rng: &mut impl PluginRng) {
        if let Some(e) = self.dues.pop_front() {
            self.stage = Stage::Upkeep;
            self.active = *self
                .track
                .iter()
                .find(|&&i| self.players.get(i).is_some_and(|p| p.estate == e))
                .unwrap();
            self.tasks.push(Task::Income);
            self.tasks.push(Task::BeginTribute);
            if self.estates[e].shield(15) {
                self.tasks.push(Task::Direct(true));
            }
            if self.estates[e].shield(14) {
                self.tasks.push(Task::Direct(false));
            }
        } else {
            if let Some(b) = &mut self.bot {
                let mines = b.face_up().filter(|&t| t == MINE).count();
                b.silver += mines as u16;
            }
            if self.round == 25 {
                self.finish();
            } else {
                self.start_round(rng);
            }
        }
    }
    pub fn advance_ship(&mut self, i: usize) {
        if i == self.players.len() {
            let b = self.bot.as_mut().unwrap();
            b.steps = (b.steps + 1).min(6);
        } else {
            self.players[i].steps = (self.players[i].steps + 1).min(6);
        }
        self.track.retain(|&p| p != i);
        self.track.insert(0, i);
        self.sort_track();
    }
    pub fn sort_track(&mut self) {
        let mut order = std::mem::take(&mut self.track);
        order.sort_by_key(|&i| {
            let (s, priority) = self.players.get(i).map_or_else(
                || (self.bot.as_ref().unwrap().steps, false),
                |p| (p.steps, self.mon_at(p.estate, 27)),
            );
            (std::cmp::Reverse(s), !priority)
        });
        self.track = order;
    }
    fn refill(&mut self) {
        for d in 0..7 {
            self.retired_castles += self.market[d].iter().filter(|&&t| t == CASTLE).count() as u16;
            self.market[d].clear();
        }
        let count = self.count();
        // 各行均为该补给区从上到下、同排从左到右的顺序。三人局 6 号特殊位逢 B/D 放矿井。
        let patterns: &[&[u8]; 6] = match count {
            2 => &[b"tb", b"yr", b"gt", b"bt", b"ey", b"tg"],
            3 => &[
                b"ytb",
                b"tyr",
                b"bgt",
                b"gbt",
                b"tey",
                if self.phase_number() % 2 == 1 {
                    b"teg"
                } else {
                    b"trg"
                },
            ],
            _ => &[b"ytbg", b"tyrt", b"bgyt", b"gbte", b"teyt", b"trgb"],
        };
        for (d, row) in patterns.iter().enumerate() {
            for &c in *row {
                let k = LAND.iter().position(|&v| v == c).unwrap();
                self.market[d].push(self.bags[k].pop().expect("补给数量与版面不符"));
            }
        }
        for _ in 0..count * 2 {
            self.market[BLACK].push(self.bags[6].pop().unwrap_or_default());
        }
        if self.flag(INNS) {
            self.market[INN_DEPOT].push(INN);
        }
        if self.flag(VINES) {
            for (d, n) in [
                (VINE_DEPOT, if count == 4 { 6 } else { 3 }),
                (VINE_STORE, if count == 2 { 1 } else { 3 }),
            ] {
                self.market[d] = (0..n)
                    .map(|_| self.bags[7].pop().unwrap_or_default())
                    .collect();
            }
        }
        self.current_goods = (0..5).map(|_| self.future_goods.pop().unwrap()).collect();
    }
}

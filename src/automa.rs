//! Châteauma 自动机按郡县卡、白骰与自动机骰行动。保留百搭片背面的真实款式，完成郡县时才翻面。
use super::{state::*, tile::*};
use plugin_sdk::PluginRng;
use serde::{Deserialize, Serialize};

const SHAPES: [&[u8]; 9] = [
    b"ery", b"ttgb", b"btgt", b"tryet", b"ytgy", b"bytb", b"trtgb", b"regb", b"gtty",
];
const CAPACITY: [usize; 6] = [4, 3, 6, 12, 6, 6];
const RESERVE_ORDER: &[u8] = b"reygtb";
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct County {
    pub number: u8,
    pub pieces: Vec<Tile>,
    pub wild: Vec<bool>,
}
impl County {
    fn basic(&self) -> usize {
        if self.number >= 10 {
            self.number as usize - 9
        } else {
            self.number as usize - 1
        }
    }
    fn shape(&self) -> &'static [u8] {
        SHAPES[self.basic()]
    }
    fn new(n: u8) -> Self {
        let mut c = Self {
            number: n,
            pieces: vec![],
            wild: vec![],
        };
        c.pieces = vec![Tile(0); c.shape().len()];
        c.wild = vec![false; c.pieces.len()];
        c
    }
    fn full(&self) -> bool {
        self.pieces.iter().all(|t| t.0 != 0)
    }
    fn sale(&self, i: usize) -> bool {
        matches!(
            (self.basic(), i),
            (2, 2) | (4, 0) | (5, 0) | (6, 2) | (7, 1) | (8, 3)
        )
    }
    fn vine(&self, i: usize) -> bool {
        matches!(
            (self.number, i),
            (10, 1 | 3)
                | (11, 1)
                | (12, 4)
                | (13, 1 | 3)
                | (14, 2 | 3)
                | (15, 4)
                | (16, 2)
                | (17, 0 | 2)
        )
    }
    pub fn shown(&self) -> Vec<Tile> {
        self.pieces
            .iter()
            .enumerate()
            .map(|(i, &t)| if self.wild[i] { WILD } else { t })
            .collect()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Automa {
    pub deck: Vec<u8>,
    pub cards: Vec<County>,
    pub reserve: Vec<Tile>,
    pub wild: Vec<Tile>,
    pub duchy: Vec<Tile>,
    pub filled: [Vec<bool>; 6],
    pub goods: [u8; 6],
    pub silver: u16,
    pub score: u16,
    pub steps: u8,
    pub die: u8,
    pub borders: u8,
    pub shields: u8,
    pub vines: u8,
    pub claimed: [bool; 6],
}
impl Automa {
    pub fn face_up(&self) -> impl Iterator<Item = Tile> + '_ {
        self.duchy
            .iter()
            .copied()
            .chain(self.cards.iter().flat_map(|c| {
                c.pieces
                    .iter()
                    .enumerate()
                    .filter(|(j, t)| !c.wild[*j] && t.0 != 0)
                    .map(|(_, t)| *t)
            }))
    }
    pub fn final_points(&self) -> u16 {
        self.score
            + self.silver
            + self.reserve.len() as u16
            + self.wild.len() as u16
            + self.goods.iter().map(|&g| u16::from(g)).sum::<u16>()
            + 4 * self.face_up().filter(|t| t.land() == b'y').count() as u16
            + 2 * self
                .cards
                .iter()
                .flat_map(|c| &c.pieces)
                .filter(|t| t.0 != 0)
                .count() as u16
            + [0, 8, 15, 25, 40][self.shields.min(4) as usize]
            + triangle(u16::from(self.vines.min(13)))
    }
    fn sell(&mut self, g: &Game) {
        let i = (0..6)
            .max_by_key(|&i| (self.goods[i], std::cmp::Reverse(i)))
            .unwrap();
        let n = std::mem::take(&mut self.goods[i]);
        if n != 0 {
            self.silver += 1;
            self.score += u16::from(n) * g.sale_size() + u16::from(g.flag(ROUTE));
        }
    }
    fn preferred(&self, offers: &[Tile]) -> Option<usize> {
        offers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.0 != 0)
            .min_by_key(|(i, t)| {
                (
                    self.reserve.iter().filter(|s| s.land() == t.land()).count(),
                    RESERVE_ORDER
                        .iter()
                        .position(|&c| c == t.land())
                        .unwrap_or(10),
                    *i,
                )
            })
            .map(|(i, _)| i)
    }
    fn choose(
        &mut self,
        g: &mut Game,
        which: usize,
        start: usize,
        bonus: bool,
        symbols: &mut Vec<bool>,
    ) {
        if self.cards.get(which).is_none_or(County::full) {
            if bonus {
                self.sell(g);
            }
            return;
        }
        let card = &self.cards[which];
        let open = || {
            card.pieces
                .iter()
                .enumerate()
                .filter(|(_, t)| t.0 == 0)
                .map(|(i, _)| i)
        };
        for d in (0..6).map(|k| (start + k) % 6) {
            for i in open() {
                if let Some(k) = g.market[d].iter().position(|t| t.land() == card.shape()[i]) {
                    let tile = g.take(Stock(d, k));
                    self.put(g, which, i, tile, false, symbols);
                    return;
                }
            }
        }
        for i in open() {
            if let Some(k) = self
                .reserve
                .iter()
                .rposition(|t| t.land() == card.shape()[i])
            {
                let t = self.reserve.remove(k);
                self.put(g, which, i, t, false, symbols);
                return;
            }
        }
        if let (Some(i), Some(t)) = (open().next(), self.wild.pop()) {
            self.put(g, which, i, t, true, symbols);
        } else if bonus {
            self.sell(g);
        } else if let Some(slot) = g.market[BLACK].iter().position(|t| t.0 != 0) {
            self.wild.push(g.take(Stock(BLACK, slot)));
        } else {
            self.silver += 2;
        }
    }
    fn collect(&mut self, g: &mut Game, types: &[u8]) {
        let start = g.white as usize - 1;
        for &kind in types {
            for d in (0..6).map(|k| (start + k) % 6) {
                if let Some(i) = g.market[d].iter().position(|t| t.land() == kind) {
                    self.reserve.push(g.take(Stock(d, i)));
                    return;
                }
            }
        }
    }
    fn put(
        &mut self,
        g: &mut Game,
        c: usize,
        i: usize,
        t: Tile,
        wild: bool,
        symbols: &mut Vec<bool>,
    ) {
        self.cards[c].pieces[i] = t;
        self.cards[c].wild[i] = wild;
        if self.cards[c].sale(i) {
            symbols.push(false);
        }
        if self.cards[c].vine(i) {
            symbols.push(true);
        }
        if wild {
            return;
        }
        let start = g.white as usize - 1;
        match t {
            CASTLE | CRANE => {
                let next = if self.cards[c].full() { 1 - c } else { c };
                self.choose(g, next, start, true, symbols);
            }
            WHITE => {
                for d in (0..6).map(|k| (start + k) % 6) {
                    if let Some(i) = self.preferred(&g.market[d]) {
                        self.reserve.push(g.take(Stock(d, i)));
                        return;
                    }
                }
                self.silver += 1;
            }
            BANK => self.silver += 2,
            LODGE => self.score += 2,
            TOWER => self.score += 4,
            WAREHOUSE => self.sell(g),
            WORKSHOP => self.collect(g, b"t"),
            MARKET => self.collect(g, b"bg"),
            CHURCH => self.collect(g, b"rey"),
            HALL => {
                for side in [c, 1 - c] {
                    let Some(card) = self.cards.get(side) else {
                        continue;
                    };
                    let best = card
                        .pieces
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.0 == 0)
                        .filter_map(|(i, _)| {
                            let color = card.shape()[i];
                            let count = self.reserve.iter().filter(|v| v.land() == color).count();
                            Some((
                                count,
                                std::cmp::Reverse(i),
                                self.reserve.iter().rposition(|v| v.land() == color)?,
                            ))
                        })
                        .max();
                    if let Some((_, std::cmp::Reverse(i), index)) = best {
                        let tile = self.reserve.remove(index);
                        self.put(g, side, i, tile, false, symbols);
                        break;
                    }
                }
            }
            SHIP => {
                let d = (0..6)
                    .map(|k| (start + k) % 6)
                    .max_by_key(|&d| {
                        (
                            g.depots[d].iter().map(|&n| u16::from(n)).sum::<u16>(),
                            std::cmp::Reverse((d + 6 - start) % 6),
                        )
                    })
                    .unwrap();
                for i in 0..6 {
                    self.goods[i] += std::mem::take(&mut g.depots[d][i]);
                }
                self.steps = (self.steps + 1).min(6);
                let bot = g.players.len();
                g.track.retain(|&id| id != bot);
                g.track.insert(0, bot);
            }
            _ => {
                if let Some((kind, _)) = t.animal() {
                    let mut sums = [0; 5];
                    for (k, v) in self.face_up().filter_map(Tile::animal) {
                        sums[k] += v;
                    }
                    self.score += sums[4]
                        + if kind == 4 {
                            *sums[..4].iter().max().unwrap()
                        } else {
                            sums[kind]
                        };
                }
            }
        }
    }
    fn resolve_symbols(&mut self, g: &mut Game, symbols: &mut Vec<bool>) {
        for vine in symbols.drain(..) {
            if !vine {
                self.sell(g);
                continue;
            }
            let n = g.market[VINE_DEPOT].len();
            if n == 0 {
                continue;
            }
            let start = (g.white as usize - 1) * n / 6;
            if let Some(k) = (0..n)
                .map(|i| (i + start) % n)
                .find(|&i| g.market[VINE_DEPOT][i].0 != 0)
            {
                g.take(Stock(VINE_DEPOT, k));
                self.vines += 1;
            }
        }
    }
    fn award(&mut self, g: &mut Game, index: usize) {
        if g.awards[index] < 2 {
            self.score += g.sale_size() + if g.awards[index] == 0 { 3 } else { 0 };
            g.awards[index] += 1;
        }
    }
    fn complete(&mut self, g: &mut Game, symbols: &mut Vec<bool>) {
        // 在补牌前先移动本批已完成的牌。难度 D 的奖励只能使用仍在桌上的另一张。
        let mut finished = vec![false; self.cards.len()];
        loop {
            let mut extra = 0;
            for (ci, done) in finished.iter_mut().enumerate() {
                if *done || !self.cards[ci].full() {
                    continue;
                }
                *done = true;
                let c = self.cards[ci].clone();
                let faces = c.pieces.len();
                self.score += ([8, 14, 17][faces - 3] + [0, 4, 8][g.tier]) as u16;
                if g.flag(BORDER) && matches!(c.basic(), 2 | 4 | 7) {
                    self.borders += 1;
                    if self.borders == 2 {
                        self.score += g.season_points();
                    }
                    if self.borders == 3 {
                        self.award(g, 6);
                    }
                }
                if g.flag(SHIELDS) && matches!(c.basic(), 0 | 1 | 3 | 6 | 7) {
                    let start = g.white as usize - 1;
                    for d in (0..6).map(|i| (i + start) % 6) {
                        if let Some((i, _)) =
                            g.shields[d].iter().enumerate().min_by_key(|(_, v)| *v)
                        {
                            g.shields[d].remove(i);
                            self.shields += 1;
                            break;
                        }
                    }
                }
                for t in c.pieces {
                    let k = LAND.iter().position(|&l| l == t.land()).unwrap();
                    self.duchy.push(t);
                    if let Some(i) = self.filled[k].iter().position(|b| !*b) {
                        self.filled[k][i] = true;
                        if g.modifiers & 8 != 0
                            && matches!((k, i), (2, 2) | (3, 4 | 9) | (4, 4) | (5, 3))
                        {
                            extra += 1;
                        }
                    }
                }
                // 防止追加放置执行时重复统计已转入公国的牌面。
                self.cards[ci].wild.fill(true);
            }
            for _ in 0..extra {
                if let Some(i) = self.cards.iter().position(|c| !c.full()) {
                    self.choose(g, i, g.white as usize - 1, true, symbols);
                } else {
                    self.sell(g);
                }
            }
            self.resolve_symbols(g, symbols);
            if !self
                .cards
                .iter()
                .enumerate()
                .any(|(i, c)| !finished[i] && c.full())
            {
                break;
            }
        }
        let mut i = 0;
        self.cards.retain(|_| {
            let keep = !finished[i];
            i += 1;
            keep
        });
        while self.cards.len() < 2 {
            let Some(n) = self.deck.pop() else { break };
            self.cards.push(County::new(n));
        }
        for k in 0..6 {
            if !self.claimed[k] && self.filled[k].iter().all(|x| *x) {
                self.claimed[k] = true;
                self.award(g, k);
            }
        }
    }
    fn purchase(&mut self, g: &mut Game) {
        if self.silver < 2 {
            return;
        }
        let n = g.market[VINE_STORE].len();
        if n > 0 {
            let start = (g.white as usize - 1) * n / 6;
            if let Some(i) = (0..n)
                .map(|i| (i + start) % n)
                .find(|&i| g.market[VINE_STORE][i].0 != 0)
            {
                g.take(Stock(VINE_STORE, i));
                self.vines += 1;
                self.silver -= 2;
                return;
            }
        }
        if let Some(i) = self.preferred(&g.market[BLACK]) {
            self.reserve.push(g.take(Stock(BLACK, i)));
            self.silver -= 2;
        }
    }
}
impl Game {
    pub fn init_automa(&mut self, rng: &mut impl PluginRng) {
        let mut deck: Vec<u8> = if self.flag(VINES) {
            [1].into_iter().chain(10..=17).collect()
        } else {
            (1..=9).collect()
        };
        rng.shuffle(&mut deck);
        let first = deck
            .iter()
            .position(|n| County::new(*n).shape().contains(&b'r'))
            .unwrap();
        let n = deck.remove(first);
        rng.shuffle(&mut deck);
        let mut card = County::new(n);
        let castle = card.shape().iter().position(|&c| c == b'r').unwrap();
        card.pieces[castle] = CASTLE;
        self.bags[0].pop();
        let cards = vec![card, County::new(deck.pop().unwrap())];
        let mut filled = CAPACITY.map(|n| vec![false; n]);
        let mut duchy = vec![];
        if self.modifiers & 1 != 0 {
            for (k, i) in [(3, 0), (3, 6), (4, 0), (2, 0), (5, 0)] {
                filled[k][i] = true;
            }
        }
        if self.modifiers & 2 != 0 {
            for (k, i, t) in [
                (3, 11, Tile(rng.gen_range_usize(6..14) as u8)),
                (1, 2, MINE),
                (0, 3, CASTLE),
            ] {
                filled[k][i] = true;
                duchy.push(t);
            }
        }
        self.bot = Some(Automa {
            deck,
            cards,
            reserve: vec![],
            wild: vec![],
            duchy,
            filled,
            goods: [1; 6],
            silver: 1,
            score: 0,
            steps: 0,
            die: 0,
            borders: 0,
            shields: 0,
            vines: 0,
            claimed: [false; 6],
        });
    }
    pub fn automa_turn(&mut self, rng: &mut impl PluginRng) {
        let mut b = self.bot.take().unwrap();
        b.die = rng.gen_range_usize(1..7) as u8;
        let idx = usize::from(self.white > 4 && b.cards.len() > 1);
        let mut symbols = vec![];
        b.choose(self, idx, b.die as usize - 1, false, &mut symbols);
        b.resolve_symbols(self, &mut symbols);
        b.complete(self, &mut symbols);
        b.purchase(self);
        self.bot = Some(b);
        self.sort_track();
    }
}

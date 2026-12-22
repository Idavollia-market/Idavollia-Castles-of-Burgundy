//! 六角片、贸易路线与葡萄园印刷资料。编号表示公开款式，不标识实物副本。
use super::tile_text::TILE_TEXT;
use serde::{Deserialize, Serialize};

pub(super) const CASTLE: Tile = Tile(1);
pub(super) const MINE: Tile = Tile(2);
pub(super) const SHIP: Tile = Tile(3);
pub(super) const INN: Tile = Tile(4);
pub(super) const WILD: Tile = Tile(5);
pub(super) const WAREHOUSE: Tile = Tile(6);
pub(super) const TOWER: Tile = Tile(7);
pub(super) const WORKSHOP: Tile = Tile(8);
pub(super) const CHURCH: Tile = Tile(9);
pub(super) const MARKET: Tile = Tile(10);
pub(super) const LODGE: Tile = Tile(11);
pub(super) const BANK: Tile = Tile(12);
pub(super) const HALL: Tile = Tile(13);
pub(super) const WHITE: Tile = Tile(14);
pub(super) const CRANE: Tile = Tile(15);
pub(super) const GEESE: Tile = Tile(32);
pub(super) const LAND: &[u8; 6] = b"rebtgy";
pub(super) const COLORS: [&str; 6] = ["黑", "黄", "橙", "绿", "蓝", "红"];

#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Tile(pub u8);

impl Tile {
    pub fn land(self) -> u8 {
        match self.0 {
            1 => b'r',
            2 => b'e',
            3 => b'b',
            6..=15 => b't',
            20..=32 => b'g',
            41..=69 => b'y',
            _ => 0,
        }
    }
    pub fn animal(self) -> Option<(usize, u16)> {
        match self.0 {
            20..=31 => Some((((self.0 - 20) / 3) as usize, 2 + ((self.0 - 20) % 3) as u16)),
            32 => Some((4, 2)),
            _ => None,
        }
    }
    pub fn vine(a: u8, b: u8) -> Self {
        Self(80 + 6 * a + b)
    }
    pub fn grapes(self) -> Option<(u8, u8)> {
        (self.0 >= 80).then(|| ((self.0 - 80) / 6, (self.0 - 80) % 6))
    }
    pub fn size(self) -> usize {
        if self.grapes().is_some() { 2 } else { 1 }
    }
    pub fn name(self) -> String {
        if let Some((a, b)) = self.grapes() {
            return format!("{}·{}葡萄", COLORS[a as usize], COLORS[b as usize]);
        }
        TILE_TEXT
            .get(self.0 as usize)
            .map_or("空格", |t| t.0)
            .to_owned()
    }
    #[allow(dead_code)]
    pub fn detail(self) -> &'static str {
        if self.grapes().is_some() {
            return "占两格仓位。放入葡萄园后，依次结算覆盖的两项奖励。";
        }
        TILE_TEXT.get(self.0 as usize).map_or("", |t| t.1)
    }
    pub fn art(self) -> String {
        match self.grapes() {
            Some((a, b)) => format!("vine_{}_{}", a.min(b), a.max(b)),
            None => format!("tile_{}", self.0),
        }
    }
}

pub(super) fn land_name(c: u8) -> &'static str {
    match c {
        b'r' => "城堡",
        b'b' => "水域",
        b'g' => "牧场",
        b't' => "城镇",
        b'e' => "矿区",
        b'y' => "修道院",
        _ => "任意",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Bonus {
    Any,
    Castle,
    White,
    Place,
    Market,
    Workshop,
    Church,
    Sell,
    Workers,
    Silver,
    Points,
    Black,
    Vine,
    Take,
    Crane,
}
impl Bonus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Any | Self::Castle => "任意点数行动",
            Self::White => "白骰行动",
            Self::Place => "免费放置",
            Self::Market => "领取船或牲畜",
            Self::Workshop => "领取建筑",
            Self::Church => "领取城堡、矿井或修道院",
            Self::Sell => "出售任一货物",
            Self::Workers => "领取四名工人",
            Self::Silver => "领取两枚银币",
            Self::Points => "获得四分",
            Self::Black => "领取黑市板块",
            Self::Vine => "领取葡萄藤",
            Self::Take => "领取任一补给板块",
            Self::Crane => "选择建筑效果",
        }
    }
    pub fn building(t: Tile) -> Option<Self> {
        match t {
            WAREHOUSE => Some(Self::Sell),
            TOWER => Some(Self::Points),
            WORKSHOP => Some(Self::Workshop),
            CHURCH => Some(Self::Church),
            MARKET => Some(Self::Market),
            LODGE => Some(Self::Workers),
            BANK => Some(Self::Silver),
            HALL => Some(Self::Place),
            WHITE => Some(Self::White),
            CRANE => Some(Self::Crane),
            _ => None,
        }
    }
}
use Bonus::*;
/// 每块线路从左到右的货物点数与到站奖励。
pub(super) const ROUTES: [[(u8, Bonus); 3]; 12] = [
    [(2, Any), (1, Points), (4, Market)],
    [(4, Workers), (1, Place), (6, Workshop)],
    [(3, Workers), (5, Church), (2, Any)],
    [(1, Silver), (6, Any), (5, Workshop)],
    [(5, Any), (6, Silver), (1, Workshop)],
    [(4, Take), (3, Church), (2, Workers)],
    [(1, Market), (2, Silver), (5, Take)],
    [(3, Take), (5, Points), (6, Market)],
    [(6, Take), (4, Market), (3, Place)],
    [(2, Workshop), (4, Church), (1, Workers)],
    [(5, Place), (2, Church), (3, Points)],
    [(6, Points), (3, Silver), (4, Place)],
];
/// 十二个双格的两个中心点与奖励。坐标对应葡萄园原图，各层由左至右展开。
pub(super) type VineHalf = (i16, i16, Bonus);
pub(super) const VINE_SPACES: [(u8, [VineHalf; 2]); 12] = [
    (4, [(102, 278, Market), (102, 395, Workers)]),
    (1, [(102, 504, Silver), (102, 622, Workshop)]),
    (3, [(201, 221, Sell), (303, 166, Church)]),
    (6, [(201, 339, Points), (201, 453, White)]),
    (2, [(201, 562, Place), (303, 622, Take)]),
    (5, [(201, 680, White), (303, 739, Points)]),
    (2, [(303, 281, Take), (402, 341, Place)]),
    (3, [(303, 395, Market), (402, 452, Silver)]),
    (4, [(303, 511, Church), (402, 565, Workers)]),
    (5, [(402, 218, Workshop), (500, 282, Vine)]),
    (6, [(500, 394, Points), (500, 507, Any)]),
    (1, [(402, 680, Black), (500, 623, Sell)]),
];
pub(super) const VINE_LAYERS: [&[usize]; 4] = [&[0, 1], &[2, 3, 4, 5], &[6, 7, 8, 9, 11], &[10]];
pub(super) fn grapes_touch(a: VineHalf, b: VineHalf) -> bool {
    let dx = i32::from(a.0 - b.0);
    let dy = i32::from(a.1 - b.1);
    (dx * dx + dy * dy) < 130 * 130
}
pub(super) fn triangle(n: u16) -> u16 {
    n * (n + 1) / 2
}

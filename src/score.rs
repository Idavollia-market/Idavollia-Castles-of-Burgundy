//! 建设、区域奖励与各模式胜负结算。组队资源与领地共享，每个放置动作只给行动者记分。
use super::{map::BORDER_PATHS, state::*, tile::*};
use plugin_sdk::abi::VictoryResult;

impl Game {
    pub fn can_place(&self, t: Tile, i: usize) -> bool {
        let e = self.estate();
        let layout = e.layout();
        let s = &layout.sites()[i];
        let land = layout.lands()[i];
        if e.cells[i].0 != 0 || !(t == WILD || t == INN || t.land() == land) {
            return false;
        }
        if !e.shield(18)
            && !s
                .near
                .iter()
                .chain(s.river)
                .any(|&j| e.cells[j as usize].0 != 0)
        {
            return false;
        }
        let area = e.areas[i];
        if self.flag(LINK_CASTLE) && (11..=18).contains(&e.map) && t != CASTLE {
            // 同色路径必须全部建成；尚未覆盖的同色格不能把建筑连接到城堡。
            let mut visited = vec![false; e.cells.len()];
            let mut open = vec![i];
            visited[i] = true;
            let mut linked = false;
            while let Some(h) = open.pop() {
                for &j in layout.sites()[h].near {
                    let j = j as usize;
                    if e.cells[j] == CASTLE {
                        linked = true;
                        break;
                    }
                    if !visited[j] && e.cells[j].0 != 0 && layout.lands()[j] == land {
                        visited[j] = true;
                        open.push(j);
                    }
                }
                if linked {
                    break;
                }
            }
            if !linked {
                return false;
            }
        }
        let unique = t == INN || (t.land() == b't' && !self.mon(1));
        !unique
            || !e
                .cells
                .iter()
                .enumerate()
                .any(|(j, &o)| o == t && e.areas[j] == area)
    }
    /// 仅计入本次封闭区域的确定分数。预览和落子结算使用同一算法。
    pub(super) fn region_award(&self, t: Tile, i: usize) -> u16 {
        let estate=self.estate();
        let mut size=0;
        let mut inn=false;
        for (j,cell) in estate.cells.iter().enumerate() {
            if estate.areas[j]!=estate.areas[i] {continue;}
            let field=if j==i {t} else {*cell};
            if field.0==0 {return 0;}
            size+=1;
            inn |= field==INN;
        }
        triangle((size+u16::from(inn)+u16::from(estate.shield(17))).min(9))+self.season_points()
    }

    pub fn place(&mut self, t: Tile, i: usize) {
        let pending_before = self.tasks.len();
        let e = self.estate_id();
        self.estates[e].cells[i] = t;
        self.estates[e].last_placed = Some(i);
        let land = self.estates[e].layout().lands()[i];
        let points = self.region_award(t,i);
        if points>0 {self.tasks.push(Task::Score(points));}
        if self.estates[e]
            .layout()
            .lands()
            .iter()
            .enumerate()
            .all(|(j, &c)| c != land || self.estates[e].cells[j].0 != 0)
        {
            let color = LAND.iter().position(|&c| c == land).unwrap();
            self.give_award(color);
        }
        if self.flag(BORDER) && self.estates[e].map <= 30 {
            let old = self.estates[e].border.iter().filter(|v| **v).count();
            for (n, path) in BORDER_PATHS.iter().enumerate() {
                if path.iter().all(|&j| self.estates[e].cells[j].0 != 0) {
                    self.estates[e].border[n] = true;
                }
            }
            let new = self.estates[e].border.iter().filter(|v| **v).count();
            for _ in old..new {
                self.tasks.push(Task::Score(self.season_points()));
            }
            // 特别版自动机规则将同一奖励称作「完成三条哨所连接」。
            if old < 3 && new == 3 {
                self.give_award(6);
            }
        }
        if let Some((kind, _)) = t.animal() {
            if kind == 4 {
                self.tasks.push(Task::WildAnimal(i));
            } else {
                let score = self.herd_points(i, kind);
                self.tasks.push(Task::Score(score));
            }
        }
        if let Some(b) = Bonus::building(t) {
            self.tasks.push(Task::Bonus(b));
        }
        if t == CASTLE {
            self.tasks.push(Task::Bonus(Bonus::Castle));
        }
        if t == SHIP {
            self.advance_ship(self.active);
            self.tasks.push(Task::Ship);
        }
        if t == Tile(67) {
            self.sort_track();
        }
        if self.mode.solo() && (55..=69).contains(&t.0) {
            let p = self.monastery_points(e, t.0 - 40);
            if p > 0 {
                self.tasks.push(Task::Score(p));
            }
        }
        self.offer_effect_order(pending_before);
    }
    fn offer_effect_order(&mut self, start: usize) {
        // 单人的不同得分不能合并发放，先达到目标可能开启一次新的自由行动。
        if self.mode.solo() && self.tasks.len() > start + 1 {
            let mut effects = self.tasks.split_off(start);
            effects.reverse();
            self.tasks.push(Task::ChooseEffect(effects));
        }
    }
    pub fn herd_points(&self, cell: usize, kind: usize) -> u16 {
        let e = self.estate();
        e.cells
            .iter()
            .enumerate()
            .filter(|(i, _)| e.shield(1) || e.areas[*i] == e.areas[cell])
            .filter_map(|(_, t)| t.animal())
            .filter(|(k, _)| *k == kind || *k == 4)
            .map(|(_, v)| v + u16::from(self.mon(7)))
            .sum()
    }
    pub fn give_workers(&mut self, n: u16) {
        let own = self.estate_id();
        self.estates[own].workers += n;
        for (i, e) in self.estates.iter_mut().enumerate() {
            if i != own && e.shield(2) {
                e.workers += 1;
            }
        }
    }
    pub fn give_award(&mut self, color: usize) {
        if self.mode.solo() {
            self.estate_mut().awards += 1;
            self.tasks.push(Task::Direct(true));
            return;
        }
        let place = self.awards[color];
        if place >= 2 {
            return;
        }
        self.awards[color] += 1;
        let pts = self.count() as u16 + if place == 0 { 3 } else { 0 };
        self.estate_mut().awards += 1;
        self.tasks.push(Task::Score(
            pts * if self.estate().shield(7) { 2 } else { 1 },
        ));
    }
    pub fn monastery_points(&self, e: usize, m: u8) -> u16 {
        let s = &self.estates[e];
        match m {
            15 => 2 * s.sold.iter().filter(|&&v| v != 0).count() as u16,
            16..=23 | 29 => 4 * s.count(if m == 29 { WHITE } else { Tile(m - 10) }),
            24 => {
                let mut species = [false; 5];
                for (kind, _) in s.cells.iter().filter_map(|t| t.animal()) {
                    species[kind] = true;
                }
                4 * species.into_iter().filter(|v| *v).count() as u16
            }
            25 => s.sold.iter().copied().map(u16::from).sum(),
            26 => 3 * u16::from(s.awards),
            _ => 0,
        }
    }
    pub fn sale(&mut self, g: usize) {
        let pending_before = self.tasks.len();
        let amount = self.estate().goods[g];
        let e = self.estate_id();
        let coins = if self.estates[e].shield(9) {
            u16::from(amount)
        } else {
            1
        } + u16::from(self.mon(3));
        let points =
            self.sale_size() * u16::from(amount) * if self.estates[e].shield(12) { 2 } else { 1 };
        self.estates[e].goods[g] = 0;
        self.estates[e].sold[g] += amount;
        self.estates[e].silver += coins;
        if self.mon(4) {
            self.give_workers(1);
        }
        self.tasks.push(Task::Score(points));
        let mut bonuses = vec![];
        for _ in 0..amount {
            let i = self.estates[e].route_sales.len();
            if i >= 3 * self.estates[e].route.len() {
                break;
            }
            let (num, bonus) = ROUTES[self.estates[e].route[i / 3] as usize][i % 3];
            self.estates[e].route_sales.push(g as u8);
            if num == g as u8 + 1 {
                bonuses.push(Task::Bonus(bonus));
            }
        }
        self.tasks.extend(bonuses.into_iter().rev());
        self.offer_effect_order(pending_before);
    }
    pub fn can_plant(&self, slot: usize) -> bool {
        let vines = &self.estate().vines;
        if vines[slot].0 != 0 {
            return false;
        }
        if vines.iter().all(|t| t.0 == 0) {
            return slot < 2;
        }
        vines.iter().enumerate().any(|(i, t)| {
            t.0 != 0
                && VINE_SPACES[i]
                    .1
                    .iter()
                    .any(|&a| VINE_SPACES[slot].1.iter().any(|&b| grapes_touch(a, b)))
        })
    }
    pub fn plant(&mut self, t: Tile, slot: usize, reverse: bool) {
        let (a, b) = t.grapes().unwrap();
        self.estate_mut().vines[slot] = if reverse { Tile::vine(b, a) } else { t };
        if VINE_LAYERS
            .iter()
            .filter(|layer| layer.contains(&slot))
            .any(|layer| layer.iter().all(|&i| self.estate().vines[i].0 != 0))
        {
            self.tasks.push(Task::VineAward);
        }
        let [a, b] = VINE_SPACES[slot].1;
        self.tasks.push(Task::VinePair(a.2, b.2));
    }
    pub fn vine_score(e: &Estate) -> u16 {
        let mut seen = [false; 24];
        let mut areas: [Vec<u16>; 6] = Default::default();
        let color = |i: usize| {
            e.vines[i / 2]
                .grapes()
                .map(|(a, b)| if i.is_multiple_of(2) { a } else { b })
        };
        for i in 0..24 {
            let Some(c) = color(i) else { continue };
            if seen[i] {
                continue;
            }
            let mut open = vec![i];
            seen[i] = true;
            let mut n = 0;
            while let Some(j) = open.pop() {
                n += 1;
                for k in 0..24 {
                    if !seen[k]
                        && color(k) == Some(c)
                        && grapes_touch(VINE_SPACES[j / 2].1[j % 2], VINE_SPACES[k / 2].1[k % 2])
                    {
                        seen[k] = true;
                        open.push(k);
                    }
                }
            }
            areas[c as usize].push(n);
        }
        areas
            .iter_mut()
            .enumerate()
            .map(|(k, a)| {
                a.sort_unstable_by(|a, b| b.cmp(a));
                a.iter()
                    .take(e.vine_tokens[k] as usize)
                    .map(|&n| triangle(n))
                    .sum::<u16>()
            })
            .sum()
    }
    fn end_bonus(&self, e: usize) -> u16 {
        let s = &self.estates[e];
        let mut value = s.silver
            + s.workers / 2
            + s.goods.iter().copied().map(u16::from).sum::<u16>()
            + Self::vine_score(s);
        let mut yellow: u16 = (15..=29)
            .filter(|&n| self.mon_at(e, n))
            .map(|n| self.monastery_points(e, n))
            .sum();
        if (16..=23).chain([29]).any(|n| self.mon_at(e, n)) {
            yellow += 4 * s.count(CRANE);
        }
        value += yellow * if s.shield(10) { 2 } else { 1 };
        value
            + s.shields
                .iter()
                .map(|&(_, n)| {
                    if n < 7 {
                        12
                    } else if n < 13 {
                        8
                    } else {
                        4
                    }
                })
                .sum::<u16>()
                * if s.shield(13) { 2 } else { 1 }
    }
    pub fn finish(&mut self) {
        self.stage = Stage::Over;
        self.tasks.clear();
        let mut winners = vec![];
        let mut teams = vec![];
        let reason;
        let summary;
        if self.mode.solo() {
            let empty = self.estates[0].space();
            let won = empty == 0;
            if won {
                winners.push(self.seats[0].actor_id.clone());
            }
            reason = if won { "duchy_complete" } else { "round_limit" };
            summary = if won {
                format!("第 {} 轮填满 37 格，挑战成功", self.round)
            } else {
                format!("25 轮结束，已建成 {} / 37 格", 37 - empty)
            };
        } else {
            for e in 0..self.estates.len() {
                let bonus = self.end_bonus(e);
                if self.mode.team() {
                    self.estates[e].team_end_bonus = bonus;
                } else {
                    let i = self.players.iter().position(|p| p.estate == e).unwrap();
                    self.players[i].points += bonus;
                }
            }
            let totals: Vec<u16> = (0..self.estates.len())
                .map(|e| self.estate_total(e))
                .collect();
            let top = *totals.iter().max().unwrap();
            if self.mode == Mode::Automa && self.bot.as_ref().unwrap().final_points() >= top {
                reason = "automa_wins";
                summary = format!(
                    "自动机 {} 分，最高领主得分 {} 分，自动机获胜",
                    self.bot.as_ref().unwrap().final_points(),
                    top
                );
            } else {
                let key = |e: usize| {
                    let empty = self.estates[e].space() as i32;
                    if self.mode.team() {
                        (
                            totals[e],
                            if self.flag(CHINESE_TEAM) {
                                -empty
                            } else {
                                empty
                            },
                            0,
                        )
                    } else {
                        (
                            totals[e],
                            -empty,
                            self.track.iter().position(|&p| p == e).unwrap(),
                        )
                    }
                };
                let best = (0..totals.len()).map(key).max().unwrap();
                for (i, p) in self.players.iter().enumerate() {
                    if key(p.estate) == best {
                        winners.push(self.seats[i].actor_id.clone());
                        if self.mode.team() {
                            let id = format!("team_{}", p.estate + 1);
                            if !teams.contains(&id) {
                                teams.push(id);
                            }
                        }
                    }
                }
                reason = if self.mode.team() {
                    "team_score"
                } else {
                    "duchy_score"
                };
                let names = self
                    .seats
                    .iter()
                    .filter(|s| winners.contains(&s.actor_id))
                    .map(|s| s.display_name.as_str())
                    .collect::<Vec<_>>()
                    .join("、");
                summary = format!("{names}以 {top} 分获胜");
            }
        }
        self.summary = summary.clone();
        self.result = Some(VictoryResult {
            winning_teams: teams,
            winner_ids: winners,
            reason: reason.into(),
            summary,
        });
    }
}

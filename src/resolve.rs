//! 提交动作、结清连锁奖励与换手。没有选择余地的步骤自动结算，有选择时交还行动权。
use super::{actions::*, state::*, tile::*};
use plugin_sdk::{PluginRng, abi::*};
use serde_json::json;

impl Game {
    fn pay(&mut self, p: Pay) {
        self.estate_mut().workers -= p.workers;
        match p.source {
            Source::Die(i) => self.players[self.active].used[i] = true,
            Source::Bonus => {
                self.tasks.pop();
            }
            Source::Black => {
                self.bought = true;
                self.estate_mut().silver -= 2;
            }
            Source::Monastery => self.used_six = true,
        }
    }
    fn score_now(&mut self, n: u16) {
        self.players[self.active].points += n;
        if !self.mode.solo() {
            return;
        }
        if self.players[self.active].points >= self.target {
            self.players[self.active].points = 0;
            self.target = self.target.saturating_sub(5).max(5);
            self.tasks.push(Task::Bonus(Bonus::Any));
        } else if self.estate().silver > 0 {
            self.tasks.push(Task::PointWindow);
        }
    }
    fn load(&mut self, d: usize, g: usize) {
        let qty = std::mem::take(&mut self.depots[d][g]);
        self.estate_mut().goods[g] += qty;
    }
    fn settle(&mut self, rng: &mut impl PluginRng, movement: &mut Option<(String, String, Tile)>) {
        loop {
            if self.stage == Stage::Over {
                return;
            }
            if !matches!(self.stage, Stage::Play | Stage::Upkeep) {
                return;
            }
            if self.mode.solo() && self.estate().space() == 0 {
                self.finish();
                return;
            }
            match self.tasks.last().cloned() {
                Some(Task::Score(n)) => {
                    self.tasks.pop();
                    self.score_now(n);
                }
                Some(Task::Income) => {
                    self.tasks.pop();
                    let mines = self.estate().count(MINE);
                    self.estate_mut().silver += mines * if self.estate().shield(8) { 2 } else { 1 };
                    if self.mon(2) && mines > 0 {
                        self.give_workers(mines);
                    }
                }
                Some(Task::Bonus(Bonus::Workers | Bonus::Silver | Bonus::Points)) => {
                    let Some(Task::Bonus(b)) = self.tasks.pop() else {
                        unreachable!()
                    };
                    match b {
                        Bonus::Workers => self.give_workers(4),
                        Bonus::Silver => self.estate_mut().silver += 2,
                        _ => self.score_now(4),
                    }
                }
                Some(Task::Store(t, origin)) if !self.mode.team() && self.fits(Rack::Shared, t) => {
                    self.tasks.pop();
                    self.estate_mut().store.push(t);
                    self.receiving_rack = None;
                    if let Some(Stock(d, i)) = origin {
                        *movement =
                            Some((format!("stock-{d}-{i}"), self.rack_anchor(Rack::Shared), t));
                    }
                }
                Some(Task::BeginTribute) => {
                    self.tasks.pop();
                    let left = self.estate().shields.iter().map(|s| s.1).collect();
                    self.tasks.push(Task::Tribute(left));
                }
                Some(Task::Load { port, second }) => {
                    let allowed = self.loadable(port);
                    if allowed.is_empty() {
                        self.tasks.pop();
                        if !second && self.mon(5) {
                            self.tasks.push(Task::SecondPort(port));
                        }
                    } else {
                        let types = self.estate().goods.iter().filter(|&&n| n > 0).count();
                        let new_types = allowed
                            .iter()
                            .filter(|&&g| self.estate().goods[g] == 0)
                            .count();
                        if self.mode.solo() || types + new_types <= 3 {
                            for g in allowed {
                                self.load(port, g);
                            }
                        } else if let Some(&g) =
                            allowed.iter().find(|&&g| self.estate().goods[g] > 0)
                        {
                            self.load(port, g);
                        } else {
                            return;
                        }
                    }
                }
                Some(Task::VineAward) if self.vine_pool.iter().all(|&n| n == 0) => {
                    self.tasks.pop();
                }
                Some(Task::Tribute(ref left)) if left.is_empty() => {
                    self.tasks.pop();
                }
                Some(Task::SoloExchange) => {
                    self.depots = [[0; 6]; 6];
                    if self.estate().goods.iter().sum::<u8>() < 5
                        || !self.market[BLACK].iter().any(|t| t.0 != 0)
                    {
                        self.tasks.pop();
                    } else {
                        return;
                    }
                }
                Some(_) => return,
                None if self.stage == Stage::Upkeep => self.next_upkeep(rng),
                None if self.players[self.active].used == [true, true] => {
                    let e = self.estate();
                    let can_buy = !self.bought
                        && e.silver >= 2
                        && [BLACK, VINE_STORE, INN_DEPOT]
                            .iter()
                            .any(|&d| self.market[d].iter().any(|t| t.0 != 0));
                    let other = (self.mon(6)
                        && !self.used_six
                        && e.workers >= 2
                        && self.market[..6].iter().flatten().any(|t| t.land() == b't'))
                        || (self.mon(28) && e.silver > 0)
                        || (e.shield(6)
                            && e.copy.is_none()
                            && (self.estates.len() > 1 || self.bot.is_some()));
                    if can_buy || other {
                        return;
                    }
                    self.next_turn(rng);
                }
                None => return,
            }
        }
    }
    pub fn execute(&mut self, offer: Offer, rng: &mut impl PluginRng) -> Vec<NewEvent> {
        let old_round = self.round;
        let actor = self.seats[self.active].actor_id.clone();
        let name = self.seats[self.active].display_name.clone();
        let mut movement = None;
        match offer.op {
            Op::Page(_) | Op::Select(_) | Op::CancelSelection => {
                match offer.op {
                    Op::Page(page) => self.action_page = page,
                    Op::Select(s) => {
                        self.selection = Some(s);
                        self.action_page = 0;
                    }
                    _ => {
                        self.selection = None;
                        self.action_page = 0;
                    }
                }
                return vec![NewEvent {
                    event_type: "duchy_choices".into(),
                    actor_id: Some(actor.clone()),
                    visibility: VisibilityScope::Players {
                        targets: vec![actor],
                    },
                    payload: json!({"page":self.action_page+1}),
                }];
            }
            Op::Mode(m) => {
                self.mode = m;
                self.stage = Stage::Options;
            }
            Op::Preset(f) => self.flags = f,
            Op::Toggle(f) => self.flags ^= f,
            Op::Tier(t) => self.tier = t,
            Op::Modifier(b) => self.modifiers ^= b,
            Op::Target(t) => self.target = t,
            Op::Begin => self.deal(rng),
            Op::Map(n) => {
                let n = if n == 0 {
                    rng.gen_range_usize(1..31) as u8
                } else {
                    n
                };
                self.estate_mut().set_map(n);
                self.stage = Stage::Castle;
            }
            Op::Start(i) => {
                self.estate_mut().cells[i] = CASTLE;
                self.estate_mut().last_placed = Some(i);
                self.setup_estate += 1;
                if self.setup_estate == self.estates.len() {
                    self.start_round(rng);
                } else {
                    self.select_estate();
                }
            }
            Op::Take(stock, p) => {
                self.pay(p);
                let t = self.take(stock);
                self.tasks.push(Task::Store(t, Some(stock)));
            }
            Op::Build(r, k, i, p) => {
                self.pay(p);
                let t = self.rack_mut(r).remove(k);
                movement = Some((self.rack_anchor(r), self.cell_anchor(i), t));
                self.place(t, i);
            }
            Op::Plant(r, k, i, flip, p) => {
                self.pay(p);
                let t = self.rack_mut(r).remove(k);
                movement = Some((
                    self.rack_anchor(r),
                    format!("vine-{}-{i}", self.estate_id()),
                    t,
                ));
                self.plant(t, i, flip);
            }
            Op::Sale(g, p) => {
                self.pay(p);
                self.sale(g);
            }
            Op::Work(p) => {
                self.pay(p);
                if self.mon(13) {
                    self.estate_mut().silver += 1;
                }
                self.give_workers(if self.mon(14) { 4 } else { 2 });
            }
            Op::Keep(r) => {
                if let Some(Task::Store(t, origin)) = self.tasks.pop() {
                    self.rack_mut(r).push(t);
                    self.receiving_rack = None;
                    if let Some(Stock(d, i)) = origin {
                        movement = Some((format!("stock-{d}-{i}"), self.rack_anchor(r), t));
                    }
                }
            }
            Op::Drop(r, k) => {
                self.receiving_rack = Some(r);
                self.rack_mut(r).remove(k);
            }
            Op::End => self.next_turn(rng),
            Op::Skip => {
                self.tasks.pop();
            }
            Op::Port(d) => {
                let second = matches!(self.tasks.pop(), Some(Task::SecondPort(_)));
                if !second {
                    if self.mode.solo() {
                        self.tasks.push(Task::SoloExchange);
                    }
                    if self.estate().shield(5) {
                        self.tasks.push(Task::ShieldGoods);
                    }
                }
                self.tasks.push(Task::Load { port: d, second });
            }
            Op::Load(g) => {
                if let Some(Task::Load { port, .. }) = self.tasks.last() {
                    self.load(*port, g);
                }
            }
            Op::ShieldGoods(g) => {
                self.tasks.pop();
                for d in 0..6 {
                    self.load(d, g);
                }
            }
            Op::Exchange(k) => {
                self.tasks.pop();
                self.take(Stock(BLACK, k));
                self.tasks.push(Task::Store(WILD, Some(Stock(BLACK, k))));
                self.tasks.push(Task::PayGoods(5));
            }
            Op::PayGood(g) => {
                self.estate_mut().goods[g] -= 1;
                if let Some(Task::PayGoods(n)) = self.tasks.pop()
                    && n > 1
                {
                    self.tasks.push(Task::PayGoods(n - 1));
                }
            }
            Op::Direct(s, i) => {
                self.tasks.pop();
                let t = self.take(s);
                movement = Some((format!("stock-{}-{}", s.0, s.1), self.cell_anchor(i), t));
                self.place(t, i);
            }
            Op::Animal(kind) => {
                if let Some(Task::WildAnimal(i)) = self.tasks.pop() {
                    let n = self.herd_points(i, kind);
                    self.tasks.push(Task::Score(n));
                }
            }
            Op::Building(t) => {
                self.tasks.pop();
                self.tasks.push(Task::Bonus(Bonus::building(t).unwrap()));
            }
            Op::Order(flip) => {
                if let Some(Task::VinePair(a, b)) = self.tasks.pop() {
                    let (first, second) = if flip { (b, a) } else { (a, b) };
                    self.tasks.push(Task::Bonus(second));
                    self.tasks.push(Task::Bonus(first));
                }
            }
            Op::FirstEffect(i) => {
                if let Some(Task::ChooseEffect(mut effects)) = self.tasks.pop() {
                    let first = effects.remove(i);
                    if effects.len() == 1 {
                        self.tasks.push(effects.pop().unwrap());
                    } else if !effects.is_empty() {
                        self.tasks.push(Task::ChooseEffect(effects));
                    }
                    self.tasks.push(first);
                }
            }
            Op::Token(color) => {
                self.tasks.pop();
                self.vine_pool[color] -= 1;
                self.estate_mut().vine_tokens[color] += 1;
            }
            Op::PayPoints(n) => {
                self.tasks.pop();
                self.estate_mut().silver -= n;
                self.players[self.active].points += n;
                if self.players[self.active].points == self.target {
                    self.players[self.active].points = 0;
                    self.target = self.target.saturating_sub(5).max(5);
                    self.tasks.push(Task::Bonus(Bonus::Any));
                }
            }
            Op::BuyWorkers => {
                self.estate_mut().silver -= 1;
                self.give_workers(2);
            }
            Op::Shield {
                port,
                index,
                cell,
                workers,
            } => {
                if matches!(self.tasks.last(), Some(Task::Bonus(_))) {
                    self.tasks.pop();
                } else {
                    self.players[self.active].used = [true; 2];
                }
                let n = self.shields[port].remove(index);
                let e = self.estate_mut();
                e.workers -= workers;
                if e.shields.iter().any(|&(c, v)| c == cell && v == 6) {
                    e.copy = None;
                }
                e.shields.retain(|&(c, _)| c != cell);
                e.shields.push((cell, n));
            }
            Op::Change(i, v) => {
                self.changed = true;
                self.players[self.active].dice[i] = v;
            }
            Op::Copy(e) => self.estate_mut().copy = Some(e),
            Op::Tribute(n, method) => {
                let e = self.estate_mut();
                match method {
                    1 => e.silver -= 1,
                    2 => e.workers -= 1,
                    _ => {
                        e.shields.retain(|s| s.1 != n);
                        if n == 6 {
                            e.copy = None;
                        }
                    }
                }
                if let Some(Task::Tribute(left)) = self.tasks.last_mut() {
                    left.retain(|&x| x != n);
                }
            }
            Op::Recover => {
                self.players[self.active].used = [true; 2];
                self.players[self.active].points -= 5;
                self.retired_castles -= 1;
                self.tasks.push(Task::Store(CASTLE, None));
            }
        }
        self.summary = format!("{name} · {}", offer.label);
        self.action_page = 0;
        self.selection = None;
        self.settle(rng, &mut movement);
        let mut payload = json!({"summary":format!("{name} · {}",offer.label)});
        if let Some((from, to, t)) = movement {
            payload["from"] = json!(from);
            payload["to"] = json!(to);
            payload["asset"] = json!(t.art());
            payload["label"] = json!(t.name());
        }
        let mut events = vec![NewEvent {
            event_type: "duchy_action".into(),
            actor_id: Some(actor),
            visibility: VisibilityScope::Public,
            payload,
        }];
        if self.round != old_round {
            events.push(NewEvent {
                event_type: "dice_rolled".into(),
                actor_id: None,
                visibility: VisibilityScope::Public,
                payload: json!({"round":self.round,"white":self.white}),
            });
        }
        if let Some(result) = &self.result {
            events.push(NewEvent {
                event_type: "duchy_finished".into(),
                actor_id: None,
                visibility: VisibilityScope::Public,
                payload: json!({"summary":result.summary}),
            });
        }
        events
    }
}

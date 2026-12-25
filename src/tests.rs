//! 检查完整对局、印刷版图、特殊结算和席位投影。测试使用与宿主相同的随机源接口。
use super::actions::{Op, Source};
use super::map::Map;
use super::state::*;
use super::tile::*;
use super::*;

struct TestRng(u64);
impl PluginRng for TestRng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0.rotate_right(29)
    }
}
fn lobby(n: usize) -> Game {
    Game::lobby(
        "burgundy".into(),
        (0..n)
            .map(|i| PlayerSeatView {
                actor_id: format!("p{}", i + 1),
                seat_no: i as u32 + 1,
                display_name: format!("领主{}", i + 1),
            })
            .collect(),
    )
}
fn play(g: &mut Game, rng: &mut TestRng, test: impl Fn(Op) -> bool) -> Vec<NewEvent> {
    let o = g
        .choices()
        .into_iter()
        .find(|o| test(o.op))
        .unwrap_or_else(|| panic!("阶段 {:?} 无所需动作；等待 {:?}", g.stage, g.tasks.last()));
    let a = o.action();
    let actor = g.seats[g.active].actor_id.clone();
    assert!(g.resolve("旁观者", &a).is_none());
    assert_eq!(g.resolve(&actor, &a).unwrap().op, o.op);
    g.execute(o, rng)
}
fn setup(n: usize, mode: Mode, expanded: bool, rng: &mut TestRng) -> Game {
    let mut g = lobby(n);
    let key = match mode {
        Mode::Individual => "individual", Mode::Automa => "automa",
        Mode::SoloBasic => "solo33", Mode::SoloAdvanced => "solo34",
        Mode::TeamBasic => "team31", Mode::TeamAdvanced => "team32",
    };
    g.open(json!({"mode":key,"components":if expanded {"all"} else {"base"},
        "prefill":expanded,"three_tiles":expanded,"bot_first":expanded,"extra_action":expanded}),rng).unwrap();
    while g.stage != Stage::Play {
        if g.stage == Stage::Map {
            let n = if expanded { 23 } else { 1 };
            play(&mut g, rng, |op| op == Op::Map(n));
        } else {
            play(&mut g, rng, |op| matches!(op, Op::Start(_)));
        }
    }
    g
}
fn viewer(id: &str, access: ViewerAccess) -> ViewerContext {
    ViewerContext {
        viewer_id: id.into(),
        access,
        role_id: None,
        team_id: None,
    }
}
fn collect_stage_components<'a>(node: &'a LayoutNode, out: &mut Vec<&'a StageComponent>) {
    match node {
        LayoutNode::Row { children, .. } | LayoutNode::Column { children, .. } => {
            assert!(!children.is_empty(), "布局容器不得为空");
            for child in children {
                collect_stage_components(child, out);
            }
        }
        LayoutNode::Item { content, .. } => out.push(content),
    }
}
fn stage_components(view: &ProjectedView) -> Vec<&StageComponent> {
    let mut out = Vec::new();
    for d in &view.ui_directives {
        if let UiDirective::Layout { root } = d {
            collect_stage_components(root, &mut out);
        }
    }
    out
}
fn complete(n: usize, mode: Mode, expanded: bool, seed: u64) -> Game {
    let mut rng = TestRng(seed);
    let mut g = setup(n, mode, expanded, &mut rng);
    for _ in 0..900 {
        if g.stage == Stage::Over {
            assert!(g.result.is_some());
            assert!(g.choices().is_empty());
            return g;
        }
        let all = g.choices();
        assert!(!all.is_empty(), "模式 {mode:?} 在第 {} 轮没有动作", g.round);
        let a = &all[0];
        let resolved = g.resolve(&g.seats[g.active].actor_id, &a.action()).unwrap();
        assert_eq!(a.op, resolved.op);
        g.execute(resolved, &mut rng);
    }
    panic!("模式 {mode:?} 未在 900 步内结束")
}
#[test]
fn all_modes_and_expansion_presets_reach_an_ending() {
    for (n, mode) in [
        (2, Mode::Individual),
        (3, Mode::Individual),
        (4, Mode::Individual),
        (4, Mode::TeamBasic),
        (4, Mode::TeamAdvanced),
        (1, Mode::SoloBasic),
        (1, Mode::SoloAdvanced),
        (1, Mode::Automa),
        (2, Mode::Automa),
        (3, Mode::Automa),
    ] {
        for expanded in [false, true] {
            let g = complete(n, mode, expanded, 19);
            assert!(g.round == 25 || mode.solo() && g.estates[0].space() == 0);
            if mode.team() {
                assert_eq!(g.estates.len(), 2);
                assert!(g.result.unwrap().winner_ids.len() >= 2);
            }
        }
    }
}
#[test]
fn seeded_replay_reproduces_state_and_winners() {
    let run = || encode(&complete(3, Mode::Automa, true, 12345)).unwrap();
    assert_eq!(run(), run());
}
#[test]
fn identities_and_modes_follow_participating_seats() {
    let seat = |id: &str, no, kind| RoomPlayer {
        id: id.into(),
        seat_no: no,
        player_type: kind,
        display_name: id.into(),
    };
    let first = seat("甲", 2, PlayerType::RemoteHuman);
    let init = |players| {
        Burgundy.init_game(
            InitGameInput {
                room_id: "r".into(),
                config: json!({}),
                players,
                rng_seed: 0,
            },
            &mut TestRng(5),
        )
    };
    let game = init(vec![
        first.clone(),
        seat("主持", 1, PlayerType::Gm),
        seat("乙", 1, PlayerType::Ai),
    ])
    .unwrap();
    let g = decode(&game.state.data).unwrap();
    assert_eq!(g.seats[0].actor_id, "乙");
    assert_eq!(g.stage, Stage::Map);
    assert!(init(vec![first.clone(), first]).is_err());
    assert!(init(vec![seat("零", 0, PlayerType::LocalHuman)]).is_err());
    for n in 1..=4 {
        for (mode, valid) in [("team31", n == 4), ("solo33", n == 1), ("automa", n < 4)] {
            assert_eq!(lobby(n).open(json!({"mode":mode}), &mut TestRng(5)).is_ok(), valid);
        }
    }
}
#[test]
fn maps_have_reciprocal_edges_and_designated_starts() {
    for n in 1..=34 {
        let m = Map(n);
        assert_eq!(m.sites().len(), m.lands().len());
        assert_eq!(m.sites().len(), if matches!(n, 31 | 32) { 73 } else { 37 });
        assert!(!m.starts(false).is_empty());
        assert!(m.lands().iter().all(|c| LAND.contains(c)));
        for (i, s) in m.sites().iter().enumerate() {
            assert!((1..=6).contains(&s.die));
            for &j in s.near {
                assert!(m.sites()[j as usize].near.contains(&(i as u8)));
            }
            for &j in s.river {
                assert!(m.sites()[j as usize].river.contains(&(i as u8)));
                assert!(!s.near.contains(&j));
            }
        }
    }
    assert_eq!(Map(31).starts(false), vec![36]);
    assert!(Map(32).starts(true).len() > Map(32).starts(false).len());
    assert!(
        Map(32)
            .starts(false)
            .iter()
            .all(|&i| matches!(Map(32).sites()[i].die, 1 | 6))
    );
}
#[test]
fn team_warehouse_choice_anchors_and_private_shelf() {
    let mut rng = TestRng(2);
    let mut g = setup(4, Mode::TeamBasic, false, &mut rng);
    let actor = g.active;
    let own = g.estate_id();
    let partner = actor ^ 1;
    assert_eq!(g.players[partner].estate, own);
    assert_eq!(
        g.track
            .iter()
            .map(|&i| g.players[i].estate)
            .collect::<Vec<_>>(),
        vec![own, 1 - own, own, 1 - own]
    );
    assert_eq!((g.estates[own].workers, g.estates[1 - own].workers), (3, 5));
    assert_eq!(g.estates[own].goods.iter().sum::<u8>(), 3);
    let prev = g
        .choices()
        .into_iter()
        .find(|o| matches!(o.op,Op::Take(_,p) if matches!(p.source,Source::Die(_))))
        .unwrap();
    let Op::Take(stock, _) = prev.op else {
        unreachable!()
    };
    let tile = g.stock(stock);
    let e = g.execute(prev, &mut rng);
    assert!(e[0].payload.get("to").is_none());
    assert!(g.players[actor].store.is_empty());
    assert!(g.choices().iter().any(|o| o.op == Op::Keep(Rack::Shared)));
    let moved = play(&mut g, &mut rng, |op| op == Op::Keep(Rack::Own));
    assert_eq!(
        moved[0].payload["from"],
        format!("stock-{}-{}", stock.0, stock.1)
    );
    assert_eq!(moved[0].payload["to"], format!("personal-{actor}"));
    assert_eq!(g.players[actor].store, vec![tile]);
    assert!(g.estates[own].store.is_empty());
    let event = GameEvent {
        seq: 17,
        event_type: moved[0].event_type.clone(),
        actor_id: moved[0].actor_id.clone(),
        payload: moved[0].payload.clone(),
        visibility: VisibilityScope::Public,
        created_at_ms: 0,
    };
    let cue = serde_json::to_value(view::motion(&[event]).unwrap()).unwrap();
    assert_eq!(cue["cues"][0]["to"]["id"], format!("personal-{actor}"));
    assert_eq!(cue["cues"][0]["card_asset"], tile.art());
    g.active = partner;
    g.estates[own].store.push(WILD);
    g.estates[own].workers = 8;
    assert!(
        g.choices()
            .iter()
            .any(|o| matches!(o.op, Op::Build(Rack::Shared, ..)))
    );
    assert!(
        !g.choices()
            .iter()
            .any(|o| matches!(o.op, Op::Build(Rack::Own, ..)))
    );
    assert_eq!(g.capacity(Rack::Shared), 2);
    assert_eq!(g.capacity(Rack::Own), 2);
}
#[test]
fn solo_rivers_white_die_ship_exchange_and_no_wild_effect() {
    let mut rng = TestRng(8);
    let mut g = setup(1, Mode::SoloBasic, false, &mut rng);
    assert_eq!(
        g.market[..6].iter().flatten().filter(|t| t.0 != 0).count(),
        11
    );
    assert_eq!(g.market[g.white as usize - 1][0], Tile(0));
    let (cell, site) = g
        .estate()
        .layout()
        .sites()
        .iter()
        .enumerate()
        .find(|(_, s)| !s.river.is_empty())
        .unwrap();
    g.estate_mut().cells.fill(Tile(0));
    g.estate_mut().cells[cell] = CASTLE;
    let far = site.river[0] as usize;
    assert!(!site.near.contains(&(far as u8)));
    assert!(g.can_place(WILD, far));
    g.estate_mut().goods = [1, 1, 1, 1, 1, 0];
    g.depots = [[0; 6]; 6];
    g.depots[1][5] = 1;
    g.depots[3][2] = 1;
    g.tasks.push(Task::Ship);
    play(&mut g, &mut rng, |op| op == Op::Port(1));
    assert_eq!(g.estate().goods, [1, 1, 1, 1, 1, 1]);
    assert!(g.depots.iter().flatten().all(|&v| v == 0));
    let before = g.market[BLACK].iter().filter(|t| t.0 != 0).count();
    play(&mut g, &mut rng, |op| matches!(op, Op::Exchange(_)));
    for k in 0..5 {
        play(&mut g, &mut rng, |op| op == Op::PayGood(k));
    }
    assert_eq!(g.estate().goods, [0, 0, 0, 0, 0, 1]);
    assert_eq!(g.estate().store, vec![WILD]);
    assert_eq!(
        g.market[BLACK].iter().filter(|t| t.0 != 0).count() + 1,
        before
    );
    g.place(WILD, far);
    assert!(
        g.tasks
            .iter()
            .all(|t| !matches!(t, Task::Ship | Task::Bonus(_)))
    );
}
#[test]
fn solo_points_reset_and_immediate_ending() {
    let mut rng = TestRng(6);
    let mut g = setup(1, Mode::SoloAdvanced, false, &mut rng);
    g.players[0].points = 46;
    g.estate_mut().silver = 2;
    g.tasks.extend([Task::Score(2), Task::Bonus(Bonus::Place)]);
    play(&mut g, &mut rng, |op| op == Op::Skip);
    play(&mut g, &mut rng, |op| op == Op::PayPoints(2));
    assert_eq!(g.players[0].points, 0);
    assert_eq!(g.target, 45);
    assert_eq!(g.tasks.last(), Some(&Task::Bonus(Bonus::Any)));
    g.estate_mut().cells.fill(WILD);
    play(&mut g, &mut rng, |op| op == Op::Skip);
    assert_eq!(g.result.as_ref().unwrap().reason, "duchy_complete");
    assert_eq!(g.result.as_ref().unwrap().winner_ids, vec!["p1"]);
}
#[test]
fn tribute_precedes_mine_income_and_keeps_only_paid_shields() {
    let mut rng = TestRng(13);
    let mut g = setup(2, Mode::Individual, false, &mut rng);
    let e = g.estate_id();
    g.estates[e].cells[0] = MINE;
    g.estates[e].shields = vec![(1, 8)];
    g.estates[e].silver = 0;
    g.dues = vec![e].into();
    g.round = 5;
    g.next_upkeep(&mut rng);
    // 阶段开始时的废弃奖励充当自动结算入口。
    g.tasks.push(Task::Bonus(Bonus::Place));
    play(&mut g, &mut rng, |op| op == Op::Skip);
    assert!(g.choices().iter().all(|o| o.op == Op::Tribute(8, 0)));
    play(&mut g, &mut rng, |op| op == Op::Tribute(8, 0));
    assert!(g.estates[e].shields.is_empty());
    assert_eq!(g.estates[e].silver, 1);
}
#[test]
fn three_player_phase_b_and_d_replace_only_the_castle() {
    let mut rng = TestRng(72);
    let mut g = setup(3, Mode::Individual, false, &mut rng);
    for phase in 0..5 {
        assert_eq!(g.market[5][1], if phase % 2 == 1 { MINE } else { CASTLE });
        assert_eq!(g.market[1][2], CASTLE);
        if phase < 4 {
            g.round = (phase + 1) * 5;
            g.start_round(&mut rng);
        }
    }
}
#[test]
fn team_and_individual_tiebreaks_follow_the_special_edition() {
    let mut rng = TestRng(12);
    let mut team = setup(4, Mode::TeamBasic, false, &mut rng);
    for e in &mut team.estates {
        e.silver = 0;
        e.workers = 0;
        e.goods = [0; 6];
    }
    let i = team.estates[0].cells.iter().position(|t| t.0 == 0).unwrap();
    team.estates[0].cells[i] = WILD;
    let mut chinese = team.clone();
    chinese.flags |= CHINESE_TEAM;
    chinese.finish();
    assert_eq!(chinese.result.unwrap().winner_ids, vec!["p1", "p2"]);
    team.finish();
    let result = team.result.unwrap();
    assert_eq!(result.winner_ids, vec!["p3", "p4"]);
    assert_eq!(result.winning_teams, vec!["team_2"]);
    let mut solo = setup(2, Mode::Individual, false, &mut rng);
    for e in &mut solo.estates {
        e.silver = 0;
        e.workers = 0;
        e.goods = [0; 6];
    }
    let rear = *solo.track.last().unwrap();
    solo.finish();
    assert_eq!(
        solo.result.unwrap().winner_ids,
        vec![solo.seats[rear].actor_id.clone()]
    );
}
#[test]
fn printed_bonus_rules_for_herds_routes_vineyards_and_monastery_six() {
    let mut rng = TestRng(4);
    let mut g = setup(2, Mode::Individual, true, &mut rng);
    let e = g.estate_id();
    g.estates[e].set_map(1);
    let area = g.estates[e].areas[0];
    let fields: Vec<_> = g.estates[e]
        .areas
        .iter()
        .enumerate()
        .filter(|(_, a)| **a == area)
        .map(|(i, _)| i)
        .collect();
    assert!(fields.len() >= 2);
    g.estates[e].cells[fields[0]] = Tile(21);
    g.estates[e].cells[fields[1]] = Tile(22);
    g.estates[e].cells[18] = Tile(47);
    assert_eq!(g.herd_points(fields[1], 0), 9);
    g.estates[e].route = vec![0];
    g.estates[e].route_sales.clear();
    g.estates[e].goods[1] = 2;
    g.sale(1);
    assert_eq!(g.estates[e].route_sales, vec![1, 1]);
    assert_eq!(g.tasks.last(), Some(&Task::Bonus(Bonus::Any)));
    g.tasks.clear();
    g.estates[e].cells[18] = Tile(46);
    g.estates[e].workers = 6;
    let specials = g
        .choices()
        .into_iter()
        .filter_map(|o| match o.op {
            Op::Take(s, p) if p.source == Source::Monastery => Some(s),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(!specials.is_empty());
    assert!(
        specials
            .iter()
            .all(|s| s.0 < 6 && g.stock(*s).land() == b't')
    );
    let e = &mut g.estates[e];
    e.vine_tokens = [0; 6];
    e.vine_tokens[0] = 2;
    e.vines[0] = Tile::vine(0, 0);
    e.vines[10] = Tile::vine(0, 0);
    assert_eq!(Game::vine_score(e), 6);
    e.vine_tokens[0] = 1;
    assert_eq!(Game::vine_score(e), 3);
}
#[test]
fn permissions_hide_future_sources_and_other_teams_sales() {
    let mut rng = TestRng(11);
    let mut g = setup(4, Mode::TeamAdvanced, true, &mut rng);
    g.estates[0].sold = [2, 0, 1, 0, 0, 0];
    g.estates[1].sold = [0, 3, 0, 0, 0, 0];
    for (i, s) in g.seats.iter().enumerate() {
        let v = g.view(viewer(&s.actor_id, ViewerAccess::Player));
        assert_eq!(v.private_state["sold"], json!(g.estates[i / 2].sold));
        assert_eq!(!v.allowed_actions.is_empty(), i == g.active);
        for banned in ["future_goods", "bags", "tasks", "dues", "sold"] {
            assert!(v.public_state.get(banned).is_none());
        }
        assert!(v.public_state["estates"][0].get("sold").is_none());
        assert!(v.public_state.get("bot").is_none());
        let map = v.public_state["estates"][0]["map"].to_string();
        assert_eq!(v.public_state["maps"][&map][0].as_array().unwrap().len(), 3);
    }
    let sp = g.view(viewer("观众", ViewerAccess::Spectator));
    assert_eq!(sp.private_state, json!({}));
    assert!(sp.allowed_actions.is_empty());
    assert!(
        !sp.ui_directives
            .iter()
            .any(|u| matches!(u, UiDirective::SecretDrawer { .. }))
    );
    let gm = g.view(viewer("主持", ViewerAccess::GameMaster));
    assert_eq!(
        gm.private_state["sold_by_estate"],
        json!([g.estates[0].sold, g.estates[1].sold])
    );
    assert!(gm.allowed_actions.is_empty());
    let mut bot = setup(1, Mode::Automa, true, &mut rng);
    let c = &mut bot.bot.as_mut().unwrap().cards[0];
    c.pieces[0] = Tile(68);
    c.wild[0] = true;
    let b = bot.public()["bot"].clone();
    assert!(b.get("deck").is_none());
    assert!(b.get("wild").is_none());
    assert_eq!(b["counties"][0]["pieces"][0], 5);
}
#[test]
fn named_panels_follow_the_phase_and_preserve_standard_actions() {
    let opening = lobby(2);
    let playing = setup(2, Mode::Individual, true, &mut TestRng(16));
    let mut finished = playing.clone();
    finished.finish();
    for game in [&opening, &playing, &finished] {
        let active = &game.seats[game.active].actor_id;
        for (id, access) in [
            (active.as_str(), ViewerAccess::Player),
            ("旁观", ViewerAccess::Spectator),
            ("全局", ViewerAccess::AuthorizedReplay),
        ] {
            let v = game.view(viewer(id, access));
            let mut ui = v.ui_directives.iter();
            let Some(UiDirective::Layout { root }) = ui.next() else {
                panic!("顶层舞台指令应为 layout");
            };
            let components = stage_components(&v);
            assert!(
                matches!(components.first(), Some(StageComponent::NamedSandboxPanel { panel_id }) if panel_id == "map"),
                "地图须在舞台首位挂载"
            );
            if game.round > 0 {
                assert!(matches!(root, LayoutNode::Row { children, .. } if children.len() == 2));
                assert!(
                    matches!(components.get(1), Some(StageComponent::NamedSandboxPanel { panel_id }) if panel_id == "ledger")
                );
                assert_eq!(components.len(), 2);
            } else {
                assert!(matches!(root, LayoutNode::Item { .. }));
                assert_eq!(components.len(), 1);
            }
            assert!(ui.all(|d| matches!(d, UiDirective::SecretDrawer { .. })));
            assert!(
                !components
                    .iter()
                    .any(|c| matches!(c, StageComponent::TableScene { .. }))
            );
            let wire = serde_json::to_value(&v.ui_directives).unwrap();
            assert_eq!(wire[0]["component"], "layout");
            if game.round > 0 {
                assert_eq!(wire[0]["root"]["kind"], "row");
                assert_eq!(
                    wire[0]["root"]["children"][0]["content"],
                    json!({"component":"sandbox_panel","panel_id":"map"})
                );
                assert_eq!(wire[0]["root"]["children"][0]["width"], json!({"fr": 3}));
                assert_eq!(wire[0]["root"]["children"][0]["height"], json!({"vh": 78}));
                assert_eq!(wire[0]["root"]["children"][0]["min_width"], 520);
                assert_eq!(
                    wire[0]["root"]["children"][1]["content"],
                    json!({"component":"sandbox_panel","panel_id":"ledger"})
                );
                assert_eq!(wire[0]["root"]["children"][1]["width"], json!({"fr": 1}));
                assert_eq!(wire[0]["root"]["children"][1]["height"], json!({"vh": 78}));
                assert_eq!(wire[0]["root"]["children"][1]["min_width"], 260);
                assert_eq!(wire[0]["root"]["children"][1]["max_width"], 360);
            } else {
                assert_eq!(
                    wire[0]["root"],
                    json!({
                        "kind": "item",
                        "height": {"vh": 78},
                        "content": {"component":"sandbox_panel","panel_id":"map"}
                    })
                );
            }
        }
    }
}

#[test]
fn sandbox_schema_offers_exactly_the_same_choices() {
    let mut rng = TestRng(21);
    let mut g = setup(4, Mode::TeamBasic, true, &mut rng);
    let v = g.view(viewer(&g.seats[g.active].actor_id, ViewerAccess::Player));
    assert!(
        !stage_components(&v)
            .iter()
            .any(|u| matches!(u, StageComponent::TableScene { .. })),
        "不再下发重复的 TableScene"
    );
    let expected: BTreeSet<_> = g
        .choices()
        .into_iter()
        .map(|o| (o.group.to_owned(), o.label))
        .collect();
    let mut from_schema = BTreeSet::new();
    for a in &v.allowed_actions {
        let f = &a.payload_schema["properties"]["choice"];
        let labels = f["enum"].as_array().unwrap();
        assert_eq!(labels.len(), f["x-art"].as_array().unwrap().len());
        assert_eq!(labels.len(), f["x-board-targets"].as_array().unwrap().len());
        assert_eq!(labels.len(), f["x-board-sources"].as_array().unwrap().len());
        for name in labels {
            from_schema.insert((a.action_type.clone(), name.as_str().unwrap().to_owned()));
        }
    }
    assert_eq!(from_schema, expected);
    let legal = g.choices().remove(0).action();
    let actor = g.seats[g.active].actor_id.clone();
    let mut spoof = legal.clone();
    spoof.payload["points"] = json!(100);
    assert!(g.resolve(&actor, &spoof).is_none());
    let mut stale = legal;
    stale.action_type = "undeclared".into();
    assert!(g.resolve(&actor, &stale).is_none());
    play(&mut g, &mut rng, |o| matches!(o, Op::Take(..)));
}

#[test]
fn large_warehouses_and_paged_locations_are_reachable_without_spending_dice() {
    let mut rng = TestRng(42);
    let mut g = setup(4, Mode::TeamAdvanced, true, &mut rng);
    let e = g.estate_id();
    g.estates[e].workers = 12;
    g.estates[e].shields.extend([(0, 4), (1, 18)]);
    g.estates[e].store = vec![
        CASTLE,
        MINE,
        SHIP,
        INN,
        TOWER,
        LODGE,
        HALL,
        Tile::vine(0, 1),
    ];
    let before = g.public();
    let next = g
        .choices()
        .into_iter()
        .find(|o| matches!(o.op, Op::Page(_)))
        .expect("多页行动");
    assert!(!next.page_targets.is_empty());
    let event = g.execute(next, &mut rng).remove(0);
    assert!(matches!(event.visibility, VisibilityScope::Players { .. }));
    assert_eq!(g.public(), before);
    play(&mut g, &mut rng, |o| o == Op::Page(0));
    play(&mut g, &mut rng, |o| {
        o == Op::Select(Selection::Stored(Rack::Shared, 1))
    });
    assert!(
        g.choices()
            .iter()
            .any(|o| matches!(o.op, Op::Build(Rack::Shared, 1, ..)))
    );
    assert_eq!(g.players[g.active].used, [false; 2]);
    play(&mut g, &mut rng, |o| o == Op::CancelSelection);
    assert_eq!(g.public(), before);
}

#[test]
fn double_tiles_cannot_be_split_between_team_warehouses() {
    let mut rng = TestRng(24);
    let mut g = setup(4, Mode::TeamBasic, false, &mut rng);
    g.estate_mut().store = vec![TOWER, MINE];
    let a = g.active;
    g.players[a].store = vec![LODGE, SHIP];
    g.tasks.push(Task::Store(Tile::vine(0, 1), None));
    play(&mut g, &mut rng, |op| op == Op::Drop(Rack::Own, 0));
    assert!(
        g.choices()
            .iter()
            .all(|o| matches!(o.op, Op::Drop(Rack::Own, _)))
    );
    play(&mut g, &mut rng, |op| op == Op::Drop(Rack::Own, 0));
    play(&mut g, &mut rng, |op| op == Op::Keep(Rack::Own));
    assert_eq!(g.players[a].store, vec![Tile::vine(0, 1)]);
    assert_eq!(g.estate().store, vec![TOWER, MINE]);
}

#[test]
fn solo_challenges_can_be_won_through_offered_actions() {
    for (mode, seed) in [(Mode::SoloBasic, 1), (Mode::SoloAdvanced, 2)] {
        let mut rng = TestRng(seed);
        let mut g = lobby(1);
        g.open(json!({"mode": if mode == Mode::SoloBasic {"solo33"} else {"solo34"}, "target":5}), &mut rng).unwrap();
        if g.stage == Stage::Castle {
            play(&mut g, &mut rng, |op| matches!(op, Op::Start(_)));
        }
        for _ in 0..500 {
            if g.stage == Stage::Over {
                break;
            }
            let offer = g.choices().remove(0);
            g.execute(offer, &mut rng);
        }
        assert_eq!(g.result.unwrap().reason, "duchy_complete");
        assert_eq!(g.estates[0].space(), 0);
        assert!(g.round <= 25);
    }
}

#[test]
fn solo_can_resolve_sale_points_before_a_trade_route_reward() {
    let mut rng = TestRng(7);
    let mut g = setup(1, Mode::SoloBasic, false, &mut rng);
    g.estate_mut().route = vec![0];
    g.estate_mut().goods[1] = 1;
    g.estate_mut().silver = 0;
    g.players[0].points = 48;
    g.sale(1);
    let o = g
        .choices()
        .into_iter()
        .find(|o| o.label.contains("获得 2 分"))
        .unwrap();
    g.execute(o, &mut rng);
    assert_eq!(g.target, 45);
    assert!(matches!(
        g.tasks.as_slice(),
        [Task::Bonus(Bonus::Any), Task::Bonus(Bonus::Any)]
    ));
}

#[test]
fn panel_centers_match_every_printed_site() {
    let panel = include_str!("../ui_bundle/panel.js").replace("\r\n", "\n");
    let raw = panel.split_once("const boardCenters = ").unwrap().1.split_once("\n}\n").unwrap().0;
    let centers: std::collections::BTreeMap<u8, Vec<[u16; 2]>> =
        serde_json::from_str(&format!("{raw}}}")).unwrap();
    for n in 1..=34 {
        let expected = Map(n).sites().iter().map(|s| [s.x, s.y]).collect::<Vec<_>>();
        assert_eq!(centers[&n.max(30)], expected, "版图 {n}");
    }
}

#[test]
fn room_options_skip_fixed_castles_and_restrict_expansions() {
    let mut rng = TestRng(6);
    let mut team = lobby(4);
    team.open(json!({"mode":"team31"}), &mut rng).unwrap();
    assert_eq!(team.stage, Stage::Play);
    assert!(team.estates.iter().all(|e| e.cells[36] == CASTLE));
    for config in [
        json!({"mode":"solo33", "target": 52}),
        json!({"mode":"automa", "tier": 3}),
        json!({"mode":"automa", "components":"custom", "inns":true}),
        json!({"mode":"solo34", "reduced_vines":true}),
    ] {
        assert!(lobby(1).open(config, &mut rng).is_err());
    }
    let mut g = lobby(2);
    g.open(json!({"mode":"automa","components":"all","random_map":true,
        "reduced_vines":true,"tier":2,"bot_first":true}), &mut rng).unwrap();
    assert!(g.flag(VINES) && g.flag(REDUCED_VINES) && !g.flag(INNS));
    assert_eq!((g.tier,g.modifiers),(2,4));
    assert_ne!(g.stage, Stage::Map);
}

#[test]
fn region_preview_counts_only_the_completed_area() {
    let mut g=setup(2,Mode::Individual,false,&mut TestRng(7));
    let estate=g.estate_mut();
    let area=estate.areas[0];
    for i in 0..estate.cells.len() {
        if estate.areas[i]==area {estate.cells[i]=CASTLE;}
    }
    estate.cells[0]=Tile(0);
    let points=g.region_award(CASTLE,0);
    assert!(points>g.season_points());
    g.place(CASTLE,0);
    assert!(g.tasks.iter().any(|t|matches!(t,Task::Score(n) if *n==points)));
}

#[test]
fn duchy_report_is_seat_bound() {
    let g = setup(2, Mode::Individual, false, &mut TestRng(7));
    let who = viewer(&g.seats[0].actor_id, ViewerAccess::Player);
    let fetch = |id: &str| g.report(&who, AgentQuery::Get {
        resource: "duchy".into(), id: id.into(), cursor: None, limit: 1,
    });
    assert!(matches!(fetch("duchy-0"), Some(AgentQueryResult::Detail { items, .. }) if items.len() == 1));
    assert!(matches!(fetch("duchy-1"), Some(AgentQueryResult::Detail { items, .. }) if items.is_empty()));
    let guest = viewer(&who.viewer_id, ViewerAccess::Spectator);
    assert_eq!(g.report(&guest, AgentQuery::Describe), None);
}

#[test]
fn region_preview_includes_inn_shield_and_phase_once() {
    let mut g = setup(2, Mode::Individual, false, &mut TestRng(7));
    let e = g.estate_mut();
    e.shields.push((0, 17));
    let area = e.areas[0];
    let mut size = 0;
    for (i, cell) in e.cells.iter_mut().enumerate() {
        if e.areas[i] == area {
            *cell = CASTLE;
            size += 1;
        }
    }
    e.cells[0] = Tile(0);
    for round in [1, 6, 21] {
        g.round = round;
        assert_eq!(g.region_award(INN, 0), triangle((size + 2).min(9)) + g.season_points());
    }
}

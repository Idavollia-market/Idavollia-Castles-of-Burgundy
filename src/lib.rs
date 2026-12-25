//! 勃艮第城堡特别版规则入口。无 WASI 的无状态插件为真人、远端和 AI 席位使用相同的动作裁决。
mod actions;
mod automa;
mod layouts;
mod map;
mod resolve;
mod room;
mod score;
mod state;
#[cfg(test)]
mod tests;
mod tile;
mod tile_text;
mod view;

use plugin_sdk::{AtpPlugin, PluginRng, abi::*, export_plugin};
use serde_json::{Value, json};
use state::{Game, Stage};
use std::collections::{BTreeMap, BTreeSet};

/// 在宿主确定性随机流与裁剪视图契约下运行公国经营规则。
#[derive(Default)]
pub struct Burgundy;

fn decode(v: &Value) -> Result<Game, AbiError> {
    serde_json::from_value(v.clone()).map_err(|e| AbiError::new("invalid_state", e.to_string()))
}
fn encode(g: &Game) -> Result<Value, AbiError> {
    serde_json::to_value(g).map_err(|e| AbiError::new("state_encode", e.to_string()))
}
fn identities(g: &Game) -> BTreeMap<String, PlayerIdentity> {
    g.seats
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                s.actor_id.clone(),
                PlayerIdentity {
                    role_id: Some("duke".into()),
                    team_id: g.mode.team().then(|| format!("team_{}", i / 2 + 1)),
                },
            )
        })
        .collect()
}
impl AtpPlugin for Burgundy {
    fn init_game(
        &self,
        mut input: InitGameInput,
        rng: &mut impl PluginRng,
    ) -> Result<InitGameOutput, AbiError> {
        input.players.retain(|p| p.player_type != PlayerType::Gm);
        input.players.sort_unstable_by_key(|p| p.seat_no);
        let mut ids = BTreeSet::new();
        if !(1..=4).contains(&input.players.len())
            || input
                .players
                .windows(2)
                .any(|p| p[0].seat_no == p[1].seat_no)
            || input.players.iter().any(|p| {
                p.seat_no == 0
                    || p.id.trim().is_empty()
                    || p.display_name.trim().is_empty()
                    || p.player_type == PlayerType::Npc
                    || !ids.insert(p.id.as_str())
            })
        {
            return Err(AbiError::new(
                "invalid_players",
                "需要 1 至 4 个有效玩家席位，座号及标识必须唯一",
            ));
        }
        let mut g = Game::lobby(
            input.room_id,
            input
                .players
                .into_iter()
                .map(|p| PlayerSeatView {
                    actor_id: p.id,
                    seat_no: p.seat_no,
                    display_name: p.display_name,
                })
                .collect(),
        );
        g.open(input.config, rng)?;
        Ok(InitGameOutput {
            state: PluginState {
                phase: g.phase(),
                data: encode(&g)?,
                identities: identities(&g),
            },
            events: vec![NewEvent {
                event_type: "duchy_created".into(),
                actor_id: None,
                visibility: VisibilityScope::Public,
                payload: json!({"summary":g.summary}),
            }],
        })
    }
    fn validate_action(&self, input: ValidateActionInput) -> Result<ValidationResult, AbiError> {
        let g = decode(&input.state)?;
        Ok(if g.resolve(&input.actor_id, &input.action).is_some() {
            ValidationResult::Valid
        } else {
            ValidationResult::Invalid {
                code: "illegal_choice".into(),
                message: "当前席位、骰子、费用或落点不满足这项行动".into(),
                hint: Some("请从最新局面列出的行动中选择".into()),
            }
        })
    }
    fn apply_action(
        &self,
        input: ApplyActionInput,
        rng: &mut impl PluginRng,
    ) -> Result<ApplyActionOutput, AbiError> {
        let mut g = decode(&input.state.data)?;
        let offer = g
            .resolve(&input.actor_id, &input.action)
            .ok_or_else(|| AbiError::new("illegal_choice", "该行动在当前局面不可用"))?;
        let old = g.phase();
        let events = g.execute(offer, rng);
        let phase = g.phase();
        // 同席位连续使用骰子、响应奖励也需要新的授权序号，避免上一帧点选重复生效。
        let reenter_phase =
            g.stage != Stage::Over && old.name == phase.name && old.round_num == phase.round_num;
        Ok(ApplyActionOutput {
            state: PluginState {
                phase,
                data: encode(&g)?,
                identities: identities(&g),
            },
            events,
            reenter_phase,
        })
    }
    fn get_fallback_action(
        &self,
        input: FallbackActionInput,
    ) -> Result<Option<GameAction>, AbiError> {
        let g = decode(&input.state.data)?;
        Ok(
            if g.stage != Stage::Over && g.seats[g.active].actor_id == input.actor_id {
                g.choices().first().map(|o| o.action())
            } else {
                None
            },
        )
    }
    fn check_victory(&self, input: CheckVictoryInput) -> Result<Option<VictoryResult>, AbiError> {
        Ok(decode(&input.state)?.result)
    }
    fn query_agent_context(&self, input: QueryAgentContextInput) -> Result<Option<AgentQueryResult>, AbiError> {
        if input.viewer.access != ViewerAccess::Player { return Ok(None); }
        let game = decode(&input.state.data)?;
        Ok(game.report(&input.viewer, input.query))
    }

    fn project_view(&self, input: ProjectViewInput) -> Result<ProjectedView, AbiError> {
        Ok(decode(&input.state.data)?.view(input.viewer))
    }
    fn project_presentation(
        &self,
        input: ProjectPresentationInput,
    ) -> Result<Option<Presentation>, AbiError> {
        Ok(view::motion(&input.step_events))
    }
}
export_plugin!(Burgundy);

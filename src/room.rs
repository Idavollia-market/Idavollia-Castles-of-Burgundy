//! 房间规则与领地准备。仅在有多种合法布局时请求玩家操作。
use crate::state::*;
use plugin_sdk::{PluginRng, abi::AbiError};
use serde::Deserialize;
use serde_json::Value;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    mode: Option<String>,
    components: Option<String>,
    random_map: bool,
    target: Option<u16>,
    tier: Option<usize>,
    chinese_team: bool,
    link_castle: bool,
    reduced_vines: bool,
    extra: bool,
    white_tiles: bool,
    inns: bool,
    route: bool,
    shields: bool,
    vines: bool,
    border: bool,
    prefill: bool,
    three_tiles: bool,
    bot_first: bool,
    extra_action: bool,
}

impl Game {
    pub(super) fn open(&mut self, config: Value, rng: &mut impl PluginRng) -> Result<(), AbiError> {
        let invalid = || AbiError::new("invalid_config", "领地、扩展或难度与人数及玩法不匹配");
        let rules: Rules = serde_json::from_value(config).map_err(|_| invalid())?;
        let n = self.players.len();
        let default_mode = if n == 1 { "solo33" } else { "individual" };
        self.mode = match rules.mode.as_deref().unwrap_or(default_mode) {
            "individual" if n >= 2 => Mode::Individual,
            "solo33" if n == 1 => Mode::SoloBasic,
            "solo34" if n == 1 => Mode::SoloAdvanced,
            "team31" if n == 4 => Mode::TeamBasic,
            "team32" if n == 4 => Mode::TeamAdvanced,
            "automa" if n < 4 => Mode::Automa,
            _ => return Err(invalid()),
        };
        let supported = self.supported();
        self.flags = match rules.components.as_deref().unwrap_or("base") {
            "base" => 0,
            "all" => supported & !(LINK_CASTLE | REDUCED_VINES | CHINESE_TEAM),
            "custom" => {
                let mut flags = 0;
                for (enabled, flag) in [
                    (rules.extra, EXTRA),
                    (rules.white_tiles, WHITE_TILES),
                    (rules.inns, INNS),
                    (rules.route, ROUTE),
                    (rules.shields, SHIELDS),
                    (rules.vines, VINES),
                    (rules.border, BORDER),
                ] {
                    if enabled {
                        flags |= flag;
                    }
                }
                flags
            }
            _ => return Err(invalid()),
        };
        if rules.link_castle {
            self.flags |= LINK_CASTLE;
        }
        if rules.chinese_team {
            self.flags |= CHINESE_TEAM;
        }
        if rules.reduced_vines {
            if !self.flag(VINES) {
                return Err(invalid());
            }
            self.flags |= REDUCED_VINES;
        }
        if self.flags & !supported != 0 {
            return Err(invalid());
        }
        self.random_map = rules.random_map && self.mode.board() == 1;
        if self.mode.solo() {
            self.target = rules.target.unwrap_or(50);
            if !(5..=100).contains(&self.target) || self.target % 5 != 0 {
                return Err(invalid());
            }
        }
        if self.mode == Mode::Automa {
            self.tier = rules.tier.unwrap_or(1);
            if self.tier > 2 {
                return Err(invalid());
            }
            self.modifiers = u8::from(rules.prefill)
                | (u8::from(rules.three_tiles) << 1)
                | (u8::from(rules.bot_first) << 2)
                | (u8::from(rules.extra_action) << 3);
        }
        self.deal(rng);
        self.summary = format!("{}，领地与供应准备完毕。", self.mode.name());
        Ok(())
    }
}

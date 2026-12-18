//! 版图几何与城镇、牧场的连通关系。河流只连接单人领地的放置位置。
use super::layouts::*;
use super::tile::land_name;

pub(super) struct Site {
    // 原版印刷坐标用于测试面板映射，运行时只需要规则拓扑。
    #[cfg_attr(not(test), allow(dead_code))]
    pub x: u16,
    #[cfg_attr(not(test), allow(dead_code))]
    pub y: u16,
    pub die: u8,
    pub near: &'static [u8],
    pub river: &'static [u8],
}
#[derive(Clone, Copy)]
pub(super) struct Map(pub u8);
impl Map {
    pub fn sites(self) -> &'static [Site] {
        match self.0 {
            31 => TEAM_BEGINNER,
            32 => TEAM_ADVANCED,
            33 => SOLO_BEGINNER,
            34 => SOLO_ADVANCED,
            _ => REGULAR,
        }
    }
    pub fn lands(self) -> &'static [u8] {
        LANDS[self.0 as usize - 1]
    }
    pub fn cell_name(self, i: usize) -> String {
        format!(
            "{}号{}（{}点）",
            i + 1,
            land_name(self.lands()[i]),
            self.sites()[i].die
        )
    }
    pub fn areas(self) -> Vec<u8> {
        let land = self.lands();
        let mut ids = vec![u8::MAX; land.len()];
        for start in 0..land.len() {
            if ids[start] != u8::MAX {
                continue;
            }
            ids[start] = start as u8;
            let mut stack = vec![start];
            while let Some(i) = stack.pop() {
                for &n in self.sites()[i].near {
                    let n = n as usize;
                    if ids[n] == u8::MAX && land[n] == land[i] {
                        ids[n] = start as u8;
                        stack.push(n);
                    }
                }
            }
        }
        ids
    }
    pub fn starts(self, chinese_team: bool) -> Vec<usize> {
        self.lands()
            .iter()
            .enumerate()
            .filter(|&(i, &c)| {
                c == b'r'
                    && match self.0 {
                        31 => i == 36,
                        32 => chinese_team || matches!(self.sites()[i].die, 1 | 6),
                        _ => true,
                    }
            })
            .map(|(i, _)| i)
            .collect()
    }
}
/// 印刷在领地外框上的三条直线，每条经过五个格子。
pub(super) const BORDER_PATHS: [[usize; 5]; 3] =
    [[4, 5, 6, 7, 8], [9, 16, 23, 29, 34], [14, 20, 26, 31, 35]];

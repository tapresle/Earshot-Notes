use std::collections::BTreeSet;

use super::tiles::Tile;

const FEWEST_TILES: usize = 3;

#[derive(Debug, Default)]
pub struct TileOrder {
    view: Option<&'static str>,
    names: Vec<String>,
    speaker: Option<String>,
    marks_seen: bool,
}

impl TileOrder {
    pub fn speaker(
        &mut self,
        view: Option<&'static str>,
        tiles: &[Tile],
        transcript: Option<&str>,
    ) -> Option<String> {
        if view.is_none() || view != self.view {
            *self = Self {
                view,
                ..Self::default()
            };
        }
        self.marks_seen |= tiles.iter().any(|tile| tile.active);
        let names: Vec<String> = tiles.iter().map(|tile| tile.name.clone()).collect();
        let confirmed = names.last().map(String::as_str) == transcript;
        let still_last = names.last() == self.names.last();
        self.speaker = if confirmed || (!still_last && moved_to_end(&self.names, &names)) {
            names.last().cloned()
        } else if still_last {
            self.speaker.take()
        } else {
            None
        };
        self.names = names;
        let distinct: BTreeSet<&String> = self.names.iter().collect();
        if view.is_none() || self.marks_seen || distinct.len() < self.names.len() {
            return None;
        }
        self.speaker.clone()
    }
}

fn moved_to_end(before: &[String], after: &[String]) -> bool {
    let Some((last, rest)) = after.split_last() else {
        return false;
    };
    after.len() >= FEWEST_TILES
        && before.len() == after.len()
        && before.iter().filter(|name| *name != last).eq(rest)
}

#[cfg(test)]
mod tests;

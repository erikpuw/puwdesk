//! What has been caught and grown, kept in a file of its own beside the settings.

use super::{
    data::{CROPS, FISH, GOODS, POND_KINDS, TREE_KINDS},
    game::{FULL_TREE, Plot, RIPE},
    terrain::{BEDS, TREES},
};
use crate::settings::replace_file;
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

pub const FILE: &str = "fishing-island.json";
const MAX_FILE: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catch {
    pub count: u32,
    /// The largest one, in centimetres.
    pub best: u32,
}
impl Catch {
    pub fn add(&mut self, size: u32) {
        self.count = self.count.saturating_add(1);
        self.best = self.best.max(size);
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub plot: Plot,
    /// Ripe fruit on it; the fraction is the one still growing.
    pub fruit: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// By place in `FISH`.
    pub caught: Vec<Catch>,
    /// By place in `GOODS`.
    pub goods: Vec<u32>,
    pub beds: Vec<Plot>,
    pub trees: Vec<Tree>,
    pub pond: Plot,
    /// Seconds since 1970 when the chickens, and the dog and the cat, were last fed.
    pub fed: [Option<u64>; 2],
    /// Seconds since 1970 when the eggs of the chickens, and of the ducks, were last gathered.
    pub gathered: [Option<u64>; 2],
    /// Seconds since 1970 when all of this was true.
    pub saved_at: Option<u64>,
}
impl Default for Progress {
    fn default() -> Self {
        let beds = [[0, 3], [1, 2], [2, 3], [3, 0], [3, 1], [4, 3]];
        let ripe = |kind| Tree {
            plot: Plot::new(kind, RIPE),
            fruit: FULL_TREE,
        };
        Self {
            caught: vec![Catch::default(); FISH.len()],
            goods: vec![0; GOODS.len()],
            beds: beds
                .map(|[kind, stage]| Plot::new(kind, stage as u8))
                .into(),
            trees: vec![
                ripe(0),
                ripe(1),
                Tree {
                    plot: Plot::new(2, 0),
                    fruit: 0.,
                },
                ripe(3),
                ripe(4),
            ],
            pond: Plot::new(0, 2),
            fed: [None; 2],
            gathered: [None; 2],
            saved_at: None,
        }
    }
}
impl Progress {
    /// A missing file is a new island. A damaged one is set aside, never overwritten.
    pub fn load(path: &Path) -> Self {
        let bytes = match fs::metadata(path).and_then(|file| {
            if file.len() > MAX_FILE {
                return Err(ErrorKind::InvalidData.into());
            }
            fs::read(path)
        }) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Self::default(),
            Err(_) => Vec::new(),
        };
        if let Some(progress) = serde_json::from_slice(&bytes).ok().and_then(Self::checked) {
            return progress;
        }
        let _ = fs::rename(path, path.with_extension("broken.json"));
        Self::default()
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        replace_file(path, &bytes).map_err(|e| e.to_string())
    }
    /// Files from before a fish or a crop was added are shorter; anything else odd is damage.
    fn checked(mut self) -> Option<Self> {
        const OLD_TREES: usize = 3;
        const COUNT: usize = TREES.len();
        let good = |plot: &Plot, kinds: usize| {
            plot.kind < kinds
                && plot.stage <= RIPE
                && (0. ..=1.).contains(&plot.grown)
                && (0. ..=1.).contains(&plot.care)
        };
        let sound = self.caught.len() <= FISH.len()
            && self.goods.len() <= GOODS.len()
            && self.beds.len() == BEDS.len()
            && matches!(self.trees.len(), OLD_TREES | COUNT)
            && self.beds.iter().all(|bed| good(bed, CROPS))
            && self.trees.iter().all(|tree| {
                good(&tree.plot, TREE_KINDS) && (0. ..=FULL_TREE).contains(&tree.fruit)
            })
            && good(&self.pond, POND_KINDS);
        if self.trees.len() == OLD_TREES {
            // The third was a second mango until every kind got a place of its own.
            self.trees[2].plot.kind = 2;
            self.trees
                .extend_from_slice(&Self::default().trees[OLD_TREES..]);
        }
        self.caught.resize(FISH.len(), Catch::default());
        self.goods.resize(GOODS.len(), 0);
        sound.then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_island_from_before_the_new_trees_keeps_its_harvest() {
        let mut old = Progress::default();
        old.trees.truncate(3);
        old.trees[2].plot = Plot::new(0, 2);
        old.goods.truncate(8);
        old.goods[7] = 4;
        let new = old.checked().unwrap();
        assert_eq!(new.goods[7..], [4, 0, 0, 0, 0, 0]);
        let kinds: Vec<_> = new.trees.iter().map(|t| t.plot.kind).collect();
        assert_eq!(kinds, [0, 1, 2, 3, 4]);
        assert_eq!(
            (new.trees[2].plot.stage, new.trees[4].plot.stage),
            (2, RIPE)
        );
    }
    #[test]
    fn progress_survives_a_restart_and_damage_is_set_aside() {
        let folder = std::env::temp_dir().join(format!("puwdesk-island-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(FILE);
        let mut progress = Progress::load(&file);
        assert_eq!(progress, Progress::default());
        progress.caught[3].add(17);
        progress.saved_at = Some(1);
        progress.fed = [None, Some(1)];
        progress.gathered = [Some(2), None];
        progress.save(&file).unwrap();
        assert_eq!(Progress::load(&file), progress);
        fs::write(&file, b"{\"beds\":[]}").unwrap();
        assert_eq!(Progress::load(&file), Progress::default());
        assert!(folder.join("fishing-island.broken.json").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}

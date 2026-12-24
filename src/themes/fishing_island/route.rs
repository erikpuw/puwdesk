//! Finding a way around the beds, trees, rocks and the pond.

use super::terrain::{H, Point, W, is_free, lerp};
use std::{cmp::Reverse, collections::BinaryHeap, f32::consts::TAU};

/// The ground is judged in squares of 4 pixels, and only once each.
const SQUARE: f32 = 4.;
const COLUMNS: usize = (W / SQUARE) as usize;
const ROWS: usize = (H / SQUARE) as usize;
/// Paths are searched on a coarser grid, then pulled straight.
const CELL: f32 = 12.;
const WIDE: usize = (W / CELL) as usize;
const TALL: usize = (H / CELL) as usize;

pub struct Walk {
    known: Vec<Option<bool>>,
}
impl Default for Walk {
    fn default() -> Self {
        Self {
            known: vec![None; COLUMNS * ROWS],
        }
    }
}
impl Walk {
    pub fn free(&mut self, [x, y]: Point) -> bool {
        if !(0. ..W).contains(&x) || !(0. ..H).contains(&y) {
            return false;
        }
        let (i, j) = ((x / SQUARE) as usize, (y / SQUARE) as usize);
        *self.known[j * COLUMNS + i]
            .get_or_insert_with(|| is_free((i as f32 + 0.5) * SQUARE, (j as f32 + 0.5) * SQUARE))
    }
    /// The closest point he can stand on, or `stay` when there is none around.
    pub fn nearest(&mut self, to: Point, stay: Point) -> Point {
        if self.free(to) {
            return to;
        }
        for ring in 1..117 {
            let d = ring as f32 * 6.;
            for i in 0..24 {
                let a = i as f32 / 24. * TAU;
                let p = [to[0] + a.cos() * d, to[1] + a.sin() * d * 0.7];
                if self.free(p) {
                    return p;
                }
            }
        }
        stay
    }
    fn clear(&mut self, a: Point, b: Point) -> bool {
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / 6.).ceil() as i32;
        (1..steps).all(|i| {
            let t = i as f32 / steps as f32;
            self.free([lerp(a[0], b[0], t), lerp(a[1], b[1], t)])
        })
    }
    /// The corners to walk through, `to` included; empty when it cannot be reached.
    pub fn route(&mut self, from: Point, to: Point) -> Vec<Point> {
        if self.clear(from, to) {
            return vec![to];
        }
        let cell = |p: Point| {
            let column = ((p[0] / CELL).max(0.) as usize).min(WIDE - 1);
            let row = ((p[1] / CELL).max(0.) as usize).min(TALL - 1);
            row * WIDE + column
        };
        let middle = |i: usize| {
            [
                ((i % WIDE) as f32 + 0.5) * CELL,
                ((i / WIDE) as f32 + 0.5) * CELL,
            ]
        };
        let (start, goal) = (cell(from), cell(to));
        let mut cost = vec![f32::MAX; WIDE * TALL];
        let mut previous = vec![usize::MAX; WIDE * TALL];
        let mut open = BinaryHeap::new();
        cost[start] = 0.;
        open.push((Reverse(0u32), start));
        while let Some((_, current)) = open.pop() {
            if current == goal {
                break;
            }
            let (cx, cy) = ((current % WIDE) as i32, (current / WIDE) as i32);
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= WIDE as i32 || ny >= TALL as i32 {
                    continue;
                }
                let next = ny as usize * WIDE + nx as usize;
                let p = middle(next);
                if next != goal && !self.free(p) {
                    continue;
                }
                let walked = cost[current] + (dx as f32).hypot(dy as f32 * 1.3);
                if walked < cost[next] {
                    cost[next] = walked;
                    previous[next] = current;
                    let end = middle(goal);
                    let ahead = (end[0] - p[0]).hypot(end[1] - p[1]) / CELL;
                    open.push((Reverse(((walked + ahead) * 1000.) as u32), next));
                }
            }
        }
        if previous[goal] == usize::MAX {
            return Vec::new();
        }
        let mut corners = vec![to];
        let mut at = previous[goal];
        while at != start && at != usize::MAX {
            corners.push(middle(at));
            at = previous[at];
        }
        corners.push(from);
        corners.reverse();
        let mut path = Vec::new();
        let mut i = 0;
        while i + 1 < corners.len() {
            let mut j = corners.len() - 1;
            while j > i + 1 && !self.clear(corners[i], corners[j]) {
                j -= 1;
            }
            path.push(corners[j]);
            i = j;
        }
        path
    }
}

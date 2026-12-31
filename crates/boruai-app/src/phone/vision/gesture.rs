//! Coordinates are in displayed camera space. All timing comes from the host.
use std::time::{Duration, Instant};
pub type Hand = [[f32; 2]; 21];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}
impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Sol",
            Self::Right => "Sağ",
            Self::Up => "Yukarı",
            Self::Down => "Aşağı",
        }
    }
}
#[derive(Default)]
pub struct Detector {
    opened: u8,
    grip: Option<(Instant, [f32; 2], u16)>,
    last: Option<Instant>,
    until: Option<Instant>,
}
pub fn valid(hand: &Hand) -> bool {
    hand.iter()
        .flatten()
        .all(|x| x.is_finite() && (-0.25..=1.25).contains(x))
}
impl Detector {
    pub fn gripping(&self) -> bool {
        self.grip.is_some()
    }
    pub fn reset(&mut self) {
        self.opened = 0;
        self.grip = None;
    }
    pub fn feed(&mut self, hand: Option<&Hand>, now: Instant) -> Option<Direction> {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) > Duration::from_millis(600))
        {
            self.reset();
        }
        self.last = Some(now);
        let Some(h) = hand else {
            self.reset();
            return None;
        };
        let distance = |a: usize, b: usize| (h[a][0] - h[b][0]).hypot(h[a][1] - h[b][1]);
        let palm = distance(5, 17);
        if !valid(h) || palm < 0.055 || self.until.is_some_and(|t| t > now) {
            self.reset();
            return None;
        }
        let ratio = distance(4, 8) / palm;
        let mid = [(h[4][0] + h[8][0]) * 0.5, (h[4][1] + h[8][1]) * 0.5];
        if let Some((start, anchor, count)) = self.grip {
            let elapsed = now.duration_since(start);
            if elapsed > Duration::from_millis(2300) {
                self.reset();
                return None;
            }
            if ratio < 0.58 {
                self.grip = Some((start, anchor, count.saturating_add(1)));
                return None;
            }
            self.reset();
            if count < 3 || elapsed < Duration::from_millis(160) {
                return None;
            }
            let dx = mid[0] - anchor[0];
            let dy = mid[1] - anchor[1];
            if dx.abs().max(dy.abs()) < 0.145
                || dx.abs().max(dy.abs()) < 1.35 * dx.abs().min(dy.abs())
            {
                return None;
            }
            self.until = Some(now + Duration::from_millis(700));
            return Some(if dx.abs() > dy.abs() {
                if dx > 0. {
                    Direction::Right
                } else {
                    Direction::Left
                }
            } else if dy > 0. {
                Direction::Down
            } else {
                Direction::Up
            });
        }
        if ratio > 0.58 {
            self.opened = self.opened.saturating_add(1);
        } else if ratio < 0.31 && self.opened >= 2 {
            self.grip = Some((now, mid, 1));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn point(x: f32, y: f32, open: bool) -> Hand {
        let mut h = [[0.5, 0.5]; 21];
        h[5][0] = 0.4;
        h[17][0] = 0.6;
        let gap = if open { 0.08 } else { 0.01 };
        h[4] = [x - gap, y];
        h[8] = [x + gap, y];
        h
    }
    fn simulate(dx: f32, dy: f32, step: u64, drop: bool) -> Vec<Direction> {
        let mut d = Detector::default();
        let now = Instant::now();
        (0..10)
            .filter_map(|i| {
                let t = ((i as f32 - 2.) / 3.).clamp(0., 1.);
                let h = point(0.5 + dx * t, 0.5 + dy * t, !(2..5).contains(&i));
                d.feed(
                    (!drop || i != 3).then_some(&h),
                    now + Duration::from_millis(step * i),
                )
            })
            .collect()
    }
    #[test]
    fn clean_swipes_fire_once_on_release() {
        use Direction::*;
        for (x, y, d) in [
            (0.23, 0., Right),
            (-0.23, 0., Left),
            (0., -0.23, Up),
            (0., 0.23, Down),
        ] {
            assert_eq!(simulate(x, y, 90, false), vec![d]);
        }
    }
    #[test]
    fn noise_loss_diagonals_and_bad_timing_are_ignored() {
        for (x, y, step, drop) in [
            (0.03, 0., 90, false),
            (0.2, 0.2, 90, false),
            (0.2, 0., 10, false),
            (0.2, 0., 900, false),
            (0.2, 0., 90, true),
        ] {
            assert!(simulate(x, y, step, drop).is_empty());
        }
        assert!(!valid(&[[f32::NAN, 0.]; 21]));
    }
}

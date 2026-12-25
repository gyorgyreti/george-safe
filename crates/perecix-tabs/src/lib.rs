//! The Perecix apps' tabs at the edge of the screen must not cover each other, although every app is a program of its own.
//!
//! Each running app writes where its tab would like to be into a small file of a shared folder (`Wish`: the edge and the
//! place along it, nothing else), and reads the others'. All of them work out the same arrangement from the same wishes
//! (`arrange`), so nobody has to ask anybody. The one moved last stays where it was put, the others make room for it.
//!
//! Whether an app is running is told by a lock on its `.lock` file, which the system lets go when the program ends, even
//! if it crashes. An app that does not know about this (an older version) has no file, and is not seen.

#[cfg(feature = "screen")]
pub mod screen;
mod shared;
#[cfg(feature = "window")]
pub mod window;

use serde::{Deserialize, Serialize};
pub use shared::{folder, Held, Shared};

/// The tab along the edge and across it, in points.
pub const LONG: f64 = 84.0;
pub const SHORT: f64 = 18.0;
/// While it is dragged it is larger: this much at both ends where there is room, and this thick.
pub const DRAG_MORE: f64 = 18.0;
pub const DRAG_SHORT: f64 = 26.0;

pub const EDGES: [&str; 4] = ["right", "left", "top", "bottom"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, x: f64, y: f64, pad: f64) -> bool {
        x >= self.x - pad && x <= self.x + self.w + pad && y >= self.y - pad && y <= self.y + self.h + pad
    }
    /// Touching is not covering.
    fn covers(&self, o: &Rect) -> bool {
        let over = |a: f64, b: f64, c: f64, d: f64| (a + b).min(c + d) - a.max(c) > 0.5;
        over(self.x, self.w, o.x, o.w) && over(self.y, self.h, o.y, o.h)
    }
}

/// Where an app would like to have its tab. Everything is in the system's own units: points on a Mac, pixels
/// on Windows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    pub app: String,
    /// left | right | top | bottom
    pub edge: String,
    /// The part of the screen that programs can use.
    pub area: [f64; 4],
    /// Along the edge: 0 at its beginning, 1 at its end.
    pub ratio: f64,
    pub long: f64,
    pub short: f64,
    /// When the user put it there (milliseconds since 1970); 0: never, it is where it was from the beginning.
    pub moved: u64,
    /// Among those never moved the smaller number stays.
    pub rank: u8,
}

impl Wish {
    fn vertical(&self) -> bool {
        self.edge == "left" || self.edge == "right"
    }
    /// How far it can be moved along the edge.
    fn room(&self) -> f64 {
        (if self.vertical() { self.area[3] } else { self.area[2] } - self.long).max(0.0)
    }
    fn start(&self) -> f64 {
        (self.room() * self.ratio.clamp(0.0, 1.0)).round()
    }
    /// The rectangle of a tab that begins `at` this far along the edge.
    fn rect(&self, at: f64, long: f64, short: f64) -> Rect {
        let [x, y, w, h] = self.area;
        match self.edge.as_str() {
            "left" => Rect { x, y: y + at, w: short, h: long },
            "top" => Rect { x: x + at, y, w: long, h: short },
            "bottom" => Rect { x: x + at, y: y + h - short, w: long, h: short },
            _ => Rect { x: x + w - short, y: y + at, w: short, h: long },
        }
    }
    /// The nearest place to the wish that covers none of `taken`; if there is none, the wish itself.
    fn free(&self, taken: &[Rect]) -> f64 {
        let (wish, room) = (self.start(), self.room());
        let ends = taken.iter().flat_map(|r| {
            let (a, b) = if self.vertical() { (r.y - self.area[1], r.h) } else { (r.x - self.area[0], r.w) };
            [a - self.long, a + b]
        });
        std::iter::once(wish)
            .chain(ends)
            .filter(|at| (0.0..=room).contains(at) && !taken.iter().any(|r| r.covers(&self.rect(*at, self.long, self.short))))
            // Equally far: the one further on.
            .min_by(|a, b| (a - wish).abs().total_cmp(&(b - wish).abs()).then(b.total_cmp(a)))
            .unwrap_or(wish)
    }
    fn sane(&self) -> bool {
        let n = [self.ratio, self.long, self.short].into_iter().chain(self.area);
        EDGES.contains(&self.edge.as_str()) && n.into_iter().all(|v| v.is_finite() && v.abs() < 1e6) && self.long >= 1.0 && self.short >= 1.0
    }
}

/// The place of every tab. Every app gets the same from the same wishes.
fn arrange(wishes: &[Wish]) -> Vec<(&str, Rect)> {
    let mut order: Vec<&Wish> = wishes.iter().collect();
    order.sort_by(|a, b| b.moved.cmp(&a.moved).then(a.rank.cmp(&b.rank)).then(a.app.cmp(&b.app)));
    let mut out: Vec<(&str, Rect)> = Vec::new();
    for w in order {
        let taken: Vec<Rect> = out.iter().map(|o| o.1).collect();
        out.push((&w.app, w.rect(w.free(&taken), w.long, w.short)));
    }
    out
}

/// Where my tab goes, beside the others.
pub fn place(mine: &Wish, others: &[Wish]) -> Rect {
    let all: Vec<Wish> = others.iter().filter(|o| o.app != mine.app).chain([mine]).cloned().collect();
    arrange(&all).into_iter().find(|p| p.0 == mine.app).map_or_else(|| mine.rect(mine.start(), mine.long, mine.short), |p| p.1)
}

/// Where my tab has settled. If it had to make room it stays there, so that dragging one tab does not move a third; it goes
/// home when one of the others is gone, or when its own wish changes.
#[derive(Default)]
pub struct Settled {
    home: Option<Wish>,
    ratio: f64,
    seen: Vec<String>,
}

impl Settled {
    /// Its place, and what the others have to be told.
    pub fn settle(&mut self, mine: &Wish, others: &[Wish]) -> (Wish, Rect) {
        let gone = self.seen.iter().any(|s| !others.iter().any(|o| o.app == *s));
        if gone || self.home.as_ref() != Some(mine) {
            self.home = Some(mine.clone());
            self.ratio = mine.ratio;
        }
        self.seen = others.iter().map(|o| o.app.clone()).collect();
        let mut now = Wish { ratio: self.ratio, ..mine.clone() };
        let r = place(&now, others);
        let at = if now.vertical() { r.y - now.area[1] } else { r.x - now.area[0] };
        if at != now.start() {
            now.ratio = at / now.room().max(1.0);
            self.ratio = now.ratio;
        }
        (now, r)
    }
}

/// While my tab is dragged with the pointer at `at`: it goes along the nearest edge with the pointer. Past the tabs that are
/// there it goes on their inner side, so it covers none of them and does not get stuck in front of them either. `mine`
/// becomes what it will be when let go: the nearest free place. The rectangle is larger than that, so that it is seen
/// under the pointer.
pub fn drag(mine: &mut Wish, others: &[Wish], at: (f64, f64), scale: f64) -> Rect {
    let [x, y, w, h] = mine.area;
    let (cx, cy) = (at.0.clamp(x, x + w), at.1.clamp(y, y + h));
    let far = [("right", x + w - cx), ("left", cx - x), ("top", cy - y), ("bottom", y + h - cy)];
    mine.edge = far.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).map_or("right", |e| e.0).into();
    let ratio = |start: f64, room: f64| if room > 0.0 { (start / room).clamp(0.0, 1.0) } else { 0.0 };
    let room = mine.room();
    mine.ratio = ratio(if mine.vertical() { cy - y } else { cx - x } - mine.long / 2.0, room);
    let others: Vec<Wish> = others.iter().filter(|o| o.app != mine.app).cloned().collect();
    let taken: Vec<Rect> = arrange(&others).into_iter().map(|p| p.1).collect();
    let (short, more) = ((DRAG_SHORT * scale).round(), (DRAG_MORE * scale).round());
    let (a, b) = ((mine.start() - more).max(0.0), (mine.start() + mine.long + more).min(room + mine.long));
    let mut r = mine.rect(a, b - a, short);
    let inside = |t: &Rect| match mine.edge.as_str() {
        "left" => Rect { x: t.x + t.w, ..r },
        "top" => Rect { y: t.y + t.h, ..r },
        "bottom" => Rect { y: t.y - r.h, ..r },
        _ => Rect { x: t.x - r.w, ..r },
    };
    let same = |t: &&Rect| t.covers(&r) && (t.h > t.w) == mine.vertical();
    if let Some(t) = taken.iter().filter(same).max_by(|a, b| a.w.min(a.h).total_cmp(&b.w.min(b.h))) {
        r = inside(t);
    }
    // One around the corner is long that way: here it stops before it.
    for t in taken.iter().filter(|t| (t.h > t.w) != mine.vertical()) {
        if t.covers(&r) && mine.vertical() {
            r.y = if t.y < y + h / 2.0 { t.y + t.h } else { t.y - r.h };
        } else if t.covers(&r) {
            r.x = if t.x < x + w / 2.0 { t.x + t.w } else { t.x - r.w };
        }
    }
    mine.ratio = ratio(mine.free(&taken), room);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(app: &str, edge: &str, ratio: f64, moved: u64) -> Wish {
        Wish { app: app.into(), edge: edge.into(), area: [0.0, 25.0, 1000.0, 884.0], ratio, long: 84.0, short: 18.0, moved, rank: ["safe", "notes", "capture"].iter().position(|a| *a == app).unwrap_or(9) as u8 }
    }
    fn y(r: Rect) -> f64 {
        r.y - 25.0
    }

    #[test]
    fn alone_it_is_where_it_wants_to_be() {
        assert_eq!(place(&wish("safe", "right", 0.25, 0), &[]), Rect { x: 982.0, y: 225.0, w: 18.0, h: 84.0 });
        assert_eq!(place(&wish("safe", "bottom", 1.0, 0), &[]), Rect { x: 916.0, y: 891.0, w: 84.0, h: 18.0 });
    }

    #[test]
    fn three_new_tabs_are_beside_each_other_and_everybody_agrees() {
        let all = ["capture", "safe", "notes"].map(|a| wish(a, "right", 0.25, 0));
        let at = |i: usize| y(place(&all[i], &all));
        assert_eq!((at(1), at(2), at(0)), (200.0, 284.0, 116.0));
        // Whichever order the files are read in.
        let mut other = all.to_vec();
        other.reverse();
        assert_eq!(y(place(&all[0], &other)), at(0));
    }

    #[test]
    fn the_one_moved_last_stays() {
        let (safe, notes) = (wish("safe", "right", 0.25, 5), wish("notes", "right", 0.27, 9));
        assert_eq!(y(place(&notes, std::slice::from_ref(&safe))), 216.0);
        assert_eq!(y(place(&safe, &[notes])), 132.0);
    }

    #[test]
    fn dragged_onto_another_it_sticks_beside_it() {
        let safe = wish("safe", "right", 0.5, 5);
        let mut mine = wish("capture", "left", 0.1, 0);
        // The pointer is over the other tab, a little above its middle: then a little under it.
        let r = drag(&mut mine, std::slice::from_ref(&safe), (990.0, 25.0 + 430.0), 1.0);
        assert_eq!((mine.edge.as_str(), y(r) + r.h / 2.0, r.x + r.w), ("right", 430.0, 982.0), "it goes with the pointer, on the inner side");
        mine.moved = 10;
        assert_eq!(y(place(&mine, std::slice::from_ref(&safe))), 316.0);
        assert_eq!(y(place(&safe, std::slice::from_ref(&mine))), 400.0, "the other does not move");
        drag(&mut mine, std::slice::from_ref(&safe), (990.0, 25.0 + 460.0), 1.0);
        assert_eq!(y(place(&mine, std::slice::from_ref(&safe))), 484.0);
        let r = drag(&mut mine, std::slice::from_ref(&safe), (990.0, 25.0 + 700.0), 1.0);
        assert_eq!((r.x + r.w, r.w, r.h), (1000.0, 26.0, 120.0), "where it is alone it is at the edge");
    }

    #[test]
    fn who_made_room_stays_there_until_somebody_leaves() {
        let mut home = ["safe", "notes", "capture"].map(|a| wish(a, "right", 0.25, 0));
        let mut settled = [(); 3].map(|_| Settled::default());
        let mut told = home.clone();
        let mut round = |home: &[Wish; 3], told: &mut [Wish; 3], on: &[usize]| {
            for _ in 0..3 {
                for &i in on {
                    let others: Vec<Wish> = on.iter().filter(|&&j| j != i).map(|&j| told[j].clone()).collect();
                    told[i] = settled[i].settle(&home[i], &others).0;
                }
            }
            [0, 1, 2].map(|i| told[i].start())
        };
        assert_eq!(round(&home, &mut told, &[0, 1, 2]), [200.0, 284.0, 116.0]);
        // The second is dragged far below, then above the third: only that one moves.
        (home[1].ratio, home[1].moved) = (0.9, 7);
        assert_eq!(round(&home, &mut told, &[0, 1, 2]), [200.0, 720.0, 116.0]);
        drag(&mut home[1], &[told[0].clone(), told[2].clone()], (999.0, 25.0 + 150.0), 1.0);
        home[1].moved = 8;
        assert_eq!(round(&home, &mut told, &[0, 1, 2]), [200.0, 32.0, 116.0]);
        assert_eq!(round(&home, &mut told, &[1, 2])[2], 200.0, "Safe is gone: it goes to where it wanted to be");
    }

    #[test]
    fn corners_and_full_edges() {
        let top = wish("safe", "top", 1.0, 5);
        assert_eq!(y(place(&wish("notes", "right", 0.0, 0), &[top])), 18.0, "around the corner too");
        let mut low = wish("safe", "right", 0.0, 9);
        low.area[3] = 100.0;
        let mut mine = wish("notes", "right", 0.0, 0);
        mine.area[3] = 100.0;
        assert_eq!(y(place(&mine, &[low])), 0.0, "there is no room: better over another than nowhere");
        let far = Wish { area: [1000.0, 0.0, 800.0, 600.0], ..wish("safe", "right", 0.25, 9) };
        assert_eq!(y(place(&wish("notes", "right", 0.25, 0), &[far])), 200.0, "another screen does not matter");
    }

    /// Every point of the way: the tab goes with the pointer, also past the others, and covers none of them.
    #[test]
    fn dragged_past_the_others_it_does_not_get_stuck() {
        let others = [wish("notes", "right", 0.34, 2), wish("capture", "right", 0.445, 3)];
        let taken: Vec<Rect> = arrange(&others).into_iter().map(|p| p.1).collect();
        let (mut still, mut longest, mut before) = (0, 0, f64::NAN);
        for p in 80..780 {
            let mut mine = wish("safe", "right", 0.25, 1);
            let r = drag(&mut mine, &others, (995.0, 25.0 + f64::from(p)), 1.0);
            let middle = y(r) + r.h / 2.0;
            still = if middle == before { still + 1 } else { 0 };
            (longest, before) = (longest.max(still), middle);
            assert!(!taken.iter().any(|t| t.covers(&r)), "{p}: {r:?}");
        }
        let (corner, mut mine) = (wish("notes", "top", 1.0, 2), wish("safe", "right", 0.5, 1));
        let r = drag(&mut mine, std::slice::from_ref(&corner), (999.0, 60.0), 1.0);
        assert_eq!((y(r), y(place(&mine, std::slice::from_ref(&corner)))), (18.0, 18.0), "around the corner");
        assert!(longest <= 1, "the pointer moved {longest} points, and the tab did not");
    }

    #[test]
    fn dragging_reaches_every_edge() {
        for (at, edge) in [((3.0, 400.0), "left"), ((500.0, 26.0), "top"), ((500.0, 5000.0), "bottom"), ((9999.0, 300.0), "right")] {
            let mut w = wish("safe", "right", 0.5, 0);
            let r = drag(&mut w, &[], at, 1.0);
            assert_eq!(w.edge, edge);
            assert!((0.0..=1.0).contains(&w.ratio) && r.x >= 0.0 && r.x + r.w <= 1000.0 && r.y >= 25.0 && r.y + r.h <= 909.0);
        }
    }
}

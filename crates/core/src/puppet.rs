//! Figures put together from parts that turn around their joints.

use kurbo::{Affine, Point, Rect, Size, Vec2};

use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::figure::WHOLE;

/// One drawn part. Its joints are given in its own pixels, turns in radians.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Part {
    pub picture: &'static str,
    pub size: Size,
    /// The joint it hangs by.
    pub root: Point,
    /// The joint the next part hangs by, or the palm of a hand.
    pub tip: Point,
}

impl Part {
    fn bone(&self) -> Vec2 {
        self.tip - self.root
    }

    /// Where a point of the part ends up when its root sits at `at`.
    pub fn place(&self, at: Point, turn: f64) -> Affine {
        Affine::translate(at.to_vec2()) * Affine::rotate(turn) * Affine::translate(-self.root.to_vec2())
    }

    pub fn draw(&self, at: Point, turn: f64, tint: Tint, c: &mut dyn Canvas) {
        c.begin(Group::Move(self.place(at, turn)));
        c.picture(&Picture::of(self.picture), WHOLE, Rect::from_origin_size(Point::ZERO, self.size), tint);
        c.end();
    }
}

/// An arm or a leg: two parts with a joint between them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limb {
    pub upper: Part,
    pub lower: Part,
    /// 1 bends the elbow or knee clockwise from the straight line, -1 the other way.
    pub way: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bent {
    pub upper: f64,
    pub lower: f64,
    pub joint: Point,
    /// Where the hand or foot is, which falls short of a goal too far away.
    pub tip: Point,
}

impl Limb {
    /// Bends the limb so that its end lies on `goal`.
    pub fn reach(&self, root: Point, goal: Point) -> Bent {
        let (upper, lower) = (self.upper.bone(), self.lower.bone());
        let (a, b) = (upper.hypot(), lower.hypot());
        let to = goal - root;
        let far = to.hypot().clamp((a - b).abs(), a + b);
        let open = ((a * a + far * far - b * b) / (2. * a * far)).clamp(-1., 1.).acos();
        let joint = root + Vec2::from_angle(to.atan2() + self.way * open) * a;
        let tip = root + Vec2::from_angle(to.atan2()) * far;
        Bent { upper: (joint - root).atan2() - upper.atan2(), lower: (tip - joint).atan2() - lower.atan2(), joint, tip }
    }

    /// The lower part goes first, so the upper one covers the joint.
    pub fn draw(&self, root: Point, bent: &Bent, tint: Tint, c: &mut dyn Canvas) {
        self.lower.draw(bent.joint, bent.lower, tint, c);
        self.upper.draw(root, bent.upper, tint, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn part(tip: Point) -> Part {
        Part { picture: "", size: Size::new(20., 60.), root: Point::new(10., 5.), tip }
    }

    const ARM: Limb = Limb { upper: part(Point::new(12., 45.)), lower: part(Point::new(7., 38.)), way: 1. };
    const SHOULDER: Point = Point::new(100., 80.);

    fn near(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-6
    }

    #[test]
    fn a_hand_lands_where_it_reaches() {
        for goal in [Point::new(130., 100.), Point::new(70., 60.), Point::new(100., 140.), Point::new(105., 30.)] {
            let bent = ARM.reach(SHOULDER, goal);
            let elbow = ARM.upper.place(SHOULDER, bent.upper) * ARM.upper.tip;
            let hand = ARM.lower.place(elbow, bent.lower) * ARM.lower.tip;
            assert!(near(elbow, bent.joint) && near(hand, goal) && near(bent.tip, goal), "{goal:?} {bent:?}");
        }
    }

    #[test]
    fn an_arm_stretches_towards_what_is_too_far_away() {
        let bent = ARM.reach(SHOULDER, Point::new(900., 80.));
        let long = ARM.upper.bone().hypot() + ARM.lower.bone().hypot();
        assert!(near(bent.tip, SHOULDER + Vec2::new(long, 0.)) && (bent.joint.y - SHOULDER.y).abs() < 1e-6);
    }

    #[test]
    fn an_elbow_bends_to_its_own_side() {
        let goal = Point::new(150., 80.);
        let other = Limb { way: -1., ..ARM };
        assert!(ARM.reach(SHOULDER, goal).joint.y > SHOULDER.y);
        assert!(other.reach(SHOULDER, goal).joint.y < SHOULDER.y);
    }
}

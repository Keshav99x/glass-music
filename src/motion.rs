//! How things move: springs under the buttons, sliders with friction, and lists that stretch at their ends.

/// Moves `v` towards `to`; `tau` is the time in ms after which a third of the way is left.
pub fn near(v: &mut f32, to: f32, tau: f32, dt: f32) -> bool {
    *v += (to - *v) * (1.0 - (-dt / tau).exp());
    if (to - *v).abs() < 0.002 {
        *v = to;
    }
    *v != to
}
/// Fast start, soft landing, for `t` from 0 to 1.
pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
/// Like `ease`, but goes a little too far and comes back.
pub fn swing(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.1 * u * u * u + 1.1 * u * u
}

#[derive(Default, Clone, Copy)]
pub struct Button {
    pub hover: f32,
    /// How far it is lifted, in pixels, and how fast that changes.
    pub lift: f32,
    speed: f32,
    pub press: f32,
}
impl Button {
    pub fn step(&mut self, over: bool, down: bool, lift: f32, dt: f32, still: bool) -> bool {
        let to = if over { lift } else { 0.0 };
        let mut busy = near(&mut self.hover, over as u8 as f32, 55.0, dt);
        busy |= near(&mut self.press, down as u8 as f32, 45.0, dt);
        if still {
            (self.lift, self.speed) = (0.0, 0.0);
            return busy;
        }
        let mut left = dt / 1000.0;
        while left > 0.0 {
            let h = left.min(0.004);
            self.speed += ((to - self.lift) * 420.0 - self.speed * 17.0) * h;
            self.lift += self.speed * h;
            left -= h;
        }
        if (self.lift - to).abs() < 0.03 && self.speed.abs() < 0.6 {
            (self.lift, self.speed) = (to, 0.0);
        } else {
            busy = true;
        }
        busy
    }
}

/// The front of the thumb follows the hand; its back is dragged along behind.
#[derive(Default)]
pub struct Slider {
    pub front: f32,
    pub back: f32,
    pub held: bool,
    begun: bool,
}
impl Slider {
    pub fn step(&mut self, goal: f32, dt: f32, still: bool) -> bool {
        if !self.begun || still {
            (self.front, self.back, self.begun) = (goal, goal, true);
            return false;
        }
        let lag = |tau: f32| 1.0 - (-dt / tau).exp();
        self.front += (goal - self.front) * lag(if self.held { 45.0 } else { 60.0 });
        self.back += (self.front - self.back) * lag(if self.held { 210.0 } else { 130.0 });
        if (goal - self.front).abs() > 0.0006 || (self.front - self.back).abs() > 0.0006 {
            return true;
        }
        (self.front, self.back) = (goal, goal);
        false
    }
}

/// A list that scrolls by wheel or by dragging, and stretches past its ends like rubber.
#[derive(Clone, Copy, Default)]
pub struct Scroll {
    pub pos: f32,
    pub max: f32,
    /// How far past an end the hand has pulled; above 0 is past the far end.
    over: f32,
    speed: f32,
    /// Distance the wheel has asked for and that is still to be travelled.
    todo: f32,
    /// Time since the wheel last pushed.
    rest: f32,
    pub held: bool,
}
impl Scroll {
    /// Where to draw: the position plus the stretch.
    pub fn shown(&self) -> f32 {
        self.pos + 150.0 * (1.0 - (-self.over.abs() / 220.0).exp()) * self.over.signum()
    }
    fn go(&mut self, mut d: f32) {
        if self.over != 0.0 {
            let o = self.over + d;
            if o * self.over > 0.0 {
                self.over = o.clamp(-500.0, 500.0);
                return;
            }
            (self.over, d) = (0.0, o);
        }
        let to = self.pos + d;
        self.pos = to.clamp(0.0, self.max);
        self.over = to - self.pos;
        if self.over.abs() < 0.5 {
            self.over = 0.0;
        }
    }
    pub fn wheel(&mut self, d: f32, still: bool) {
        self.speed = 0.0;
        self.rest = 0.0;
        let end = self.pos <= 0.0 && d < 0.0 || self.pos >= self.max && d > 0.0;
        if self.over != 0.0 || end {
            self.todo = 0.0;
            if !still {
                self.go(d * 0.55);
            }
        } else {
            self.todo += d;
        }
    }
    /// Where it is heading.
    pub fn goal(&self) -> f32 {
        (self.pos + self.todo).clamp(0.0, self.max)
    }
    /// Goes one page of this size on or back, and stops where a page starts.
    pub fn turn(&mut self, page: f32, on: bool, still: bool) {
        let at = self.goal() / page;
        let to = (if on { (at + 0.02).floor() + 1.0 } else { (at - 0.02).ceil() - 1.0 } * page).clamp(0.0, self.max);
        (self.speed, self.over) = (0.0, 0.0);
        self.todo = to - self.pos;
        if still {
            (self.pos, self.todo) = (to, 0.0);
        }
    }
    pub fn grab(&mut self) {
        (self.speed, self.todo, self.held) = (0.0, 0.0, true);
    }
    pub fn drag(&mut self, d: f32, ms: f32, still: bool) {
        self.go(d);
        if still {
            self.over = 0.0;
        }
        self.speed = self.speed * 0.6 + d / ms.max(1.0) * 0.4;
    }
    /// Follows a scroll bar that is dragged to `to`; past the ends it stretches a little.
    pub fn put(&mut self, to: f32, still: bool) {
        self.pos = to.clamp(0.0, self.max);
        self.over = if still { 0.0 } else { ((to - self.pos) * 0.3).clamp(-120.0, 120.0) };
        self.rest = 0.0;
    }
    /// Lets go; `late` means the hand had already stopped.
    pub fn drop(&mut self, late: bool) {
        self.held = false;
        self.speed = if late { 0.0 } else { self.speed.clamp(-4.0, 4.0) };
    }
    pub fn step(&mut self, max: f32, dt: f32) -> bool {
        self.max = max.max(0.0);
        if self.over == 0.0 {
            self.pos = self.pos.min(self.max);
        }
        self.rest += dt;
        if self.held {
            return false;
        }
        if self.todo != 0.0 {
            let d = if self.todo.abs() < 0.4 { self.todo } else { self.todo * (1.0 - (-dt / 55.0).exp()) };
            self.todo -= d;
            self.go(d);
            if self.over != 0.0 {
                self.todo = 0.0;
            }
        }
        if self.over != 0.0 {
            if self.rest > 70.0 {
                self.over += self.speed * dt;
                self.speed *= (-dt / 40.0).exp();
                self.over *= (-dt / 95.0).exp();
                if self.over.abs() < 0.4 {
                    (self.over, self.speed) = (0.0, 0.0);
                }
            }
        } else if self.speed.abs() > 0.02 {
            self.go(self.speed * dt);
            self.speed *= (-dt / 330.0).exp();
        } else {
            self.speed = 0.0;
        }
        self.over != 0.0 || self.speed != 0.0 || self.todo != 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settle(s: &mut Scroll, max: f32) -> usize {
        (0..2000).find(|_| !s.step(max, 4.0)).expect("comes to rest")
    }
    #[test]
    fn wheel_travels_exactly_and_stops() {
        let mut s = Scroll { max: 1000.0, ..Default::default() };
        s.wheel(120.0, false);
        settle(&mut s, 1000.0);
        assert!((s.shown() - 120.0).abs() < 0.5, "{}", s.shown());
    }
    #[test]
    fn the_end_stretches_and_returns() {
        let mut s = Scroll { max: 300.0, pos: 300.0, ..Default::default() };
        for _ in 0..4 {
            s.wheel(120.0, false);
        }
        assert!(s.shown() > 350.0 && s.shown() < 450.0);
        settle(&mut s, 300.0);
        assert_eq!(s.shown(), 300.0);
        s.wheel(120.0, true);
        assert_eq!(s.shown(), 300.0);
    }
    #[test]
    fn a_throw_past_the_start_comes_back() {
        let mut s = Scroll { max: 800.0, pos: 60.0, ..Default::default() };
        s.grab();
        for _ in 0..6 {
            s.drag(-20.0, 8.0, false);
        }
        s.drop(false);
        assert!(s.shown() < 0.0);
        settle(&mut s, 800.0);
        assert_eq!(s.shown(), 0.0);
    }
    #[test]
    fn the_slider_back_lags() {
        let mut s = Slider::default();
        s.step(0.0, 4.0, false);
        s.held = true;
        for _ in 0..15 {
            s.step(0.5, 4.0, false);
        }
        assert!(s.front > 0.3 && s.back < s.front - 0.1, "{} {}", s.front, s.back);
        while s.step(0.5, 4.0, false) {}
        assert_eq!((s.front, s.back), (0.5, 0.5));
    }
    #[test]
    fn a_button_bounces_a_little() {
        let mut b = Button::default();
        let mut top = 0.0f32;
        while b.step(true, false, 4.0, 4.0, false) {
            top = top.max(b.lift);
        }
        assert!(top > 4.2 && top < 6.5, "{top}");
        assert_eq!(b.lift, 4.0);
    }
}

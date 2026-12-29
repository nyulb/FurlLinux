//! How much of the PC a job takes: a name, a thin bar and a number.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::base::geom::*;
use crate::gfx::canvas::Canvas;
use crate::gfx::text::Type;
use crate::gfx::theme::Tok;
use crate::ui::anim::*;
use crate::ui::widget::*;

const NAME: f32 = 30.0;
const GAPS: [f32; 2] = [6.0, 8.0];
const BAR: f32 = 5.0;

pub struct Meter {
    base: Base,
    name: &'static str,
    /// The widest number that there can be.
    widest: &'static str,
    number: RefCell<String>,
    /// From 0 to 1.
    share: Cell<Fade>,
}
impl Meter {
    pub const HEIGHT: f32 = 18.0;
    pub fn new(name: &'static str, widest: &'static str) -> Rc<Self> {
        let number = RefCell::new("-".into());
        Rc::new_cyclic(|me| Self { base: Base::new(me), name, widest, number, share: Cell::default() })
    }
    pub fn set(&self, share: f64, number: String) {
        self.share.go_with(share.clamp(0.0, 1.0) as f32, self.now(), 0.25, Ease::Linear);
        *self.number.borrow_mut() = number;
        self.repaint();
    }
    /// Side by side, with bars of the same length.
    pub fn place_both(both: &[Rc<Self>; 2], mut row: Rect, gap: f32) {
        let [left, right] = both.each_ref().map(|meter| meter.measure(0.0).w);
        both[0].place(row.cut_left((row.w - gap + left - right) / 2.0, gap));
        both[1].place(row);
    }
    fn number_width(&self) -> f32 {
        self.ui().text().measure(self.widest, Type::Caption.tabular()).w + 2.0
    }
}
impl Widget for Meter {
    fn base(&self) -> &Base {
        &self.base
    }
    /// All but the bar.
    fn measure(&self, _: f32) -> Size {
        let name = NAME * self.ui().text().room();
        size(name + GAPS[0] + GAPS[1] + self.number_width(), Self::HEIGHT)
    }
    fn paint(&self, c: &Canvas) {
        let mut r = self.rect();
        c.text(r.cut_left(NAME * c.room(), GAPS[0]), self.name, Type::Caption, c[Tok::Text2]);
        let number = r.cut_right(self.number_width(), GAPS[1]);
        c.text(number, &self.number.borrow(), Type::Caption.end().tabular(), c[Tok::Text1]);
        let bar = r.middle(r.w, BAR);
        c.fill(bar, c[Tok::Text3].alpha(0.28), BAR / 2.0);
        let share = c.follow(&self.share);
        if share > 0.0 {
            c.fill(rect(bar.x, bar.y, (bar.w * share).max(BAR), BAR), c[Tok::Text2], BAR / 2.0);
        }
    }
    /// For its tooltip.
    fn takes_mouse(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Progress
    }
    fn label(&self) -> String {
        self.name.into()
    }
    fn value(&self) -> String {
        self.number.borrow().clone()
    }
}

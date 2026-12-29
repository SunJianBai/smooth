use crate::config::{Config, Look};

const USUAL: f32 = 1.0;
const MOST: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Blur,
    Bend,
    Fringe,
}

impl Knob {
    pub const ALL: [Knob; 3] = [Knob::Blur, Knob::Bend, Knob::Fringe];

    fn of(self, l: &mut Look) -> &mut f32 {
        match self {
            Knob::Blur => &mut l.blur,
            Knob::Bend => &mut l.bend,
            Knob::Fringe => &mut l.fringe,
        }
    }
    pub fn place(self, l: &Look) -> f32 {
        let v = match self {
            Knob::Blur => l.blur,
            Knob::Bend => l.bend,
            Knob::Fringe => l.fringe,
        };
        v / MOST
    }
    pub fn turn(self, c: &mut Config, place: f32) {
        *self.of(&mut c.look) = MOST * place;
    }
    pub fn repair(self, l: &mut Look) {
        let v = self.of(l);
        *v = if v.is_finite() { v.clamp(0.0, MOST) } else { USUAL };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_middle_is_the_usual() {
        let mut c = Config::default();
        for k in Knob::ALL {
            assert_eq!(k.place(&c.look), 0.5);
            k.turn(&mut c, 1.0);
            assert_eq!(k.place(&c.look), 1.0);
            k.turn(&mut c, 0.5);
        }
        assert_eq!(c, Config::default());
    }
    #[test]
    fn wrong_values_are_repaired() {
        let l = Config::parse("[look]\nblur = nan\nbend = 9.0\nfringe = -1.0\nflex = inf\n").look;
        assert_eq!((l.blur, l.bend, l.fringe), (USUAL, MOST, 0.0));
    }
}

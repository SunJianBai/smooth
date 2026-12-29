use crate::desktop::{Patch, Seen, SHRINK, STEP};
use crate::effect::{source, Effect};
use crate::glass::Amount;
use std::ops::Range;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const BAND: f32 = 44.0;
const BEND: f32 = 52.0;
const WHOLE: Vector2 = Vector2 { X: 1.0, Y: 1.0 };
const COARSE: usize = 2;
const FINE: f32 = 0.6;
const FEW: usize = 14;
const MANY: usize = 22;
const CRISP: f32 = 12.0;
const SPREAD: f32 = 0.13;
const SOFTEN: f32 = 4.5;
const SHARPEST: f32 = 0.25;
const SPARE: f32 = 9.0;
const SHARE: f32 = 0.38;
const MOST: f32 = 0.49;
pub(crate) const SWELL: f32 = 2.0;

struct Hue {
    name: &'static HSTRING,
    share: [f32; 3],
    side: f32,
}

const PURE: f32 = 0.8;
const REST: f32 = 1.0 - PURE;
const PLAIN: [Hue; 1] = [Hue { name: h!("all"), share: [1.0, 1.0, 1.0], side: 0.0 }];
const RAINBOW: [Hue; 3] = [
    Hue { name: h!("warm"), share: [PURE, REST, 0.0], side: -1.0 },
    Hue { name: h!("middle"), share: [REST, 1.0 - 2.0 * REST, REST], side: 0.0 },
    Hue { name: h!("cold"), share: [0.0, REST, PURE], side: 1.0 },
];

impl Hue {
    fn bends(&self, amount: Amount) -> f32 {
        amount.bend * (1.0 + self.side * SPREAD * amount.fringe)
    }
}

fn hues(amount: Amount) -> &'static [Hue] {
    if amount.fringe * amount.bend > 0.0 {
        &RAINBOW
    } else {
        &PLAIN
    }
}

struct Cut {
    rings: usize,
}

impl Cut {
    fn new(bend: f32) -> Cut {
        Cut { rings: ((FEW as f32 * bend).round() as usize).clamp(FEW, MANY) }
    }
    fn edge(&self, ring: usize) -> f32 {
        BAND * ring as f32 / self.rings as f32
    }
    fn middle(&self, ring: usize) -> f32 {
        ((self.edge(ring) + self.edge(ring + 1)) / 2.0).min(BAND)
    }
    fn crisp(&self, blur: f32) -> usize {
        let least = CRISP / self.edge(1);
        if blur > SHARPEST {
            ((least / blur).round() as usize).clamp(least.round() as usize, self.rings)
        } else {
            self.rings + 1
        }
    }
}

fn bend(depth: f32) -> f32 {
    let u = (1.0 - depth / BAND).max(0.0);
    BEND * u * u
}

// The local normal tilts towards the viewer as signed distance from the
// rim grows. Schlick's approximation for an air / glass boundary (n ≈ 1.5).
pub(crate) fn fresnel(cosine: f32) -> f32 {
    0.04 + 0.96 * (1.0 - cosine.clamp(0.0, 1.0)).powi(5)
}

pub(crate) fn reach(unit: f32, amount: f32) -> f32 {
    BEND * SWELL * unit * amount
}

pub(crate) struct Refraction {
    pub visual: ContainerVisual,
    _thick: CompositionPropertySet,
    _seen: Option<Seen>,
}

// Effect factories are immutable and compositor-specific. Reuse shaders
// between islands and newly opened menus, never the animated brushes.
pub(crate) type BlurCache = std::rc::Rc<std::cell::RefCell<Vec<(usize, u32, CompositionEffectFactory)>>>;
struct Ring<'a> {
    flat_at: Option<f32>,
    shrink: f32,
    cache: BlurCache,
    c: &'a Compositor,
    shape: &'a CompositionPropertySet,
    thick: CompositionPropertySet,
    amount: Amount,
}

impl Ring<'_> {
    fn expr(&self, e: impl Into<String>) -> Result<ExpressionAnimation> {
        let x = self.c.CreateExpressionAnimationWithExpression(&HSTRING::from(e.into()))?;
        x.SetReferenceParameter(h!("g"), self.shape)?;
        x.SetReferenceParameter(h!("b"), &self.thick)?;
        Ok(x)
    }
    fn clip(&self, from: f32) -> Result<CompositionGeometricClip> {
        // Exact inner iso-contours of the rounded rectangle SDF. The
        // compositor evaluates these clips as the spring changes the radius.
        let round = self.c.CreateRoundedRectangleGeometry()?;
        round.StartAnimation(h!("Offset"), &self.expr(format!("b.deep * {from}"))?)?;
        round.StartAnimation(h!("Size"), &self.expr(format!("(b.half - b.deep * {from}) * 2"))?)?;
        round.StartAnimation(h!("CornerRadius"), &self.expr(format!("Max(Vector2(b.r, b.r) - b.deep * {from}, Vector2(0, 0))"))?)?;
        self.c.CreateGeometricClipWithGeometry(&round)
    }
    fn stack(&self, cut: &Cut, clips: &[CompositionGeometricClip], background: &CompositionBrush, hue: &Hue, rings: Range<usize>) -> Result<ContainerVisual> {
        let stack = self.c.CreateContainerVisual()?;
        let shrink = self.shrink;
        let bends = hue.bends(self.amount);
        for i in rings.clone() {
            let middle = cut.middle(i);
            let (ring, seen) = (self.c.CreateContainerVisual()?, self.c.CreateSpriteVisual()?);
            ring.SetRelativeSizeAdjustment(WHOLE)?;
            seen.SetRelativeSizeAdjustment(WHOLE)?;
            seen.SetBrush(background)?;
            // Flatten the UV displacement continuously into the shared centre.
            let displacement = if let Some(end) = self.flat_at {
                let depth = (middle / end).min(1.);
                let edge = 1. - depth;
                let dispersion = (bends - self.amount.bend) * (0.5 + 0.5 * fresnel(depth));
                BEND * edge * edge * (self.amount.bend + dispersion)
            } else {
                bends * bend(middle)
            };
            let f = format!("(b.half - {middle} * b.deep) / (b.half - {} * b.deep)", middle - displacement);
            seen.StartAnimation(h!("Scale.XY"), &self.expr(format!("Vector2({shrink}, {shrink}) * {f}"))?)?;
            seen.StartAnimation(h!("Offset.XY"), &self.expr(format!("b.half + b.from * {f}"))?)?;
            ring.Children()?.InsertAtTop(&seen)?;
            if !i.is_multiple_of(COARSE) && i != rings.start && i < cut.rings {
                ring.StartAnimation(h!("Opacity"), &self.expr(format!("b.t < {FINE} ? 0 : 1"))?)?;
            }
            if i > 0 {
                ring.SetClip(&clips[i - 1])?;
            }
            stack.Children()?.InsertAtTop(&ring)?;
        }
        Ok(stack)
    }
    fn soft(&self, stacks: &[(&Hue, ContainerVisual)], unit: f32, soft: f32) -> Result<SpriteVisual> {
        let (c, spare) = (self.c, SPARE * unit * soft);
        let shrink = self.shrink;
        let size = self.expr(format!("Vector2(Ceil((g.w + {0}) / {shrink} / {STEP}) * {STEP}, Ceil((g.h + {0}) / {shrink} / {STEP}) * {STEP})", spare * 2.0))?;
        let radius = SOFTEN * unit * soft / shrink;
        // One small refracted surface feeds all three colour taps. Fuse the
        // split and the edge antialiasing into a cached effect per display.
        let split = self.flat_at.is_some() && self.amount.fringe > 0.;
        let channels = if split { 3 } else { stacks.len() };
        let mut cache = self.cache.borrow_mut();
        let brush = if let Some((_, _, factory)) = cache.iter().find(|(n, r, _)| *n == channels && *r == radius.to_bits()) {
            factory.CreateBrush()?
        } else {
            let joined = match stacks {
                _ if split => Effect::sum(RAINBOW.iter().map(|h| Effect::only(source(h.name)?, h.share, 3).cast()).collect::<Result<_>>()?).cast()?,
                [one] => source(one.0.name)?,
                _ => Effect::sum(stacks.iter().map(|(h, _)| Effect::only(source(h.name)?, h.share, stacks.len()).cast()).collect::<Result<_>>()?).cast()?,
            };
            let factory = c.CreateEffectFactory(&Effect::blur(joined, radius))?;
            let brush = factory.CreateBrush()?;
            if cache.len() >= 6 {
                cache.remove(0);
            }
            cache.push((channels, radius.to_bits(), factory));
            brush
        };
        drop(cache);
        for (hue, rings) in stacks {
            rings.SetScale(Vector3 { X: 1.0 / shrink, Y: 1.0 / shrink, Z: 1.0 })?;
            rings.SetOffset(Vector3 { X: spare / shrink, Y: spare / shrink, Z: 0.0 })?;
            let room = c.CreateContainerVisual()?;
            room.Children()?.InsertAtTop(rings)?;
            room.StartAnimation(h!("Size"), &size)?;
            let bent = c.CreateVisualSurface()?;
            bent.SetSourceVisual(&room)?;
            bent.StartAnimation(h!("SourceSize"), &size)?;
            if split {
                for h in &RAINBOW {
                    let source = c.CreateSurfaceBrushWithSurface(&bent)?;
                    source.SetStretch(CompositionStretch::Fill)?;
                    let x = h.side * (self.amount.fringe * self.amount.bend * unit * 2. / shrink).min(spare / shrink);
                    source.SetOffset(Vector2 { X: x, Y: x * 0.35 })?;
                    brush.SetSourceParameter(h.name, &source)?;
                }
                continue;
            }
            let source = c.CreateSurfaceBrushWithSurface(&bent)?;
            source.SetStretch(CompositionStretch::Fill)?;
            brush.SetSourceParameter(hue.name, &source)?;
        }
        let sheet = c.CreateSpriteVisual()?;
        sheet.SetBrush(&brush)?;
        sheet.SetScale(Vector3 { X: shrink, Y: shrink, Z: 1.0 })?;
        sheet.SetOffset(Vector3 { X: -spare, Y: -spare, Z: 0.0 })?;
        sheet.StartAnimation(h!("Size"), &size)?;
        Ok(sheet)
    }
}

impl Refraction {
    pub fn new(c: &Compositor, shape: &CompositionPropertySet, patch: Patch, unit: f32, amount: Amount) -> Result<Refraction> {
        let shrink = patch.shrink;
        let mut r = Ring { flat_at: None, shrink, cache: patch.blur_cache.clone(), c, shape, thick: c.CreatePropertySet()?, amount };
        r.thick.InsertScalar(h!("t"), 1.0)?;
        r.thick.InsertScalar(h!("r"), 0.0)?;
        for name in [h!("half"), h!("deep"), h!("from")] {
            r.thick.InsertVector2(name, Vector2::default())?;
        }
        let [x, y] = &patch.origin;
        let thick = format!("Min(Min({unit}, Min(g.w, g.h) * {}) * g.k, Min(g.w, g.h) * {})", SHARE / BAND, MOST / BAND);
        // While a large panel changes size, sample only the live pooled blur.
        // Bring the rim back continuously over the final 96 DIPs. Everything
        // runs on the same compositor clock as the size spring.
        let thick = if patch.blurred.is_some() { format!("{thick} * Max(0, 1 - Max(Abs(g.goal.X - g.w), Abs(g.goal.Y - g.h)) / {})", 96. * unit) } else { thick };
        let from = format!("Vector2({shrink} * {x} - g.px + g.w * (g.ax - 0.5), {shrink} * {y} - g.py + g.h * (g.ay - 0.5))");
        for (name, e) in [(h!("t"), thick.as_str()), (h!("r"), "Min(g.r, g.h / 2)"), (h!("half"), "Vector2(g.w / 2, g.h / 2)"), (h!("deep"), "Vector2(b.t, b.t)"), (h!("from"), &from)] {
            r.thick.StartAnimation(name, &r.expr(e)?)?;
        }

        let [w, h] = &patch.size;
        let size = r.expr(format!("Vector2({w}, {h})"))?;
        let mut cut = Cut::new(amount.bend);
        // No extra refraction slices for sub-pixel edges at lower resolutions.
        cut.rings = if amount.bend == 0. { 1 } else { ((cut.rings as f32 * SHRINK / shrink).round() as usize).max(6) };
        // The colour and wallpaper blend is identical for every slice and
        // colour channel. Keep one live compositor surface per glass, in
        // patch coordinates. No frame copies or CPU timers are involved.
        let shared = || -> Result<CompositionBrush> {
            let sheet = c.CreateSpriteVisual()?;
            sheet.SetBrush(&patch.clear)?;
            sheet.StartAnimation(h!("Size"), &size)?;
            let live = c.CreateVisualSurface()?;
            live.SetSourceVisual(&sheet)?;
            live.StartAnimation(h!("SourceSize"), &size)?;
            let brush = c.CreateSurfaceBrushWithSurface(&live)?;
            brush.SetStretch(CompositionStretch::Fill)?;
            brush.cast()
        };
        let background = if patch.blurred.is_none() && shrink > SHRINK && cut.rings > 1 { shared().or_else(|_| patch.clear.cast())? } else { patch.clear.cast()? };
        let inner = if amount.bend == 0. {
            0
        } else if patch.blurred.is_some() {
            // At most one contour per resolved edge pixel, even with blur off.
            ((CRISP * unit / shrink).round() as usize).clamp(2, 4)
        } else {
            cut.crisp(amount.blur)
        };
        if patch.blurred.is_some() && inner > 0 {
            r.flat_at = Some(cut.edge(inner));
        }
        let end = if patch.blurred.is_some() { inner } else { cut.rings };
        let clips = (1..=end).map(|i| r.clip(cut.edge(i))).collect::<Result<Vec<_>>>()?;
        let visual = c.CreateContainerVisual()?;
        visual.StartAnimation(h!("Offset"), &r.expr("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)")?)?;
        for (hues, rings, soft) in [(hues(amount), 0..inner, SHARPEST), (&PLAIN, inner..cut.rings + 1, amount.blur)] {
            if rings.is_empty() {
                continue;
            }
            if patch.blurred.is_some() && rings.start == 0 && inner > 0 {
                let edge = r.stack(&cut, &clips, &background, &PLAIN[0], rings)?;
                edge.StartAnimation(h!("Size"), &size)?;
                let edge = r.soft(&[(&PLAIN[0], edge)], unit, SHARPEST)?;
                edge.StartAnimation(h!("Opacity"), &r.expr("b.t > 0 ? 1 : 0")?)?;
                visual.Children()?.InsertAtTop(&edge)?;
                continue;
            }
            if rings.start == inner {
                if let Some(blurred) = &patch.blurred {
                    // Keep colour separation on the rim. Sample the same
                    // softened desktop directly for all flat interiors.
                    let center = c.CreateContainerVisual()?;
                    if let Some(clip) = clips.last() {
                        center.SetClip(clip)?;
                    }
                    center.StartAnimation(h!("Size"), &r.expr("2 * b.half")?)?;
                    let pane = c.CreateSpriteVisual()?;
                    pane.SetBrush(blurred)?;
                    pane.StartAnimation(h!("Size"), &size)?;
                    pane.SetScale(Vector3 { X: shrink, Y: shrink, Z: 1.0 })?;
                    pane.StartAnimation(h!("Offset.XY"), &r.expr("b.half + b.from")?)?;
                    center.Children()?.InsertAtTop(&pane)?;
                    visual.Children()?.InsertAtTop(&center)?;
                    continue;
                }
            }
            let mut stacks = vec![];
            for hue in hues {
                let stack = r.stack(&cut, &clips, &background, hue, rings.clone())?;
                stack.StartAnimation(h!("Size"), &size)?;
                stacks.push((hue, stack));
            }
            visual.Children()?.InsertAtTop(&r.soft(&stacks, unit, soft)?)?;
        }
        Ok(Refraction { visual, _thick: r.thick, _seen: patch.seen })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{tests::*, Desktop};
    use crate::gfx::Gfx;
    use smooth_shapes::color::{rgb, Haze};
    use std::rc::Rc;

    const STRONGEST: f32 = 2.0;
    const LOOK: Amount = Amount { blur: 0.0, bend: 1.7, fringe: 1.6, flex: 0.0 };

    #[test]
    fn the_bend_ends_where_the_middle_begins() {
        assert_eq!((bend(0.0), bend(BAND)), (BEND, 0.0));
        assert!((0..440).all(|i| bend(i as f32 / 10.0) > bend(i as f32 / 10.0 + 0.1)));
        assert!(reach(1.0, 1.0) >= BEND * SWELL);
    }
    #[test]
    fn rings_fill_the_band_and_get_thinner_the_more_it_bends() {
        assert_eq!([0.0, 1.0, 1.25, STRONGEST].map(|b| Cut::new(b).rings), [FEW, FEW, 18, MANY]);
        for cut in [FEW, 18, MANY].map(|rings| Cut { rings }) {
            assert_eq!((cut.edge(0), cut.edge(cut.rings), cut.middle(cut.rings)), (0.0, BAND, BAND));
            assert!(cut.edge(1) < SHRINK * 1.1);
        }
    }
    #[test]
    fn the_sharp_edge_gets_wider_the_less_is_blurred() {
        for cut in [FEW, MANY].map(|rings| Cut { rings }) {
            let wide = |blur: f32| cut.edge(cut.crisp(blur));
            assert_eq!([0.0, SHARPEST].map(|b| cut.crisp(b)), [cut.rings + 1; 2]);
            assert!([1.0, 2.0].map(wide).iter().all(|w| (w - CRISP).abs() < cut.edge(1)));
            assert!((0..200).map(|i| i as f32 / 100.0).all(|b| wide(b) >= wide(b + 0.01)));
        }
    }
    #[test]
    fn the_colours_add_up_to_white() {
        for hues in [&PLAIN[..], &RAINBOW[..]] {
            for i in 0..3 {
                assert!((hues.iter().map(|h| h.share[i]).sum::<f32>() - 1.0).abs() < 1e-6);
            }
            assert_eq!(hues.iter().map(|h| h.side).sum::<f32>(), 0.0);
        }
        assert_eq!(hues(Amount { fringe: 0.0, ..LOOK }).len(), 1);
        assert_eq!(hues(Amount { bend: 0.0, ..LOOK }).len(), 1);
        assert_eq!(hues(LOOK).len(), RAINBOW.len());
    }
    #[test]
    fn the_strongest_edge_stays_within_reach() {
        const STEPS: usize = 440;
        for amount in [0.0, 0.5, 1.0, 1.5, STRONGEST] {
            for bends in RAINBOW.each_ref().map(|h| h.bends(Amount { bend: amount, fringe: STRONGEST, ..LOOK })) {
                let from = |i: usize| {
                    let depth = BAND * i as f32 / STEPS as f32;
                    (depth, depth - bends * bend(depth))
                };
                assert_eq!(from(STEPS), (BAND, BAND));
                for (depth, seen) in (0..=STEPS).map(from) {
                    assert!(seen <= depth && seen >= -reach(1.0, amount));
                    let half = BAND / MOST / 2.0;
                    let shrunk = (half - depth) / (half - seen);
                    assert!(shrunk > 0.0 && shrunk <= 1.0);
                }
                assert!((0..STEPS).map(|i| from(i + 1).1 - from(i).1).all(|d| d > 0.0));
            }
        }
    }

    fn line(gfx: &Rc<Gfx>, amount: Amount) -> Vec<[f32; 3]> {
        const SLOPE: f32 = 30.0;
        let c = &gfx.compositor;
        let mut d = Desktop::new(gfx, 0, SIZE, None, rgb(0), Haze::full(true)).unwrap();
        behind(&d, &sheet(gfx, 0x303030));
        let bar = sheet(gfx, 0xd0d0d0);
        bar.SetSize(Vector2 { X: 14.0, Y: 900.0 }).unwrap();
        bar.SetOffset(Vector3 { X: 493.0, Y: -200.0, Z: 0.0 }).unwrap();
        bar.SetCenterPoint(Vector3 { X: 7.0, Y: 450.0, Z: 0.0 }).unwrap();
        bar.SetRotationAngleInDegrees(SLOPE).unwrap();
        behind(&d, &bar);
        picture(&mut d);
        let shape = c.CreatePropertySet().unwrap();
        for (name, v) in [(h!("px"), 300.0), (h!("py"), 200.0), (h!("w"), 400.0), (h!("h"), 300.0), (h!("ax"), 0.0), (h!("ay"), 0.0), (h!("r"), 28.0), (h!("k"), 1.0)] {
            shape.InsertScalar(name, v).unwrap();
        }
        let expr = |e: &HSTRING| {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &shape)?;
            Ok(x)
        };
        let patch = d.scene().patch(c, reach(1.0, amount.bend), expr).unwrap();
        let bent = Refraction::new(c, &shape, patch, 1.0, amount).unwrap();
        let held = c.CreateContainerVisual().unwrap();
        held.SetOffset(Vector3 { X: -300.0, Y: -200.0, Z: 0.0 }).unwrap();
        held.Children().unwrap().InsertAtTop(&bent.visual).unwrap();
        let px = photo(gfx, &held.cast().unwrap());
        let middle = |y: usize, colour: usize| {
            let row = |x: usize| px[(y * 400 + x) * 4 + colour] as f32;
            let dark = row(60).min(row(340));
            let (sum, at) = (60..340).map(|x| (x, (row(x) - dark - 12.0).max(0.0))).fold((0.0, 0.0), |(s, a), (x, v)| (s + v, a + v * x as f32));
            at / sum
        };
        (0..70).map(|y| [0, 1, 2].map(|colour| middle(y, colour))).collect()
    }
    #[test]
    fn a_line_bends_in_one_smooth_curve() {
        let (_queue, gfx) = stage();
        for blur in [0.0, 0.5, 1.0] {
            let at = line(&gfx, Amount { blur, ..LOOK });
            let jumps = at.windows(3).flat_map(|w| [0, 1, 2].map(|i| (w[0][i] - 2.0 * w[1][i] + w[2][i]).abs()));
            let most = jumps.fold(0.0, f32::max);
            assert!(most < 0.7, "{blur} {most} {at:?}");
        }
    }
    #[test]
    fn colours_part_at_the_edge_and_meet_inside() {
        let apart = |a: &[f32; 3]| (a[0] - a[2]).abs();
        let (_queue, gfx) = stage();
        let at = line(&gfx, LOOK);
        assert!(apart(&at[3]) > 1.0 && apart(&at[3]) > apart(&at[20]) && apart(&at[60]) < 0.1, "{at:?}");
        assert!((at[3][1] - at[3][0]) * (at[3][2] - at[3][1]) > 0.0);
        assert!(line(&gfx, Amount { fringe: 0.0, ..LOOK }).iter().all(|a| apart(a) < 0.1));
    }
}

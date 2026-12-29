//! A monitor's live colour and blur pyramid. All sizes are already in
//! downsampled desktop pixels. Composition retains the targets and propagates
//! dirt from DWM. No timers, readbacks or per-pane copies here.
use super::*;

pub(super) struct Pool {
    pub key: (f32, f32),

    pub(super) clear: ICompositionSurface,
    pub(super) soft: Option<ICompositionSurface>,
    mirror: CompositionEffectFactory,
    even: Option<CompositionEffectFactory>,
    _input: Seen,
}

fn surface(c: &Compositor, brush: &CompositionEffectBrush, size: Vector2) -> Result<ICompositionSurface> {
    let sprite = c.CreateSpriteVisual()?;
    sprite.SetSize(size)?;
    sprite.SetBrush(brush)?;
    let surface = c.CreateVisualSurface()?;
    surface.SetSourceVisual(&sprite)?;
    surface.SetSourceSize(size)?;
    surface.cast()
}

// Four-tap Dual Kawase variant. Composition limits a graph to four inputs.
// Use bilinear diagonals on the way down and a rotated cross on the way up.
const DOWN: [(f32, f32); 4] = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)];
const UP: [(f32, f32); 4] = [(-1.5, 0.), (1.5, 0.), (0., -1.5), (0., 1.5)];

fn pass(c: &Compositor, src: &ICompositionSurface, size: Vector2, taps: &[(f32, f32); 4], radius: f32) -> Result<ICompositionSurface> {
    let names = [h!("west"), h!("east"), h!("north"), h!("south")];
    let nodes = names.iter().map(|n| Effect::weight(mirrored(n)?, 0.25).cast()).collect::<Result<_>>()?;
    let brush = c.CreateEffectFactory(&Effect::sum(nodes))?.CreateBrush()?;
    for (name, &(x, y)) in names.into_iter().zip(taps) {
        let b = c.CreateSurfaceBrushWithSurface(src)?;
        b.SetStretch(CompositionStretch::Fill)?;
        b.SetOffset(Vector2 { X: x * radius, Y: y * radius })?;
        brush.SetSourceParameter(name, &b)?;
    }
    surface(c, &brush, size)
}

impl Pool {
    pub fn new(c: &Compositor, scene: &Scene, unit: f32, blur: f32) -> Result<Self> {
        let size = scene.size;
        let mix = scene.looks.clear.CreateBrush()?;
        let windows = c.CreateSurfaceBrush()?;
        crate::gfx::lay(&windows)?;
        mix.SetSourceParameter(WINDOWS, &windows)?;
        if let Some(g) = &scene.ground {
            let ground = c.CreateSurfaceBrushWithSurface(&g.surface)?;
            ground.SetStretch(CompositionStretch::Fill)?;
            mix.SetSourceParameter(GROUND, &ground)?;
        }
        let input = Seen { sight: scene.sight.clone(), brush: windows };
        {
            let mut sight = scene.sight.borrow_mut();
            sight.put(&input.brush)?;
            sight.brushes.push(input.brush.clone());
        }
        let clear = surface(c, &mix, size)?;
        let mirror = c.CreateEffectFactory(&Effect::mirror(source(WINDOWS)?))?;
        let even = scene.inks().map(|_| -> Result<_> { c.CreateEffectFactory(&Effect::blur(mirrored(WINDOWS)?, EVEN * SHRINK / scene.shrink)) }).transpose()?;
        let soft = if blur > 0.25 {
            let half = Vector2 { X: (size.X * 0.5).ceil(), Y: (size.Y * 0.5).ceil() };
            let radius = (unit * blur * SHRINK / scene.shrink).clamp(0.25, 3.);
            let down = pass(c, &clear, half, &DOWN, 0.5 * radius)?;
            Some(pass(c, &down, size, &UP, radius)?)
        } else {
            None
        };
        Ok(Self { key: (unit, blur), clear, soft, mirror, even, _input: input })
    }

    pub fn sample(&self, c: &Compositor, aim: impl Fn(&CompositionSurfaceBrush) -> Result<()>, lens: bool) -> Result<(CompositionEffectBrush, Option<CompositionEffectBrush>)> {
        let take = |surface: &ICompositionSurface| -> Result<_> {
            let brush = c.CreateSurfaceBrushWithSurface(surface)?;
            aim(&brush)?;
            let filter = if lens { &self.mirror } else { self.even.as_ref().unwrap_or(&self.mirror) };
            let effect = filter.CreateBrush()?;
            effect.SetSourceParameter(WINDOWS, &brush)?;
            Ok(effect)
        };
        if lens {
            Ok((take(&self.clear)?, Some(take(self.soft.as_ref().unwrap_or(&self.clear))?)))
        } else {
            Ok((take(&self.clear)?, None))
        }
    }
}

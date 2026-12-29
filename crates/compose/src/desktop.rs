use crate::effect::{source, Effect};
use crate::gfx::Gfx;
use crate::ink;
use crate::lens;
use crate::thumbs::Live;
use smooth_shapes::color::{Color, Haze};
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectComposition::{DCompositionGetFrameId, COMPOSITION_FRAME_ID_COMPLETED};
use windows::UI::Composition::*;
use windows_future::{AsyncStatus, IAsyncOperation};
use windows_numerics::{Matrix3x2, Vector2, Vector3};

mod pool;

pub(crate) const SHRINK: f32 = 3.0;
pub(crate) const STEP: f32 = 24.0;
const DETAIL: f32 = 0.5;

const TILE: f32 = 64.0;
const MARGIN: f32 = 24.0;
const SWING: f32 = 0.15;
const EVEN: f32 = 9.0;
const PATIENCE: Duration = Duration::from_millis(400);

static PICTURES: AtomicU64 = AtomicU64::new(0);

fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}
fn within(inner: Rect, outer: Rect) -> bool {
    around(inner, outer) == outer
}
fn swung(now: Rect, to: Rect) -> Rect {
    let far = |a: f32, b: f32, c: f32, d: f32| (a - b).abs().max((c - d).abs()) * SWING;
    around(now, to).inset(-far(now.x, to.x, now.right(), to.right()), -far(now.y, to.y, now.bottom(), to.bottom()))
}
fn tiled(r: Rect, size: (f32, f32)) -> Rect {
    let side = |from: f32, to: f32, all: f32| {
        let last = ((all - TILE).max(0.0) / TILE).floor() * TILE;
        let from = ((from / TILE).floor() * TILE).clamp(0.0, last);
        (from, ((to / TILE).ceil() * TILE).max(from + TILE).min(all) - from)
    };
    let ((x, w), (y, h)) = (side(r.x, r.right(), size.0), side(r.y, r.bottom(), size.1));
    rect(x, y, w, h)
}
fn next(last: Option<Rect>, need: Rect, moving: bool) -> Rect {
    match last {
        Some(l) if moving || !within(need, l) => around(l, need),
        _ => need,
    }
}
fn tired(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= PATIENCE
}
fn pixels(area: Rect) -> SizeInt32 {
    let side = |all: f32| ((all * DETAIL) as i32).max(1);
    SizeInt32 { Width: side(area.w), Height: side(area.h) }
}

pub fn area(glass: impl Iterator<Item = (Rect, Rect)>, unit: f32, bend: f32, size: (f32, f32)) -> Option<Rect> {
    let more = lens::reach(unit, bend) + MARGIN * unit;
    glass.map(|(now, to)| swung(now, to)).reduce(around).map(|r| tiled(r.inset(-more, -more), size))
}

struct View {
    source: isize,
    at: Rect,
    live: Live,
}

#[derive(Clone)]
struct Ground {
    surface: ICompositionSurface,
    scale: Vector2,
}

struct Picture {
    surface: ICompositionSurface,
    scale: f32,
    from: (f32, f32),
}

struct Sight {
    bare: bool,
    shrink: f32,
    nothing: ICompositionSurface,
    picture: Option<Picture>,
    brushes: Vec<CompositionSurfaceBrush>,
    waits: bool,
    veiled: Vec<(ContainerVisual, SpriteVisual)>,
}

impl Sight {
    // Don't depend on the alpha of an empty DWM surface after the last
    // thumbnail leaves. Detach it until a window returns.
    fn wallpaper_only(&mut self, bare: bool) -> Result<()> {
        if self.bare != bare {
            self.bare = bare;
            self.brushes.iter().try_for_each(|b| self.put(b))?;
        }
        Ok(())
    }
    fn put(&self, brush: &CompositionSurfaceBrush) -> Result<()> {
        let Some(p) = self.picture.as_ref().filter(|_| !self.bare) else { return brush.SetSurface(&self.nothing) };
        brush.SetScale(Vector2 { X: p.scale, Y: p.scale })?;
        brush.SetTransformMatrix(Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: p.from.0 / self.shrink, M32: p.from.1 / self.shrink })?;
        brush.SetSurface(&p.surface)
    }
    fn change(&mut self, picture: Option<Picture>) -> Result<()> {
        self.picture = picture;
        let done = self.brushes.iter().try_for_each(|b| self.put(b));
        self.unveil().and(done)
    }
    fn unveil(&mut self) -> Result<()> {
        self.waits = false;
        self.veiled.drain(..).try_for_each(|(glass, before)| glass.SetIsVisible(true).and_then(|_| before.SetIsVisible(false)))
    }
}

pub(crate) struct Seen {
    sight: Rc<RefCell<Sight>>,
    brush: CompositionSurfaceBrush,
}

impl Drop for Seen {
    fn drop(&mut self) {
        self.sight.borrow_mut().brushes.retain(|b| *b != self.brush);
    }
}

#[derive(Clone)]
pub struct Scene {
    pool: Option<Rc<pool::Pool>>,
    shrink: f32,
    blur_cache: lens::BlurCache,
    sight: Rc<RefCell<Sight>>,
    ground: Option<Ground>,
    size: Vector2,
    looks: Looks,
}

#[derive(Clone)]
struct Looks {
    clear: CompositionEffectFactory,
    inks: Option<Inks>,
}
#[derive(Clone)]
pub(crate) struct Inks {
    even: CompositionEffectFactory,
    pub bright: CompositionEffectFactory,
    pub dark: CompositionEffectFactory,
}

pub struct Patch {
    pub(crate) blurred: Option<CompositionEffectBrush>,
    pub(crate) shrink: f32,
    pub(crate) blur_cache: lens::BlurCache,
    pub clear: CompositionEffectBrush,
    pub origin: [String; 2],
    pub size: [String; 2],
    pub(crate) seen: Option<Seen>,
}

const WINDOWS: &HSTRING = h!("windows");
const GROUND: &HSTRING = h!("ground");

fn mirrored(name: &HSTRING) -> Result<IGraphicsEffectSource> {
    Effect::mirror(source(name)?).cast()
}

fn look(c: &Compositor, plain: Option<Color>, haze: Haze, shrink: f32) -> Result<Looks> {
    let windows = mirrored(WINDOWS)?;
    let (tone, boost) = (haze.tone(), haze.boost());
    let windows = if haze.dark { Effect::tone(Effect::saturation(windows, boost).cast()?, tone) } else { Effect::saturation(Effect::tone(windows, tone).cast()?, boost) };
    let ground = match plain {
        Some(p) => Effect::fill([p.r, p.g, p.b, 1.0]).cast()?,
        None => mirrored(GROUND)?,
    };
    let clear = Effect::over(ground, windows.cast()?);
    let inks = |turns| -> Result<Inks> {
        let [bright, dark] = ink::masks(c, turns)?;
        Ok(Inks { even: c.CreateEffectFactory(&Effect::blur(clear.cast()?, EVEN * SHRINK / shrink))?, bright, dark })
    };
    Ok(Looks { inks: haze.turns.map(inks).transpose()?, clear: c.CreateEffectFactory(&clear)? })
}

fn floor(wall: Option<&CompositionBrush>, small: Vector2) -> Result<Option<Ground>> {
    let Some(w) = wall.and_then(|w| w.cast::<CompositionSurfaceBrush>().ok()) else { return Ok(None) };
    let surface = w.Surface()?;
    let own = surface.cast::<CompositionDrawingSurface>()?.Size()?;
    Ok(Some(Ground { surface, scale: Vector2 { X: small.X / own.Width, Y: small.Y / own.Height } }))
}

impl Scene {
    pub(crate) fn veil(&self, glass: &ContainerVisual, before: &SpriteVisual) -> Result<()> {
        let mut sight = self.sight.borrow_mut();
        if !sight.waits {
            return before.SetIsVisible(false);
        }
        glass.SetIsVisible(false)?;
        sight.veiled.push((glass.clone(), before.clone()));
        Ok(())
    }
    pub fn patch(&self, c: &Compositor, reach: f32, shape: impl Fn(&HSTRING) -> Result<ExpressionAnimation>) -> Result<Patch> {
        self.part(c, &self.looks.clear, reach, shape)
    }
    pub(crate) fn inks(&self) -> Option<&Inks> {
        self.looks.inks.as_ref()
    }
    pub(crate) fn even(&self, c: &Compositor, inks: &Inks, more: f32, shape: impl Fn(&HSTRING) -> Result<ExpressionAnimation>) -> Result<Patch> {
        self.part(c, &inks.even, EVEN * SHRINK * 3.0 + more, shape)
    }
    fn part(&self, c: &Compositor, look: &CompositionEffectFactory, reach: f32, shape: impl Fn(&HSTRING) -> Result<ExpressionAnimation>) -> Result<Patch> {
        let shrink = self.shrink;
        let margin = (reach / shrink).ceil() + 1.0;
        let sides = [("px", "w", "ax", self.size.X), ("py", "h", "ay", self.size.Y)];
        let near = |i: usize| format!("(g.{} - g.{} * g.{})", sides[i].0, sides[i].1, sides[i].2);
        let origin = [0, 1].map(|i| format!("(Floor({} / {shrink}) - {margin})", near(i)));
        let whole = sides.map(|(_, side, ..)| format!("(Ceil(g.{side} / {shrink} / {STEP}) * {STEP} + {})", margin * 2.0 + 1.0));

        let aim = |b: &CompositionSurfaceBrush| -> Result<()> {
            crate::gfx::lay(b)?;
            b.StartAnimation(h!("Offset"), &shape(&HSTRING::from(format!("Vector2(-{}, -{})", origin[0], origin[1])))?)
        };
        if let Some(pool) = &self.pool {
            let (clear, blurred) = pool.sample(c, aim, look == &self.looks.clear)?;
            return Ok(Patch { shrink, blur_cache: self.blur_cache.clone(), clear, blurred, origin, size: whole, seen: None });
        }
        let clear = look.CreateBrush()?;
        let windows = c.CreateSurfaceBrush()?;
        aim(&windows)?;
        clear.SetSourceParameter(WINDOWS, &windows)?;
        if let Some(g) = &self.ground {
            let ground = c.CreateSurfaceBrushWithSurface(&g.surface)?;
            aim(&ground)?;
            ground.SetScale(g.scale)?;
            clear.SetSourceParameter(GROUND, &ground)?;
        }
        let mut sight = self.sight.borrow_mut();
        sight.put(&windows)?;
        sight.brushes.push(windows.clone());
        let seen = Seen { sight: self.sight.clone(), brush: windows };
        Ok(Patch { shrink, blur_cache: self.blur_cache.clone(), clear, blurred: None, origin, size: whole, seen: Some(seen) })
    }
}

struct Flat {
    shrink: f32,
    stage: ContainerVisual,
    next: Option<(IAsyncOperation<ICompositionSurface>, Rect)>,
    last: Option<Rect>,
    old: bool,
}

pub struct Desktop {
    live_area: Option<Rect>,
    gfx: Rc<Gfx>,
    win: HWND,
    windows: ContainerVisual,
    flat: Option<Flat>,
    scene: Scene,
    worn: (Option<Color>, Haze),
    device: u64,
    since: Option<Instant>,
    views: Vec<View>,
}

pub fn frames() -> u64 {
    unsafe { DCompositionGetFrameId(COMPOSITION_FRAME_ID_COMPLETED) }.unwrap_or(0)
}

pub fn pictures() -> u64 {
    PICTURES.load(Ordering::Relaxed)
}

impl Desktop {
    pub fn new(gfx: &Rc<Gfx>, win: isize, size: (f32, f32), wall: Option<&CompositionBrush>, plain: Color, haze: Haze) -> Result<Desktop> {
        Self::scaled(gfx, win, size, wall, plain, haze, 3)
    }
    pub fn is_live(&self) -> bool {
        self.flat.is_none()
    }
    pub fn divisor(&self) -> u32 {
        self.scene.shrink as u32
    }
    pub fn scaled(gfx: &Rc<Gfx>, win: isize, size: (f32, f32), wall: Option<&CompositionBrush>, plain: Color, haze: Haze, divisor: u32) -> Result<Desktop> {
        let shrink = divisor.clamp(3, 6) as f32;
        let c = &gfx.compositor;
        let small = Vector2 { X: (size.0 / shrink).ceil(), Y: (size.1 / shrink).ceil() };
        let windows = c.CreateContainerVisual()?;
        windows.SetSize(Vector2 { X: size.0, Y: size.1 })?;
        windows.SetScale(Vector3 { X: DETAIL, Y: DETAIL, Z: 1.0 })?;
        let flat = Flat { shrink, stage: c.CreateContainerVisual()?, next: None, last: None, old: false };
        flat.stage.Children()?.InsertAtTop(&windows)?;

        let ground = floor(wall, small)?;
        let bare = ground.is_none().then_some(plain);
        let looks = look(c, bare, haze, shrink)?;
        Ok(Desktop {
            live_area: None,
            gfx: gfx.clone(),
            win: HWND(win as _),
            windows,
            flat: Some(flat),
            scene: Scene {
                pool: None,
                shrink,
                blur_cache: Default::default(),
                sight: Rc::new(RefCell::new(Sight { shrink, bare: false, nothing: gfx.nothing()?, picture: None, brushes: vec![], waits: true, veiled: vec![] })),
                ground,
                size: small,
                looks,
            },
            worn: (bare, haze),
            device: gfx.generation(),
            since: None,
            views: vec![],
        })
    }

    pub fn scene(&self) -> Scene {
        self.scene.clone()
    }
    pub fn lasts(&self) -> bool {
        self.device == self.gfx.generation()
    }
    pub fn dress(&mut self, wall: Option<&CompositionBrush>, plain: Color, haze: Haze) -> Result<()> {
        let ground = floor(wall, self.scene.size)?;
        let worn = (ground.is_none().then_some(plain), haze);
        if worn != self.worn || self.scene.ground.as_ref().map(|g| &g.surface) != ground.as_ref().map(|g| &g.surface) {
            self.scene.pool = None;
        }
        if worn != self.worn {
            let c = &self.gfx.compositor;
            self.scene.looks = look(c, worn.0, haze, self.scene.shrink)?;
            self.worn = worn;
        }
        self.scene.ground = ground;
        Ok(())
    }
    /// The legacy snapshot path keeps local filters. Live scenes share one
    /// GPU graph per monitor, including when an island is replaced mid-flight.
    pub fn prepare(&mut self, unit: f32, blur: f32) {
        if self.is_live() && self.scene.pool.as_ref().is_none_or(|p| p.key != (unit, blur)) {
            self.scene.pool = pool::Pool::new(&self.gfx.compositor, &self.scene, unit, blur).inspect_err(|e| eprintln!("shared blur unavailable {e:?}")).ok().map(Rc::new);
        }
    }
    pub fn rest(&mut self) {
        self.since = None;
        self.live_area = None;
        if self.is_live() {
            let _ = self.scene.sight.borrow_mut().wallpaper_only(true);
        }
        if self.views.is_empty() {
            return;
        }
        self.views.clear();
        let _ = self.stack();
        if let Some(f) = &mut self.flat {
            (f.next, f.old) = (None, true);
        }
    }
    pub fn place(&self) -> Option<Rect> {
        self.flat.as_ref().filter(|f| f.old).and_then(|f| f.last)
    }
    pub fn wait(&mut self, now: Instant) {
        let since = *self.since.get_or_insert(now);
        let mut sight = self.scene.sight.borrow_mut();
        if sight.waits && tired(since, now) {
            let _ = sight.unveil();
        }
    }

    pub fn blank(&self) -> bool {
        !self.views.is_empty() && self.scene.sight.borrow().picture.is_none() && self.flat.as_ref().is_some_and(|f| f.next.is_none())
    }
    pub fn covers(&self, need: Rect) -> bool {
        if self.is_live() {
            return self.live_area.is_some_and(|a| within(need, a));
        }
        self.views.is_empty() || self.flat.as_ref().is_none_or(|f| !f.old && f.last.is_some_and(|l| within(need, l)))
    }
    /// A moving panel keeps its full swept area. Do not invalidate a chain
    /// of compositor surfaces on each intermediate spring position.
    pub fn limit(&mut self, need: Rect, moving: bool) -> Rect {
        let r = next(self.live_area, need, moving);
        if self.live_area != Some(r) {
            if let Ok(size) = self.windows.Size() {
                if let Ok(clip) = self.gfx.compositor.CreateInsetClipWithInsets(r.x, r.y, (size.X - r.right()).max(0.), (size.Y - r.bottom()).max(0.)) {
                    let _ = self.windows.SetClip(&clip);
                }
            }
            self.live_area = Some(r);
        }
        r
    }
    pub fn look(&mut self, again: bool, need: Rect, moving: bool) -> bool {
        let again = again && !self.views.is_empty();
        match self.flat.as_mut().map(|f| f.look(&self.gfx, &self.windows, &self.scene.sight, again.then(|| next(f.last, need, moving)))) {
            Some(Ok(waits)) => waits,
            Some(Err(_)) => self.direct().is_err(),
            None => false,
        }
    }
    /// Link the DWM thumbnails straight to the glass. The compositor now
    /// samples the current content on each present without CPU snapshots.
    pub fn live(mut self) -> Result<Self> {
        self.direct()?;
        Ok(self)
    }
    fn direct(&mut self) -> Result<()> {
        let Some(flat) = self.flat.take() else { return Ok(()) };
        flat.stage.Children()?.RemoveAll()?;
        self.windows.SetScale(Vector3 { X: 1.0 / self.scene.shrink, Y: 1.0 / self.scene.shrink, Z: 1.0 })?;
        self.windows.SetOffset(Vector3::default())?;
        let c = &self.gfx.compositor;
        let (whole, live) = (c.CreateContainerVisual()?, c.CreateVisualSurface()?);
        whole.SetSize(self.scene.size)?;
        whole.Children()?.InsertAtTop(&self.windows)?;
        live.SetSourceVisual(&whole)?;
        live.SetSourceSize(self.scene.size)?;
        self.scene.sight.borrow_mut().change(Some(Picture { surface: live.cast()?, scale: 1.0, from: (0.0, 0.0) }))
    }

    pub fn show(&mut self, list: &[(isize, Rect)]) -> bool {
        if list.is_empty() && self.views.is_empty() {
            self.bare();
            return false;
        }
        if self.views.len() == list.len() && self.views.iter().zip(list).all(|(v, l)| v.source == l.0 && v.at == l.1) {
            return false;
        }
        let order: Vec<isize> = self.views.iter().map(|v| v.source).collect();
        let mut old = std::mem::take(&mut self.views);
        for (source, at) in list {
            let view = match old.iter().position(|v| v.source == *source) {
                Some(i) => {
                    let mut v = old.remove(i);
                    let _ = v.go(*at);
                    Some(v)
                }
                None => self.open(*source, *at).ok(),
            };
            self.views.extend(view);
        }
        if self.views.is_empty() {
            self.bare();
        } else if self.is_live() {
            let _ = self.scene.sight.borrow_mut().wallpaper_only(false);
        }
        if !old.is_empty() || self.views.iter().map(|v| v.source).ne(order) {
            let _ = self.stack();
        }
        true
    }

    fn bare(&mut self) {
        let Some(f) = &mut self.flat else {
            let _ = self.scene.sight.borrow_mut().wallpaper_only(true);
            return;
        };
        (f.next, f.last) = (None, None);
        let mut sight = self.scene.sight.borrow_mut();
        if sight.waits || sight.picture.is_some() {
            let _ = sight.change(None);
        }
    }

    fn stack(&self) -> Result<()> {
        let kids = self.windows.Children()?;
        kids.RemoveAll()?;
        self.views.iter().try_for_each(|v| kids.InsertAtTop(&v.live.visual))
    }

    fn open(&self, source: isize, at: Rect) -> Result<View> {
        let live = Live::new(&self.gfx, self.win, source, at.w as i32, at.h as i32)?;
        live.visual.SetOffset(Vector3 { X: at.x, Y: at.y, Z: 0.0 })?;
        Ok(View { source, at, live })
    }
}

impl Flat {
    fn look(&mut self, gfx: &Gfx, windows: &ContainerVisual, sight: &RefCell<Sight>, area: Option<Rect>) -> Result<bool> {
        if let Some((op, seen)) = &self.next {
            match op.Status()? {
                AsyncStatus::Started => return Ok(true),
                AsyncStatus::Completed => sight.borrow_mut().change(Some(Picture { surface: op.GetResults()?, scale: 1.0 / (self.shrink * DETAIL), from: (seen.x, seen.y) }))?,
                _ => return Err(op.ErrorCode()?.into()),
            }
            self.next = None;
        }
        if let Some(area) = area {
            let size = pixels(area);
            self.stage.SetSize(Vector2 { X: size.Width as f32, Y: size.Height as f32 })?;
            windows.SetOffset(Vector3 { X: -area.x * DETAIL, Y: -area.y * DETAIL, Z: 0.0 })?;
            self.next = Some((gfx.capture(&self.stage, size)?, area));
            (self.last, self.old) = (Some(area), false);
            PICTURES.fetch_add(1, Ordering::Relaxed);
        }
        Ok(area.is_some())
    }
}

impl View {
    fn go(&mut self, at: Rect) -> Result<()> {
        let was = std::mem::replace(&mut self.at, at);
        if (was.w, was.h) != (at.w, at.h) {
            self.live.resize(at.w as i32, at.h as i32)?;
        }
        self.live.visual.SetOffset(Vector3 { X: at.x, Y: at.y, Z: 0.0 })
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.windows.Children().and_then(|k| k.RemoveAll());
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use smooth_shapes::color::rgb;

    const SCREEN: (f32, f32) = (2560.0, 1440.0);

    #[test]
    fn an_area_is_rounded_outward_and_ends_with_the_screen() {
        assert_eq!(tiled(rect(70.0, 130.0, 50.0, 70.0), SCREEN), rect(64.0, 128.0, 64.0, 128.0));
        assert_eq!(tiled(rect(64.0, 128.0, 64.0, 64.0), SCREEN), rect(64.0, 128.0, 64.0, 64.0));
        assert_eq!(tiled(rect(-300.0, 1380.0, 5000.0, 400.0), SCREEN), rect(0.0, 1344.0, 2560.0, 96.0));
        assert_eq!(tiled(rect(71.0, 131.0, 48.0, 68.0), SCREEN), tiled(rect(70.0, 130.0, 50.0, 70.0), SCREEN));
    }
    #[test]
    fn an_area_is_never_empty_and_starts_on_a_whole_pixel() {
        for size in [SCREEN, (1366.0, 768.0), (1921.0, 1081.0), (40.0, 1.0)] {
            for at in [-900.0, 0.0, 33.0, 700.0, 1365.5, 1920.0, 9000.0] {
                let r = tiled(rect(at, at, 0.0, 0.0), size);
                let p = pixels(r);
                assert!(p.Width > 0 && p.Height > 0 && within(r, rect(0.0, 0.0, size.0, size.1)), "{r:?}");
                assert_eq!(((r.x * DETAIL).fract(), (r.y * DETAIL).fract()), (0.0, 0.0));
            }
        }
        assert_eq!((pixels(rect(0.0, 0.0, 1366.0, 769.0)).Width, pixels(rect(0.0, 0.0, 1366.0, 769.0)).Height), (683, 384));
    }
    #[test]
    fn an_area_holds_all_glass_where_it_is_and_where_it_goes() {
        let bar = rect(900.0, 1380.0, 700.0, 48.0);
        let (small, large) = (rect(1200.0, 1380.0, 200.0, 48.0), rect(1000.0, 700.0, 600.0, 728.0));
        let all = |v: &[(Rect, Rect)]| area(v.iter().copied(), 1.0, 1.0, SCREEN);
        assert_eq!(all(&[]), None);
        let rest = all(&[(bar, bar)]).unwrap();
        assert!(rest.y > 1100.0 && rest.bottom() == 1440.0);
        let opens = all(&[(bar, bar), (small, large)]).unwrap();
        assert!(within(large, opens) && within(rest, opens));
        let past = rect(large.x - 20.0, large.y - 62.0, large.w + 40.0, large.h + 62.0);
        assert!(within(all(&[(bar, bar), (past, large)]).unwrap(), opens));
    }
    #[test]
    fn an_area_shrinks_only_at_rest() {
        let (small, large, other) = (rect(64.0, 64.0, 64.0, 64.0), rect(0.0, 0.0, 256.0, 256.0), rect(256.0, 0.0, 64.0, 64.0));
        assert!(within(small, large) && within(large, large) && !within(large, small) && !within(other, large));
        assert_eq!((next(None, small, true), next(Some(large), small, true), next(Some(large), small, false)), (small, large, small));
        assert_eq!((next(Some(small), large, false), next(Some(large), other, false)), (large, rect(0.0, 0.0, 320.0, 256.0)));
    }

    fn until<T>(op: &IAsyncOperation<T>) -> T
    where
        T: windows::core::RuntimeType + 'static,
    {
        use windows::Win32::UI::WindowsAndMessaging::*;
        for _ in 0..500 {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            if op.Status().unwrap() != AsyncStatus::Started {
                return op.GetResults().unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no picture");
    }

    #[test]
    fn a_part_shows_the_same_as_the_whole() {
        use windows::Win32::System::WinRT::*;
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let c = &gfx.compositor;
        let size = (1280.0, 720.0);
        let mut d = Desktop::new(&gfx, 0, size, None, rgb(0x000000), Haze::full(true)).unwrap();
        for i in 0..80 {
            let v = c.CreateSpriteVisual().unwrap();
            let shade = (i * 37 % 200 + 40) as u32;
            v.SetBrush(&c.CreateColorBrushWithColor(crate::glass::ui_color(rgb(shade << 16 | (255 - shade) << 8 | (i * 91 % 255) as u32))).unwrap()).unwrap();
            v.SetSize(Vector2 { X: 61.0, Y: 47.0 }).unwrap();
            v.SetOffset(Vector3 { X: (i % 10) as f32 * 128.0 + 9.0, Y: (i / 10) as f32 * 90.0 + 5.0, Z: 0.0 }).unwrap();
            d.windows.Children().unwrap().InsertAtTop(&v).unwrap();
        }
        let glass = rect(700.0, 420.0, 240.0, 120.0);
        let shape = c.CreatePropertySet().unwrap();
        for (name, v) in [(h!("px"), glass.x), (h!("py"), glass.y), (h!("w"), glass.w), (h!("h"), glass.h), (h!("ax"), 0.0), (h!("ay"), 0.0)] {
            shape.InsertScalar(name, v).unwrap();
        }
        let patch = d
            .scene
            .patch(c, 20.0, |e| {
                let x = c.CreateExpressionAnimationWithExpression(e)?;
                x.SetReferenceParameter(h!("g"), &shape)?;
                Ok(x)
            })
            .unwrap();
        let sprite = c.CreateSpriteVisual().unwrap();
        let (w, h) = (90, 50);
        sprite.SetSize(Vector2 { X: w as f32, Y: h as f32 }).unwrap();
        let stage = c.CreateContainerVisual().unwrap();
        stage.SetSize(Vector2 { X: w as f32, Y: h as f32 }).unwrap();
        stage.Children().unwrap().InsertAtTop(&sprite).unwrap();
        let mut seen = |area: Rect| {
            let flat = d.flat.as_mut().unwrap();
            flat.look(&gfx, &d.windows, &d.scene.sight, Some(area)).unwrap();
            until(&flat.next.as_ref().unwrap().0);
            assert!(!flat.look(&gfx, &d.windows, &d.scene.sight, None).unwrap());
            let picture = until(&gfx.capture(&stage, SizeInt32 { Width: w, Height: h }).unwrap());
            gfx.read(&picture, w as u32, h as u32).unwrap()
        };
        sprite.SetBrush(&patch.clear).unwrap();
        let whole = seen(rect(0.0, 0.0, size.0, size.1));
        assert!(whole.iter().any(|b| *b > 100) && whole.chunks(4).any(|p| p != &whole[..4]));
        let part = seen(tiled(glass.inset(-60.0, -60.0), size));
        let most = whole.iter().zip(&part).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(most <= Some(2), "{most:?}");
    }
    pub(crate) const SIZE: (f32, f32) = (1280.0, 720.0);
    const RED: usize = 2;
    const GREEN: usize = 1;
    const BLUE: usize = 0;

    pub(crate) fn stage() -> (windows::System::DispatcherQueueController, Rc<Gfx>) {
        use windows::Win32::System::WinRT::*;
        let _ = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        (unsafe { CreateDispatcherQueueController(options) }.unwrap(), Gfx::new().unwrap())
    }
    pub(crate) fn sheet(gfx: &Gfx, color: u32) -> SpriteVisual {
        let v = gfx.compositor.CreateSpriteVisual().unwrap();
        v.SetBrush(&gfx.compositor.CreateColorBrushWithColor(crate::glass::ui_color(rgb(color))).unwrap()).unwrap();
        v.SetSize(Vector2 { X: SIZE.0, Y: SIZE.1 }).unwrap();
        v
    }
    fn wall(gfx: &Rc<Gfx>, color: u32) -> (crate::Layer, CompositionBrush) {
        let l = gfx.layer().unwrap();
        l.paint(64.0, 36.0, 1.0, |p| p.fill(p.area(), 0.0, rgb(color))).unwrap();
        let b = l.brush().cast().unwrap();
        (l, b)
    }
    pub(crate) fn behind(d: &Desktop, v: &SpriteVisual) {
        d.windows.Children().unwrap().InsertAtTop(v).unwrap();
    }
    pub(crate) fn picture(d: &mut Desktop) {
        let flat = d.flat.as_mut().unwrap();
        flat.look(&d.gfx, &d.windows, &d.scene.sight, Some(rect(0.0, 0.0, SIZE.0, SIZE.1))).unwrap();
        until(&flat.next.as_ref().unwrap().0);
        flat.look(&d.gfx, &d.windows, &d.scene.sight, None).unwrap();
    }
    pub(crate) fn photo(gfx: &Gfx, v: &Visual) -> Vec<u8> {
        let stage = gfx.compositor.CreateContainerVisual().unwrap();
        stage.SetSize(Vector2 { X: 400.0, Y: 300.0 }).unwrap();
        stage.Children().unwrap().InsertAtTop(v).unwrap();
        let shot = until(&gfx.capture(&stage, SizeInt32 { Width: 400, Height: 300 }).unwrap());
        stage.Children().unwrap().RemoveAll().unwrap();
        gfx.read(&shot, 400, 300).unwrap()
    }
    fn pixel(gfx: &Gfx, v: &Visual, x: usize, y: usize) -> [u8; 4] {
        photo(gfx, v)[(y * 400 + x) * 4..][..4].try_into().unwrap()
    }
    fn is(px: [u8; 4], color: usize) -> bool {
        (0..3).all(|i| i == color || px[color] > px[i].saturating_add(60))
    }

    #[test]
    #[ignore = "manual compositor benchmark, includes GPU readback and queue latency"]
    fn glass_cost() {
        use crate::{Backdrop, Glass, GlassStyle, Shape};
        use smooth_shapes::color::Palette;
        let (_queue, gfx) = stage();
        let pal = Palette::liquid(true, rgb(0x0091ff), 0.3);
        let (_layer, blue) = wall(&gfx, 0x2050ee);
        for div in [3, 4, 6] {
            let mut d = Desktop::scaled(&gfx, 0, SIZE, Some(&blue), pal.solid, pal.haze, div).unwrap().live().unwrap();
            d.prepare(1., 1.);
            assert!(d.scene.pool.is_some());
            let bg = sheet(&gfx, 0xff7733);
            behind(&d, &bg);
            let mut style = GlassStyle::new(&gfx, Backdrop::Desktop(d.scene()), 1.0, 0.5).unwrap();
            style.liquid = Some(1.0);
            let group = gfx.compositor.CreateContainerVisual().unwrap();
            let mut build = vec![];
            let mut draw = vec![];
            for i in 0..16 {
                group.Children().unwrap().RemoveAll().unwrap();
                let start = Instant::now();
                let panes: Vec<_> = (0..5)
                    .map(|n| {
                        let g = Glass::new(&gfx, SIZE).unwrap();
                        let r = if n == 4 { rect(30., 8., 340., 216.) } else { rect(8. + n as f32 * 98., 234., 88., 48.) };
                        g.move_to(Shape { rect: r, radius: 22. }, None).unwrap();
                        g.style(&style, &pal).unwrap();
                        g.show().unwrap();
                        group.Children().unwrap().InsertAtTop(&g.root).unwrap();
                        g
                    })
                    .collect();
                let elapsed = start.elapsed();
                let image = group.cast().unwrap();
                let _ = photo(&gfx, &image);
                let start = Instant::now();
                bg.SetOffset(Vector3 { X: 120. + i as f32, Y: 0., Z: 0. }).unwrap();
                let pixels = photo(&gfx, &image);
                if i >= 3 {
                    build.push(elapsed);
                    draw.push(start.elapsed());
                }
                assert!(pixels[(100 * 400 + 200) * 4 + 3] > 240);
                drop(panes);
            }
            build.sort();
            draw.sort();
            println!("div={div} five panes median build {:?} capture+read {:?}, p90 {:?} {:?}", build[6], draw[6], build[11], draw[11]);
        }
    }
    #[test]
    fn live_desktop_returns_to_the_wallpaper_after_a_window_leaves() {
        use crate::{Backdrop, Glass, GlassStyle, Shape};
        use smooth_shapes::color::Palette;
        let (_queue, gfx) = stage();
        let (_a, blue) = wall(&gfx, 0x0000ff);
        let (_b, green) = wall(&gfx, 0x00ff00);
        let pal = Palette::liquid(true, rgb(0x0091ff), 0.3);
        for div in [3, 4, 5, 6] {
            let mut d = Desktop::scaled(&gfx, 0, SIZE, Some(&blue), rgb(0), pal.haze, div).unwrap().live().unwrap();
            let glass = Glass::new(&gfx, SIZE).unwrap();
            glass.move_to(Shape { rect: rect(0., 0., 390., 285.), radius: 24. }, None).unwrap();
            glass.show().unwrap();
            let check = |index| {
                let px = photo(&gfx, &glass.root.cast().unwrap());
                for (x, y) in [(200, 150), (11, 120), (52, 52)] {
                    let at = (y * 400 + x) * 4;
                    let p = px[at..at + 4].try_into().unwrap();
                    assert!(is(p, index), "div {div}, expected {index} at {x},{y} got {p:?}");
                }
            };
            for (wall, index) in [(&blue, BLUE), (&green, GREEN)] {
                d.dress(Some(wall), rgb(0), pal.haze).unwrap();
                d.prepare(1.0, 1.0);
                assert!(d.scene.pool.is_some());
                let pool = d.scene.pool.as_ref().unwrap();
                for surface in [&pool.clear, pool.soft.as_ref().unwrap()] {
                    let v = sheet(&gfx, 0);
                    v.SetBrush(&gfx.compositor.CreateSurfaceBrushWithSurface(surface).unwrap()).unwrap();
                    let p = pixel(&gfx, &v.cast().unwrap(), 200, 150);
                    assert!(p[index] >= 250 && p[3] >= 250, "blur must preserve constant colours: {p:?}");
                }
                let mut style = GlassStyle::new(&gfx, Backdrop::Desktop(d.scene()), 1., 0.5).unwrap();
                style.liquid = Some(1.);
                if div == 5 {
                    style.amount.bend = 0.;
                }
                glass.style(&style, &pal).unwrap();
                check(index);
                behind(&d, &sheet(&gfx, 0xff0000));
                check(RED);
                d.show(&[]);
                check(index);
                d.scene.sight.borrow_mut().wallpaper_only(false).unwrap();
                check(RED);
                d.windows.Children().unwrap().RemoveAll().unwrap();
                check(index);
            }
        }
    }
    #[test]
    fn shared_blur_softens_edges_and_reuses_the_wallpaper() {
        let (_queue, gfx) = stage();
        let layer = gfx.layer().unwrap();
        let bytes = (0..320 * 180).flat_map(|i| if i % 320 < 160 { [0u8, 0, 255, 255] } else { [255, 0, 0, 255] }).collect();
        let bitmap = crate::Bitmap::new(320, 180, bytes);
        layer.paint(320., 180., 1., |p| assert!(p.wallpaper(&bitmap))).unwrap();
        let wall = layer.brush().cast().unwrap();
        let mut d = Desktop::scaled(&gfx, 0, SIZE, Some(&wall), rgb(0), Haze::full(true), 4).unwrap().live().unwrap();
        d.prepare(1., 1.);
        let pool = d.scene.pool.clone().unwrap();
        d.prepare(1., 1.);
        assert!(Rc::ptr_eq(&pool, d.scene.pool.as_ref().unwrap()));
        let capture = |source: &ICompositionSurface| {
            let v = sheet(&gfx, 0);
            v.SetSize(Vector2 { X: 320., Y: 180. }).unwrap();
            v.SetBrush(&gfx.compositor.CreateSurfaceBrushWithSurface(source).unwrap()).unwrap();
            photo(&gfx, &v.cast().unwrap())
        };
        let line = |px: &[u8], x: usize| px[4 * (90 * 400 + x) + BLUE];
        let sharp = capture(&pool.clear);
        let soft = capture(pool.soft.as_ref().unwrap());
        assert_eq!((line(&sharp, 159), line(&sharp, 160)), (0, 255));
        assert!(line(&soft, 159) > 0 && line(&soft, 160) < 255);
        assert!(line(&soft, 30) < 2 && line(&soft, 300) > 250);
        let bar = rect(320., 480., 640., 240.);
        assert_eq!(d.limit(bar, false), bar);
        assert!(d.covers(bar));
        let more = rect(0., 0., 1280., 720.);
        assert!(!d.covers(more));
        assert_eq!(d.limit(more, true), more);
        assert_eq!(d.limit(bar, true), more);
        assert_eq!(d.limit(bar, false), bar);
        d.rest();
        assert!(!d.covers(bar));
    }
    #[test]
    fn islands_return_to_full_width_after_an_interrupted_entry() {
        use crate::{
            play::{Away, Carrier},
            Backdrop, Glass, GlassStyle, Shape,
        };
        use smooth_shapes::color::Palette;
        let (_queue, gfx) = stage();
        let glass = Glass::new(&gfx, SIZE).unwrap();
        glass.style(&GlassStyle::new(&gfx, Backdrop::Solid, 1., 0.).unwrap(), &Palette::plain(true, rgb(0x0091ff), 0.3)).unwrap();
        glass.move_to(Shape { rect: rect(60., 130., 280., 40.), radius: 20. }, None).unwrap();
        glass.show().unwrap();
        let carrier = Carrier::new(&gfx, &glass).unwrap();
        let away = Away { x: 100., y: 76., scale: 0.3 };
        let wait = Duration::from_millis(80);
        let spring = Some(smooth_motion::Spring::new(20., 0.7));
        carrier.stow().unwrap();
        carrier.enter(away, spring, wait, wait).unwrap();
        carrier.leave(away, spring, wait, wait).unwrap();
        assert!(carrier.tick(Instant::now()).is_none());
        carrier.enter(away, spring, wait, wait).unwrap();
        let end = carrier.tick(Instant::now()).unwrap();
        assert!(carrier.tick(end).is_none());
        let v = carrier.visual.cast().unwrap();
        // The first present commits the compositor's 1 ms correction.
        let _ = photo(&gfx, &v);
        let px = photo(&gfx, &v);
        let alpha = |x: usize, y: usize| px[(400 * y + x) * 4 + 3];
        for (x, y) in [(64, 150), (336, 150), (200, 132), (200, 168)] {
            assert!(alpha(x, y) > 230, "missing pixel at {x},{y}");
        }
        assert!(alpha(50, 150) < 20 && alpha(200, 125) < 20);
    }
    #[test]
    fn shadow_tracks_spring_corners() {
        use crate::{Backdrop, Glass, GlassStyle, Shape};
        use smooth_shapes::color::Palette;
        let (_queue, gfx) = stage();
        let pal = Palette::liquid(true, rgb(0x0091ff), 0.3);
        let glass = Glass::new(&gfx, SIZE).unwrap();
        let style = GlassStyle::new(&gfx, Backdrop::Solid, 1., 1.).unwrap();
        glass.style(&style, &pal).unwrap();
        glass.set_shadow(0., 0., 1.).unwrap();
        glass.show().unwrap();
        for radius in [22., 90., 45., 22.] {
            glass.move_to(Shape { rect: rect(60., 50., 280., 200.), radius }, None).unwrap();
            let img = photo(&gfx, &glass.root.cast().unwrap());
            let alpha = |x: usize, y: usize| img[(400 * y + x) * 4 + 3];
            assert!(alpha(200, 150) > 245);
            assert!(alpha(200, 48) > 15);
            if radius > 40. {
                assert!(alpha(61, 51) < 50, "{radius} {}", alpha(61, 51));
            }
        }
        glass.set_shadow(0., 0., 0.).unwrap();
        assert_eq!(pixel(&gfx, &glass.root.cast().unwrap(), 200, 48)[3], 0);
    }
    #[test]
    fn waiting_has_an_end() {
        let since = Instant::now();
        assert!(!tired(since, since) && !tired(since, since + PATIENCE / 2) && tired(since, since + PATIENCE));
        assert!(!tired(since + PATIENCE, since));
    }
    #[test]
    fn live_surface_follows_content_without_another_snapshot() {
        let (_queue, gfx) = stage();
        let d = Desktop::new(&gfx, 0, SIZE, None, rgb(0), Haze::full(true)).unwrap().live().unwrap();
        let kids = d.windows.Children().unwrap();
        let brush = gfx.compositor.CreateSurfaceBrush().unwrap();
        d.scene.sight.borrow().put(&brush).unwrap();
        let output = sheet(&gfx, 0);
        output.SetBrush(&brush).unwrap();
        for (color, index) in [(0xff0000, RED), (0x00ff00, GREEN)] {
            kids.RemoveAll().unwrap();
            kids.InsertAtTop(&sheet(&gfx, color)).unwrap();
            let px = pixel(&gfx, &output.cast().unwrap(), 45, 25);
            assert!(is(px, index), "{px:?}");
        }
    }
    #[test]
    fn the_windows_stay_in_the_glass_while_its_style_changes() {
        let (_queue, gfx) = stage();
        let c = &gfx.compositor;
        let (_a, blue) = wall(&gfx, 0x0000ff);
        let (_b, green) = wall(&gfx, 0x00ff00);
        let mut d = Desktop::new(&gfx, 0, SIZE, Some(&blue), rgb(0x0000ff), Haze::full(true)).unwrap();
        d.windows.Children().unwrap().InsertAtTop(&sheet(&gfx, 0xff0000)).unwrap();
        let shape = c.CreatePropertySet().unwrap();
        for (name, v) in [(h!("px"), 300.0), (h!("py"), 200.0), (h!("w"), 240.0), (h!("h"), 120.0), (h!("ax"), 0.0), (h!("ay"), 0.0)] {
            shape.InsertScalar(name, v).unwrap();
        }
        let shown = |d: &Desktop, color: usize| {
            let patch = d
                .scene()
                .patch(c, 20.0, |e| {
                    let x = c.CreateExpressionAnimationWithExpression(e)?;
                    x.SetReferenceParameter(h!("g"), &shape)?;
                    Ok(x)
                })
                .unwrap();
            let v = c.CreateSpriteVisual().unwrap();
            v.SetSize(Vector2 { X: 90.0, Y: 50.0 }).unwrap();
            v.SetBrush(&patch.clear).unwrap();
            let px = pixel(&gfx, &v.cast().unwrap(), 45, 25);
            assert!(is(px, color), "{px:?}");
        };
        shown(&d, BLUE);
        picture(&mut d);
        shown(&d, RED);
        for (wall, dark) in [(Some(&green), true), (Some(&green), false), (None, false), (Some(&blue), true)] {
            d.dress(wall, rgb(0x00ff00), Haze::full(dark)).unwrap();
            shown(&d, RED);
        }
        d.dress(Some(&green), rgb(0x00ff00), Haze::full(true)).unwrap();
        d.bare();
        shown(&d, GREEN);
    }
    #[test]
    fn glass_keeps_what_was_behind_it_until_something_better_comes() {
        use crate::{Backdrop, Glass, GlassStyle, Shape};
        use smooth_shapes::color::Palette;
        let (_queue, gfx) = stage();
        let (_a, blue) = wall(&gfx, 0x0000ff);
        let clear = |dark| Palette { tint: (rgb(0).alpha(0.0), rgb(0).alpha(0.0)), ..Palette::liquid(dark, rgb(0x0091ff), 0.5) };
        let style = |b: Backdrop, liquid: bool, fade: u64| {
            let mut s = GlassStyle::new(&gfx, b, 1.0, 0.5).unwrap();
            (s.liquid, s.fade) = (liquid.then_some(1.0), Duration::from_millis(fade));
            s
        };
        let glass = Glass::new(&gfx, (400.0, 300.0)).unwrap();
        glass.move_to(Shape { rect: rect(50.0, 50.0, 300.0, 200.0), radius: 20.0 }, None).unwrap();
        glass.show().unwrap();
        let solid = Palette { solid: rgb(0x00ff00), ..clear(true) };
        let seen = |color: usize| {
            for (x, y) in [(200, 150), (56, 150)] {
                let px = pixel(&gfx, &glass.root.cast().unwrap(), x, y);
                assert!(is(px, color), "{px:?} at {x} {y}");
            }
        };
        glass.style(&style(Backdrop::Solid, false, 0), &solid).unwrap();
        seen(GREEN);

        let mut d = Desktop::new(&gfx, 0, SIZE, Some(&blue), rgb(0), Haze::full(true)).unwrap();
        d.windows.Children().unwrap().InsertAtTop(&sheet(&gfx, 0xff0000)).unwrap();
        for _ in 0..2 {
            glass.style(&style(Backdrop::Desktop(d.scene()), true, 0), &solid).unwrap();
            seen(GREEN);
        }
        picture(&mut d);
        seen(RED);

        for dark in [false, true, true] {
            d.dress(Some(&blue), rgb(0), Haze::full(dark)).unwrap();
            glass.style(&style(Backdrop::Desktop(d.scene()), true, 400), &clear(dark)).unwrap();
            seen(RED);
        }

        glass.style(&style(Backdrop::Solid, false, 0), &solid).unwrap();
        seen(GREEN);
        let mut late = Desktop::new(&gfx, 0, SIZE, Some(&blue), rgb(0), Haze::full(true)).unwrap();
        glass.style(&style(Backdrop::Desktop(late.scene()), true, 0), &solid).unwrap();
        let now = Instant::now();
        late.wait(now);
        seen(GREEN);
        late.wait(now + PATIENCE);
        seen(BLUE);
    }
    #[test]
    #[ignore = "makes windows, though nobody can see them"]
    fn a_new_window_is_there_in_its_first_picture() {
        use windows::Win32::Foundation::{COLORREF, LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::{Dwm::*, Gdi::*};
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let make = |color: u32, class: PCWSTR| unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, hbrBackground: CreateSolidBrush(COLORREF(color)), ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!(""), WS_POPUP, 100, 100, 400, 300, None, None, None, None).unwrap();
            let on = BOOL(1);
            DwmSetWindowAttribute(h, DWMWA_CLOAK, &on as *const _ as _, 4).unwrap();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(h);
            h
        };
        let (_queue, gfx) = stage();
        let (own, red, green) = (make(0, w!("SmoothTestOwn")), make(0x0000ff, w!("SmoothTestRed")), make(0x00ff00, w!("SmoothTestGreen")));
        std::thread::sleep(Duration::from_millis(300));
        let (a, b) = ((red.0 as isize, rect(0.0, 0.0, 400.0, 300.0)), (green.0 as isize, rect(600.0, 0.0, 400.0, 300.0)));
        for _ in 0..5 {
            let mut d = Desktop::new(&gfx, own.0 as isize, SIZE, None, rgb(0), Haze::full(true)).unwrap();
            let shot = |d: &Desktop| {
                let s = d.scene.sight.borrow().picture.as_ref().map(|p| p.surface.clone()).unwrap();
                let px = gfx.read(&s, 640, 360).unwrap();
                [(100, RED), (400, GREEN)].map(|(x, color)| px[(75 * 640 + x) * 4 + color] > 200)
            };
            d.show(&[a]);
            picture(&mut d);
            assert_eq!(shot(&d), [true, false]);
            d.show(&[b, a]);
            assert_eq!(shot(&d), [true, false]);
            picture(&mut d);
            assert_eq!(shot(&d), [true, true]);
            d.show(&[a, b]);
            picture(&mut d);
            assert_eq!(shot(&d), [true, true]);

            let all = rect(0.0, 0.0, SIZE.0, SIZE.1);
            assert!(d.covers(all) && d.place().is_none());
            d.rest();
            let _ = unsafe { ShowWindow(own, SW_HIDE) };
            assert!(d.views.is_empty() && shot(&d) == [true, true] && d.place() == Some(all));
            std::thread::sleep(Duration::from_millis(100));
            let _ = unsafe { ShowWindow(own, SW_SHOWNOACTIVATE) };
            d.show(&[a]);
            assert!(!d.covers(all) && !d.blank() && shot(&d) == [true, true]);
            picture(&mut d);
            assert!(d.covers(all) && shot(&d) == [true, false]);
            d.rest();
            d.show(&[]);
            assert!(d.scene.sight.borrow().picture.is_none());
        }
        {
            let mut d = Desktop::new(&gfx, own.0 as isize, SIZE, None, rgb(0), Haze::full(true)).unwrap().live().unwrap();
            let brush = gfx.compositor.CreateSurfaceBrush().unwrap();
            d.scene.sight.borrow().put(&brush).unwrap();
            let output = sheet(&gfx, 0);
            output.SetSize(d.scene.size).unwrap();
            output.SetBrush(&brush).unwrap();
            for (source, index) in [(red, RED), (green, GREEN)] {
                d.show(&[(source.0 as isize, a.1)]);
                let px = pixel(&gfx, &output.cast().unwrap(), 70, 50);
                assert!(is(px, index), "DWM live {px:?}");
            }
        }
        {
            let (_layer, blue) = wall(&gfx, 0x0000ff);
            let mut d = Desktop::scaled(&gfx, own.0 as isize, SIZE, Some(&blue), rgb(0), Haze::full(true), 4).unwrap().live().unwrap();
            d.prepare(1., 1.);
            let output = sheet(&gfx, 0);
            output.SetSize(d.scene.size).unwrap();
            let soft = d.scene.pool.as_ref().unwrap().soft.as_ref().unwrap();
            output.SetBrush(&gfx.compositor.CreateSurfaceBrushWithSurface(soft).unwrap()).unwrap();
            let bounds = rect(0., 0., 1100., 400.);
            d.limit(bounds, false);
            for (list, colors) in [(vec![], [BLUE, BLUE]), (vec![a, b], [RED, GREEN]), (vec![b], [BLUE, GREEN]), (vec![], [BLUE, BLUE]), (vec![a], [RED, BLUE])] {
                d.show(&list);
                for (x, color) in [50, 200].into_iter().zip(colors) {
                    let px = pixel(&gfx, &output.cast().unwrap(), x, 40);
                    assert!(is(px, color), "live pool {x}, expected {color}: {px:?}");
                }
            }
        }
        for h in [own, red, green] {
            unsafe { DestroyWindow(h) }.unwrap();
        }
    }
}

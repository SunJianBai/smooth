use crate::desktop::{Inks, Patch, Scene, Seen};
use crate::effect::{source, Effect};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

const STEEP: f32 = 400.0;
const WHAT: &HSTRING = h!("what");
const BEHIND: &HSTRING = h!("behind");

pub(crate) fn masks(c: &Compositor, turns: f32) -> Result<[CompositionEffectFactory; 2]> {
    let mask = |steep: f32| c.CreateEffectFactory(&Effect::within(source(WHAT)?, Effect::brighter(source(BEHIND)?, turns, steep).cast()?));
    Ok([mask(STEEP)?, mask(-STEEP)?])
}

pub(crate) struct Ink {
    pub bright: LayerVisual,
    pub dark: LayerVisual,
    _seen: Option<Seen>,
}

impl Ink {
    pub fn new(c: &Compositor, (scene, inks): (&Scene, &Inks), more: f32, [bright, dark]: [&ContainerVisual; 2], shape: impl Fn(&HSTRING) -> Result<ExpressionAnimation>) -> Result<Ink> {
        let Patch { clear, origin: [x, y], size: [w, h], seen, shrink, .. } = scene.even(c, inks, more, &shape)?;
        let size = shape(&HSTRING::from(format!("Vector2({w}, {h})")))?;
        let sheet = c.CreateSpriteVisual()?;
        sheet.SetBrush(&clear)?;
        sheet.StartAnimation(h!("Size"), &size)?;
        let even = c.CreateVisualSurface()?;
        even.SetSourceVisual(&sheet)?;
        even.StartAnimation(h!("SourceSize"), &size)?;
        let behind = c.CreateSurfaceBrushWithSurface(&even)?;
        crate::gfx::lay(&behind)?;
        behind.SetScale(Vector2 { X: shrink, Y: shrink })?;
        let (left, top) = (format!("(g.px - g.w * g.ax - {more})"), format!("(g.py - g.h * g.ay - {more})"));
        behind.StartAnimation(h!("Offset"), &shape(&HSTRING::from(format!("Vector2({shrink} * {x} - {left}, {shrink} * {y} - {top})")))?)?;

        let part = |held: &ContainerVisual, mask: &CompositionEffectFactory| -> Result<LayerVisual> {
            let brush = mask.CreateBrush()?;
            brush.SetSourceParameter(BEHIND, &behind)?;
            let (layer, back) = (c.CreateLayerVisual()?, c.CreateContainerVisual()?);
            layer.SetEffect(&brush)?;
            layer.StartAnimation(h!("Offset"), &shape(&HSTRING::from(format!("Vector3({left}, {top}, 0)")))?)?;
            layer.StartAnimation(h!("Size"), &shape(&HSTRING::from(format!("Vector2(g.w + {0}, g.h + {0})", more * 2.0)))?)?;
            back.StartAnimation(h!("Offset"), &shape(&HSTRING::from(format!("Vector3(-{left}, -{top}, 0)")))?)?;
            back.Children()?.InsertAtTop(held)?;
            layer.Children()?.InsertAtTop(&back)?;
            Ok(layer)
        };
        Ok(Ink { bright: part(bright, &inks.bright)?, dark: part(dark, &inks.dark)?, _seen: seen })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{tests::*, Desktop};
    use smooth_shapes::color::{rgb, Palette};
    use windows_numerics::Vector3;

    #[test]
    fn each_spot_shows_the_ink_that_can_be_read_there() {
        let (_queue, gfx) = stage();
        let c = &gfx.compositor;
        let mut d = Desktop::new(&gfx, 0, SIZE, None, rgb(0), Palette::liquid(false, rgb(0x0091ff), 0.0).haze).unwrap();
        behind(&d, &sheet(&gfx, 0xffffff));
        let night = sheet(&gfx, 0x101010);
        night.SetOffset(Vector3 { X: 500.0, Y: 0.0, Z: 0.0 }).unwrap();
        behind(&d, &night);
        picture(&mut d);
        let shape = c.CreatePropertySet().unwrap();
        for (name, v) in [(h!("px"), 500.0), (h!("py"), 200.0), (h!("w"), 400.0), (h!("h"), 300.0), (h!("ax"), 0.5), (h!("ay"), 0.0)] {
            shape.InsertScalar(name, v).unwrap();
        }
        let expr = |e: &HSTRING| {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &shape)?;
            Ok(x)
        };
        let held = |color: u32| {
            let v = c.CreateContainerVisual().unwrap();
            v.Children().unwrap().InsertAtTop(&sheet(&gfx, color)).unwrap();
            v
        };
        let scene = d.scene();
        let ink = Ink::new(c, (&scene, scene.inks().unwrap()), 0.0, [&held(0xff0000), &held(0x00ff00)], expr).unwrap();
        let all = c.CreateContainerVisual().unwrap();
        all.SetOffset(Vector3 { X: -300.0, Y: -200.0, Z: 0.0 }).unwrap();
        for v in [&ink.bright, &ink.dark] {
            all.Children().unwrap().InsertAtTop(v).unwrap();
        }
        let px = photo(&gfx, &all.cast().unwrap());
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * 400 + x) * 4..][..4]).unwrap();
        println!("{:?}", (0..400).step_by(20).map(|x| at(x, 150)).collect::<Vec<_>>());
        for y in [5, 150, 294] {
            for x in [4, 100, 180] {
                assert_eq!(at(x, y), [0, 0, 255, 255], "{x} {y}");
            }
            for x in [220, 300, 395] {
                assert_eq!(at(x, y), [0, 255, 0, 255], "{x} {y}");
            }
        }
    }

    #[test]
    fn a_glass_changes_between_one_ink_and_two() {
        use crate::{Backdrop, Glass, GlassStyle, Shape};
        let (_queue, gfx) = stage();
        for reach in [0.0, 40.0] {
            let glass = Glass::new(&gfx, SIZE).unwrap();
            glass.reach(reach);
            glass.move_to(Shape { rect: smooth_shapes::rect(50.0, 50.0, 300.0, 200.0), radius: 20.0 }, None).unwrap();
            for (dark, strength) in [(false, 0.0), (false, 0.1), (false, 0.5), (true, 0.0), (true, 0.5), (true, 0.0), (false, 0.0)] {
                let p = Palette::liquid(dark, rgb(0x0091ff), strength);
                let d = Desktop::new(&gfx, 0, SIZE, None, p.solid, p.haze).unwrap();
                let mut style = GlassStyle::new(&gfx, Backdrop::Desktop(d.scene()), 1.0, 0.5).unwrap();
                style.liquid = Some(1.0);
                glass.style(&style, &p).unwrap();
                for held in [&glass.own.content, &glass.own.above] {
                    assert!(held.Parent().is_ok(), "{reach} {dark} {strength}");
                }
                assert_eq!(glass.other.content.Parent().is_ok(), strength < 0.3);
                assert_eq!(glass.other.above.Parent().is_ok(), strength < 0.3 && reach > 0.0);
            }
            glass.style(&GlassStyle::new(&gfx, Backdrop::Solid, 1.0, 0.5).unwrap(), &Palette::plain(true, rgb(0x0091ff), 0.5)).unwrap();
            assert!(glass.own.content.Parent().is_ok() && glass.own.above.Parent().is_ok() && glass.other.content.Parent().is_err());
        }
    }
}

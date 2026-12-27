//! Real glass over web pages.
//!
//! Pages and a pane of blur stand in a composition tree of Auren's own, under the window's. Windows
//! blurs what lies behind the pane as it puts the screen together, so a page goes on playing behind
//! it, and no picture of a page is ever taken or read.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use auren_ui::Glass;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::UI::Composition::Core::CompositorController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor,
    ContainerVisual, RectangleClip, SpriteVisual,
};
use windows::Win32::Foundation::{E_INVALIDARG, HWND};
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1ColorMatrix, CLSID_D2D1GaussianBlur};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, Result, h, implement};
use windows_numerics::{Vector2, Vector3};

/// How far the blur reaches, in pixels at 100%, and how rich what is behind stays: usually, and at its best.
const PLAIN: (f32, f32) = (14.0, 1.0);
const RICH: (f32, f32) = (26.0, 1.22);

/// The composition tree under the window's own.
pub struct Scene {
    controller: CompositorController,
    compositor: Compositor,
    /// Holds the tree to the window.
    _target: DesktopWindowTarget,
    /// Windows wants one on any thread that composes. Kept for as long as the tree.
    _queue: Option<windows::System::DispatcherQueueController>,
    root: ContainerVisual,
    pane: SpriteVisual,
    /// Not a geometry: Windows leaves the corners square while a visual cut by one of those moves.
    outline: RectangleClip,
    /// For light and dark surfaces, made when first wanted.
    brushes: RefCell<[Option<CompositionBrush>; 4]>,
    scale: f32,
    shown: Cell<Option<Glass>>,
    asked: Cell<Option<Glass>>,
    changed: Rc<Cell<bool>>,
}

/// Where a page is, and the rounded shape that cuts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: [f32; 4],
    pub clip: Option<([f32; 4], f32)>,
    pub opacity: f32,
}

/// The visual a page draws into.
pub struct Sheet {
    pub visual: ContainerVisual,
    outline: CompositionRoundedRectangleGeometry,
    shape: Cell<Option<Shape>>,
    /// Moved to lie over the other pages.
    above: Cell<bool>,
    changed: Rc<Cell<bool>>,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        if let Ok(children) = self.visual.Parent().and_then(|parent| parent.Children()) {
            children.Remove(&self.visual).ok();
        }
        self.changed.set(true);
    }
}

impl Scene {
    pub fn new(window: HWND, scale: f32) -> Result<Self> {
        let queue = match windows::System::DispatcherQueue::GetForCurrentThread() {
            Ok(_) => None,
            Err(_) => {
                let options = DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                };
                // SAFETY: plain options, read before the call returns.
                Some(unsafe { CreateDispatcherQueueController(options)? })
            }
        };
        // It commits when told to, right after the window's own frame, so the two move together.
        let controller = CompositorController::new()?;
        let compositor = controller.Compositor()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: `window` is a live window of this thread. Its topmost tree is Rune's.
        let target = unsafe { interop.CreateDesktopWindowTarget(window, false)? };
        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let pane = compositor.CreateSpriteVisual()?;
        let outline = compositor.CreateRectangleClip()?;
        pane.SetClip(&outline)?;
        pane.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&pane)?;
        let scene = Self {
            controller,
            compositor,
            _target: target,
            _queue: queue,
            root,
            pane,
            outline,
            brushes: RefCell::default(),
            scale,
            shown: Cell::new(None),
            asked: Cell::new(None),
            changed: Rc::new(Cell::new(true)),
        };
        // Whether this PC can do it is better known now than when a sidebar is on its way.
        scene.brush(true, true)?;
        Ok(scene)
    }

    fn brush(&self, dark: bool, rich: bool) -> Result<CompositionBrush> {
        let place = usize::from(dark) + 2 * usize::from(rich);
        if let Some(brush) = &self.brushes.borrow()[place] {
            return Ok(brush.clone());
        }
        let (reach, colour) = if rich { RICH } else { PLAIN };
        let brush = self.frost(dark, reach * self.scale, colour)?;
        self.brushes.borrow_mut()[place] = Some(brush.clone());
        Ok(brush)
    }

    /// A brush that blurs what is behind it and draws it towards the surface's own tone, so that
    /// words on it can be read over a white page as well as a black one.
    fn frost(&self, dark: bool, reach: f32, rich: f32) -> Result<CompositionBrush> {
        let behind: IGraphicsEffectSource = CompositionEffectSourceParameter::Create(h!("behind"))?.cast()?;
        let blur: IGraphicsEffect = Effect {
            id: CLSID_D2D1GaussianBlur,
            values: vec![Value::Real(reach), Value::Whole(1), Value::Whole(1)],
            source: behind,
        }
        .into();
        // Squeezed into the darker or lighter part of the range. Dark glass is lifted off black a little,
        // more in blue than in red, or it turns to mud over warm pages.
        let squeeze = if dark { 0.40 } else { 0.46 };
        let lift = if dark { [0.030, 0.036, 0.046] } else { [1.0 - squeeze; 3] };
        let [r, g, b] = [0.2126, 0.7152, 0.0722].map(|luma: f32| luma * (1.0 - rich) * squeeze);
        let own = rich * squeeze;
        #[rustfmt::skip]
        let matrix = vec![
            r + own, r,       r,       0.0,
            g,       g + own, g,       0.0,
            b,       b,       b + own, 0.0,
            0.0,     0.0,     0.0,     1.0,
            lift[0], lift[1], lift[2], 0.0,
        ];
        let toned: IGraphicsEffect = Effect {
            id: CLSID_D2D1ColorMatrix,
            values: vec![Value::Matrix(matrix), Value::Whole(1), Value::Yes],
            source: blur.cast()?,
        }
        .into();
        let factory = self.compositor.CreateEffectFactory(&toned)?;
        factory.ExtendedError()?.ok()?;
        let brush = factory.CreateBrush()?;
        brush.SetSourceParameter(h!("behind"), &self.compositor.CreateBackdropBrush()?)?;
        brush.cast()
    }

    /// Somewhere for a page to draw. Out of sight until it is given a place.
    pub fn sheet(&self) -> Result<Sheet> {
        let visual = self.compositor.CreateContainerVisual()?;
        let outline = self.compositor.CreateRoundedRectangleGeometry()?;
        visual.SetClip(&self.compositor.CreateGeometricClipWithGeometry(&outline)?)?;
        visual.SetIsVisible(false)?;
        self.root.Children()?.InsertAtBottom(&visual)?;
        Ok(Sheet { visual, outline, shape: Cell::new(None), above: Cell::new(false), changed: self.changed.clone() })
    }

    /// Puts a page over the others, though still under the pane.
    pub fn raise(&self, sheet: &Sheet) {
        if sheet.above.replace(true) {
            return;
        }
        let apply = || -> Result<()> {
            let children = self.root.Children()?;
            children.Remove(&sheet.visual)?;
            children.InsertBelow(&sheet.visual, &self.pane)
        };
        apply().ok();
        self.changed.set(true);
    }

    pub fn place(&self, sheet: &Sheet, shape: Option<Shape>) {
        let before = sheet.shape.replace(shape);
        if before == shape {
            return;
        }
        self.changed.set(true);
        let apply = || -> Result<()> {
            let Some(Shape { rect: [x, y, w, h], clip, opacity }) = shape else {
                return sheet.visual.SetIsVisible(false);
            };
            sheet.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            sheet.visual.SetSize(Vector2 { X: w, Y: h })?;
            sheet.visual.SetOpacity(opacity)?;
            let ([cx, cy, cw, ch], radius) = clip.unwrap_or(([x, y, w, h], 0.0));
            sheet.outline.SetOffset(Vector2 { X: cx - x, Y: cy - y })?;
            sheet.outline.SetSize(Vector2 { X: cw, Y: ch })?;
            sheet.outline.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
            sheet.visual.SetIsVisible(true)
        };
        apply().ok();
    }

    /// Puts the pane somewhere, or away. Away, it costs nothing.
    ///
    /// The window's own frame takes one turn longer to reach the screen than this does. While the
    /// pane grows into view it is therefore given its last place, so that it never shows ahead of
    /// what lies on it. Going, it may as well be early.
    pub fn glass(&self, glass: Option<Glass>) {
        let last = self.asked.replace(glass);
        let glass = match (last, glass) {
            (Some(last), Some(now)) if now.rect[0] > last.rect[0] + 1.0 => {
                Some(Glass { dark: now.dark, rich: now.rich, ..last })
            }
            (None, Some(_)) => None,
            _ => glass,
        };
        let before = self.shown.replace(glass);
        if before == glass {
            return;
        }
        self.changed.set(true);
        let apply = || -> Result<()> {
            let Some(glass) = glass else { return self.pane.SetIsVisible(false) };
            let [x, y, w, h] = glass.rect;
            if before.is_none_or(|b| (b.dark, b.rich) != (glass.dark, glass.rich)) {
                self.pane.SetBrush(&self.brush(glass.dark, glass.rich)?)?;
            }
            self.pane.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            self.pane.SetSize(Vector2 { X: w, Y: h })?;
            self.outline.SetRight(w)?;
            self.outline.SetBottom(h)?;
            let round = Vector2 { X: glass.radius, Y: glass.radius };
            self.outline.SetTopLeftRadius(round)?;
            self.outline.SetTopRightRadius(round)?;
            self.outline.SetBottomLeftRadius(round)?;
            self.outline.SetBottomRightRadius(round)?;
            self.pane.SetIsVisible(true)
        };
        apply().ok();
    }

    /// Shows what has changed since last time, if anything has.
    pub fn commit(&self) {
        if self.changed.take() {
            self.controller.Commit().ok();
        }
    }
}

enum Value {
    Real(f32),
    Whole(u32),
    Yes,
    Matrix(Vec<f32>),
}

/// One of Direct2D's effects, described the way the compositor asks for it.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    /// In the order Direct2D numbers them.
    values: Vec<Value>,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }

    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }

    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        // Only animated properties need names.
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match self.values.get(index as usize).ok_or(E_INVALIDARG)? {
            Value::Real(value) => PropertyValue::CreateSingle(*value),
            Value::Whole(value) => PropertyValue::CreateUInt32(*value),
            Value::Yes => PropertyValue::CreateBoolean(true),
            Value::Matrix(values) => PropertyValue::CreateSingleArray(values),
        }?
        .cast()
    }

    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

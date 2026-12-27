//! The window: `view::Setup` laid out and painted, driven by mouse and keyboard. A small part of Mochi Tune's
//! (tools/tune/kit.rs in Mochi Shell's repository), which is private there.

use std::cell::RefCell;
use std::rc::Rc;

use mochi_core::command::{Action, Invocation};
use mochi_core::geometry::Rect;
use mochi_glaze::{Palette, Rgba, Scheme, Theme};
use mochi_ui::{DrawOp, Font, HitTarget, Laid, RectF, controls, glyph, layout};
use mochi_windows::composition::{Compositor, Fill, Layer, Panel};
use mochi_windows::paint::{Painter, Surface};
use mochi_windows::window::{
    self, CAPTION_BUTTON, CAPTION_HEIGHT, CaptionButton, Modifiers, MouseButton, Window, WindowEvent, WindowKind,
    WindowSpec,
};
use mochi_windows::{colours, monitors, system};

use crate::view::Setup;

/// The window's size, DIPs.
pub const WIDTH: f32 = 500.0;
pub const HEIGHT: f32 = 560.0;
/// Between its edge and what is in it; at the top there are the window's buttons.
pub const PAD: f32 = 24.0;
pub const TOP: f32 = CAPTION_HEIGHT + 4.0;
/// Windows' own colour for a Close button under the pointer.
const CLOSE_HOVER: Rgba = Rgba::rgb(196, 43, 28);

const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_P: u16 = 0x50;

struct Shown {
    setup: Setup,
    theme: Theme,
    window: Window,
    surface: Surface,
    panel: Panel,
    /// Holds the panel and surface on the window.
    _layer: Layer,
    painter: Painter,
    /// Kept for the painter and layer, which draw through it; dropped last.
    _compositor: Compositor,
    laid: Laid,
    focus: Option<usize>,
    hover: Option<usize>,
    /// The window button under the pointer.
    caption: Option<CaptionButton>,
    /// The control the left button went down on.
    press: Option<usize>,
}

/// Shows `setup` until its window is closed.
pub fn run(mut setup: Setup) -> mochi_windows::Result<()> {
    let compositor = Compositor::for_current_thread()?;
    let painter = Painter::new(&compositor)?;
    let slot: Rc<RefCell<Option<Shown>>> = Rc::default();
    let handler = slot.clone();
    let spec = WindowSpec { title: "Install Mochi", kind: WindowKind::App, rect: centred() };
    let window = Window::create(&spec, move |window, event| {
        let Ok(mut slot) = handler.try_borrow_mut() else {
            // Busy further up this thread's stack: try again from the queue.
            if event == WindowEvent::Wake {
                window.waker().wake();
            }
            return;
        };
        let Some(shown) = slot.as_mut() else { return };
        if !shown.event(event) {
            // The handler does not hear the WM_DESTROY its own `destroy` sends, so it ends the loop itself.
            window.destroy();
            window::quit();
        }
    })?;
    window.set_min_size(WIDTH, HEIGHT);
    setup.started(window.waker());
    let scheme = if colours::dark_mode() { Scheme::Dark } else { Scheme::Light };
    window.set_dark_caption(scheme == Scheme::Dark);
    let theme = Theme {
        palette: Palette::new(scheme, colours::accent()),
        motion: system::animations_enabled(),
        ..Theme::default()
    };
    let layer = Layer::attach(&compositor, &window)?;
    let panel = layer.add_panel(0.0, 0.0, 1.0, 1.0, 0.0, Fill::Solid(theme.palette.surface.with_alpha(255)))?;
    let surface = painter.surface(1, 1)?;
    layer.add_surface(&surface, 0.0, 0.0)?;
    let mut shown = Shown {
        setup,
        theme,
        window,
        surface,
        panel,
        _layer: layer,
        painter,
        _compositor: compositor,
        laid: Laid::default(),
        focus: None,
        hover: None,
        caption: None,
        press: None,
    };
    // What was found before the window could hear of it.
    shown.setup.woke();
    shown.refresh();
    *slot.borrow_mut() = Some(shown);
    window.activate();
    window::run_message_loop();
    drop(slot.borrow_mut().take());
    Ok(())
}

/// The middle of the screen with the pointer.
fn centred() -> Rect {
    let Some(screen) = monitors::at_cursor() else { return Rect::new(100, 100, WIDTH as i32, HEIGHT as i32) };
    let (w, h) = ((WIDTH * screen.scale()).round() as i32, (HEIGHT * screen.scale()).round() as i32);
    let work = screen.work;
    Rect::new(work.x + ((work.width - w) / 2).max(0), work.y + ((work.height - h) / 2).max(0), w, h)
}

/// The window's buttons at the right end of a strip `width` wide.
fn caption(width: f32, maximised: bool, hover: Option<CaptionButton>, theme: &Theme) -> Vec<DrawOp> {
    let mut ops = Vec::new();
    let left = width - CAPTION_BUTTON * CaptionButton::ALL.len() as f32;
    for (i, button) in CaptionButton::ALL.into_iter().enumerate() {
        let rect = RectF::new(left + i as f32 * CAPTION_BUTTON, 0.0, CAPTION_BUTTON, CAPTION_HEIGHT);
        let mut colour = theme.palette.text;
        if hover == Some(button) {
            let mut fill = theme.palette.raised.with_alpha(28);
            if button == CaptionButton::Close {
                (fill, colour) = (CLOSE_HOVER, Rgba::rgb(255, 255, 255));
            }
            ops.push(DrawOp::Fill { rect, radius: 0.0, colour: fill });
        }
        let icon = match button {
            CaptionButton::Minimise => glyph::MINIMISE,
            CaptionButton::Maximise if maximised => glyph::RESTORE,
            CaptionButton::Maximise => glyph::MAXIMISE,
            CaptionButton::Close => glyph::CLOSE,
        };
        let font = Font { family: theme.icon_font.clone(), size: 10.0, bold: false };
        ops.push(DrawOp::Text { rect, text: icon.into(), font, colour, centre: true });
    }
    ops
}

impl Shown {
    fn scale(&self) -> f32 {
        self.window.dpi() as f32 / 96.0
    }

    fn refresh(&mut self) {
        let width = self.window.client_size().0 as f32 / self.scale() - 2.0 * PAD;
        let laid = layout(&self.setup.node(), width.max(0.0), &self.theme, self.painter.measurer());
        self.focus = controls::remap_focus(&self.laid, &laid, self.focus);
        self.press = controls::remap_focus(&self.laid, &laid, self.press);
        self.hover = controls::remap_focus(&self.laid, &laid, self.hover);
        self.laid = laid;
        self.paint();
    }

    fn paint(&mut self) {
        // A failed paint leaves the last frame; the next change tries again.
        let _ = self.try_paint();
    }

    fn try_paint(&mut self) -> mochi_windows::Result<()> {
        let scale = self.scale();
        let (w, h) = self.window.client_size();
        let size = (w.max(1) as u32, h.max(1) as u32);
        if self.surface.size() != size {
            self.surface.resize(size.0, size.1)?;
            self.panel.set_rect(0.0, 0.0, size.0 as f32, size.1 as f32)?;
        }
        let radius = (self.theme.radius * 0.6).round();
        let mut ops = controls::draw(&self.laid, self.hover, self.focus, (PAD, TOP), radius, &self.theme);
        ops.extend(caption(w as f32 / scale, self.window.is_maximised(), self.caption, &self.theme));
        self.painter.draw(&self.surface, &ops, scale)
    }

    fn hit_at(&self, x: i32, y: i32) -> Option<usize> {
        let scale = self.scale();
        self.laid.hit_at(x as f32 / scale - PAD, y as f32 / scale - TOP).map(|(index, _)| index)
    }

    /// Presses control `index`; false when the window is to close.
    fn press(&mut self, index: usize) -> bool {
        self.focus = Some(index);
        let Some(HitTarget::Action(Action::Command(invocation))) = self.laid.hits.get(index).map(|hit| &hit.target)
        else {
            return true;
        };
        let stays = self.setup.act(invocation);
        self.refresh();
        stays
    }

    /// Answers `event`; false when the window is to close.
    fn event(&mut self, event: WindowEvent) -> bool {
        match event {
            WindowEvent::Caption(button) => {
                self.caption = button;
                self.paint();
            }
            WindowEvent::MouseDown { button: MouseButton::Left, x, y, .. } => self.press = self.hit_at(x, y),
            WindowEvent::MouseMove { x, y } => {
                let hover = self.hit_at(x, y);
                if hover != self.hover {
                    self.hover = hover;
                    self.paint();
                }
            }
            WindowEvent::MouseLeave => {
                self.press = None;
                if self.hover.take().is_some() {
                    self.paint();
                }
            }
            WindowEvent::Click { button: MouseButton::Left, x, y } => {
                if let (Some(down), Some(up)) = (self.press.take(), self.hit_at(x, y))
                    && down == up
                {
                    return self.press(up);
                }
            }
            WindowEvent::Key { vk, modifiers } => return self.key(vk, modifiers),
            WindowEvent::Wake => {
                self.setup.woke();
                self.refresh();
            }
            WindowEvent::DpiChanged { suggested, .. } => {
                let _ = self.window.set_rect(suggested);
                self.refresh();
            }
            WindowEvent::Resized => self.refresh(),
            // A setup that runs is let finish.
            WindowEvent::CloseRequested => return self.setup.is_working(),
            _ => {}
        }
        true
    }

    fn key(&mut self, vk: u16, modifiers: Modifiers) -> bool {
        let step = match vk {
            // Named nowhere in the window: previews are for those who were told of them.
            VK_P if modifiers.ctrl && modifiers.shift => {
                let stays = self.setup.act(&Invocation::new("preview"));
                self.refresh();
                return stays;
            }
            VK_ESCAPE => return self.setup.is_working(),
            VK_RETURN | VK_SPACE => return self.focus.is_none_or(|index| self.press(index)),
            VK_TAB if modifiers.shift => -1,
            VK_UP | VK_LEFT => -1,
            VK_TAB | VK_DOWN | VK_RIGHT => 1,
            _ => return true,
        };
        self.focus = controls::step_focus(self.focus, step, self.laid.hits.len());
        self.paint();
        true
    }
}

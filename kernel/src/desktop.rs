//! Small framebuffer desktop driven by decoded PS/2 events.
//!
//! This early shell deliberately exposes only applications that have working
//! in-memory behavior. It does not claim USB HID, persistent files, or a clock.

use crate::graphics::Framebuffer;
use crate::input::InputEvent;

const TASKBAR_HEIGHT: usize = 44;
const MAX_WINDOWS: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum App {
    SystemInfo,
    Settings,
    Terminal,
}

#[derive(Clone, Copy)]
struct Window {
    app: App,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    z: u8,
    open: bool,
}

impl Window {
    const EMPTY: Self = Self {
        app: App::SystemInfo,
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        z: 0,
        open: false,
    };
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct DesktopSnapshot {
    pub(super) start_menu_open: bool,
    pub(super) open_windows: usize,
    pub(super) terminal_len: usize,
    pub(super) cursor: (usize, usize),
    pub(super) top_window_position: Option<(usize, usize)>,
}

pub(super) struct Desktop {
    width: usize,
    height: usize,
    cursor_x: usize,
    cursor_y: usize,
    buttons: u8,
    menu_open: bool,
    windows: [Window; MAX_WINDOWS],
    dragging: Option<usize>,
    drag_offset_x: usize,
    drag_offset_y: usize,
    terminal_focused: bool,
    terminal_buffer: [u8; 64],
    terminal_len: usize,
}

impl Desktop {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cursor_x: width / 2,
            cursor_y: height / 2,
            buttons: 0,
            menu_open: false,
            windows: [Window::EMPTY; MAX_WINDOWS],
            dragging: None,
            drag_offset_x: 0,
            drag_offset_y: 0,
            terminal_focused: false,
            terminal_buffer: [0; 64],
            terminal_len: 0,
        }
    }

    pub(super) fn draw(&self, framebuffer: &mut Framebuffer) {
        let (width, height) = framebuffer.dimensions();
        framebuffer.clear(0x151d28);
        framebuffer.fill_rect(0, 0, width, 34, 0x182231);
        framebuffer.fill_rect(0, 0, 5, height, 0x7595f5);
        framebuffer.draw_text(22, 12, "YVANO OS", 0xe8eef8, 1);
        framebuffer.draw_text(width.saturating_sub(178), 13, "EARLY DESKTOP", 0x9aacc5, 1);

        self.draw_desktop_icon(framebuffer, 30, 72, "SYSTEM INFO", 0x7595f5);
        self.draw_desktop_icon(framebuffer, 30, 142, "SETTINGS", 0x4f789e);

        let mut drawn = [false; MAX_WINDOWS];
        for _ in 0..MAX_WINDOWS {
            let next = self
                .windows
                .iter()
                .enumerate()
                .filter(|(index, window)| window.open && !drawn[*index])
                .min_by_key(|(_, window)| window.z)
                .map(|(index, _)| index);
            if let Some(index) = next {
                self.draw_window(framebuffer, &self.windows[index]);
                drawn[index] = true;
            }
        }

        self.draw_taskbar(framebuffer);
        if self.menu_open {
            self.draw_start_menu(framebuffer);
        }
        self.draw_cursor(framebuffer);
    }

    fn draw_desktop_icon(
        &self,
        framebuffer: &mut Framebuffer,
        x: usize,
        y: usize,
        label: &str,
        color: u32,
    ) {
        framebuffer.fill_rect(x + 8, y, 30, 28, color);
        framebuffer.fill_rect(x + 14, y + 6, 18, 16, 0xe8eef8);
        framebuffer.draw_text(x, y + 36, label, 0xd5deeb, 1);
    }

    fn draw_taskbar(&self, framebuffer: &mut Framebuffer) {
        let y = self.height.saturating_sub(TASKBAR_HEIGHT);
        framebuffer.fill_rect(0, y, self.width, TASKBAR_HEIGHT, 0x1a2431);
        framebuffer.fill_rect(0, y, self.width, 1, 0x344357);
        framebuffer.fill_rect(14, y + 8, 30, 28, 0x7595f5);
        framebuffer.fill_rect(20, y + 14, 18, 16, 0xe8eef8);
        framebuffer.draw_text(56, y + 18, "START", 0xe8eef8, 1);
        framebuffer.draw_text(
            self.width.saturating_sub(150),
            y + 18,
            "PS/2 INPUT",
            0x9aacc5,
            1,
        );
    }

    fn draw_start_menu(&self, framebuffer: &mut Framebuffer) {
        let menu_y = self.height.saturating_sub(TASKBAR_HEIGHT + 158);
        framebuffer.fill_rect(12, menu_y + 4, 236, 154, 0x0d131c);
        framebuffer.fill_rect(10, menu_y, 236, 154, 0x202c3b);
        framebuffer.fill_rect(10, menu_y, 3, 154, 0x7595f5);
        framebuffer.draw_text(28, menu_y + 15, "YVANO", 0xe8eef8, 2);
        framebuffer.draw_text(28, menu_y + 43, "APPLICATIONS", 0x91a6c4, 1);
        framebuffer.fill_rect(22, menu_y + 62, 210, 1, 0x3b4b60);
        framebuffer.draw_text(30, menu_y + 76, "SYSTEM INFO", 0xe0e8f4, 1);
        framebuffer.draw_text(30, menu_y + 99, "SETTINGS", 0xe0e8f4, 1);
        framebuffer.draw_text(30, menu_y + 122, "TERMINAL", 0xe0e8f4, 1);
    }

    fn draw_window(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let w = window.width;
        let h = window.height;
        framebuffer.fill_rect(x + 5, y + 6, w, h, 0x0c1118);
        framebuffer.fill_rect(x, y, w, h, 0x222e3e);
        framebuffer.fill_rect(x, y, w, 32, 0x2a3a4e);
        framebuffer.fill_rect(x, y, w, 2, 0x7595f5);
        framebuffer.draw_text(x + 14, y + 13, window_title(window.app), 0xf0f4fa, 1);
        framebuffer.fill_rect(x + w.saturating_sub(28), y + 8, 18, 16, 0x8d5360);
        framebuffer.draw_text(x + w.saturating_sub(23), y + 13, "X", 0xffffff, 1);

        match window.app {
            App::SystemInfo => {
                framebuffer.draw_text(x + 18, y + 54, "YVANO OS 0.2.0", 0xe8eef8, 2);
                framebuffer.draw_text(x + 18, y + 91, "KERNEL: RUST NO_STD", 0xb4c2d5, 1);
                framebuffer.draw_text(x + 18, y + 113, "DISPLAY: UEFI GOP", 0xb4c2d5, 1);
                framebuffer.draw_text(x + 18, y + 135, "INPUT: PS/2 POLLING", 0xb4c2d5, 1);
                framebuffer.draw_text(x + 18, y + 157, "USB HID: NOT YET", 0xd6ad80, 1);
                framebuffer.draw_text(x + 18, y + 179, "FILESYSTEM: NOT YET", 0xd6ad80, 1);
            }
            App::Settings => {
                framebuffer.draw_text(x + 18, y + 56, "DISPLAY", 0x91a6c4, 1);
                framebuffer.draw_text(x + 18, y + 78, "UEFI GOP FRAMEBUFFER", 0xe8eef8, 1);
                framebuffer.draw_text(x + 18, y + 112, "INPUT", 0x91a6c4, 1);
                framebuffer.draw_text(x + 18, y + 134, "LEGACY PS/2 POLLING", 0xe8eef8, 1);
                framebuffer.draw_text(x + 18, y + 168, "THEME: GRAPHITE BLUE", 0xe8eef8, 1);
            }
            App::Terminal => {
                framebuffer.draw_text(x + 18, y + 54, "KERNEL INPUT CONSOLE", 0x91a6c4, 1);
                framebuffer.draw_text(x + 18, y + 83, "TYPE WITH THE KEYBOARD", 0xb4c2d5, 1);
                framebuffer.fill_rect(x + 16, y + 105, w.saturating_sub(32), 34, 0x111923);
                framebuffer.draw_text(x + 24, y + 119, ">", 0x7595f5, 1);
                let text =
                    core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
                framebuffer.draw_text(x + 38, y + 119, text, 0xe8eef8, 1);
                framebuffer.draw_text(x + 18, y + 158, "ENTER CLEARS THE LINE", 0x91a6c4, 1);
                if self.terminal_focused {
                    framebuffer.fill_rect(x + 18, y + 190, 100, 2, 0x7595f5);
                }
            }
        }
    }

    fn draw_cursor(&self, framebuffer: &mut Framebuffer) {
        let x = self.cursor_x;
        let y = self.cursor_y;
        for row in 0..14 {
            framebuffer.fill_rect(x, y + row, 1 + row / 2, 1, 0xf4f7fc);
        }
        framebuffer.fill_rect(x + 3, y + 8, 4, 7, 0x7595f5);
    }

    pub(super) fn snapshot(&self) -> DesktopSnapshot {
        let open_windows = self.windows.iter().filter(|window| window.open).count();
        let top_window_position = self
            .windows
            .iter()
            .filter(|window| window.open)
            .max_by_key(|window| window.z)
            .map(|window| (window.x, window.y));

        DesktopSnapshot {
            start_menu_open: self.menu_open,
            open_windows,
            terminal_len: self.terminal_len,
            cursor: (self.cursor_x, self.cursor_y),
            top_window_position,
        }
    }

    pub(super) fn handle_event(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::MouseMove { dx, dy } => {
                let old_x = self.cursor_x;
                let old_y = self.cursor_y;
                self.cursor_x = clamp_add(self.cursor_x, dx, self.width.saturating_sub(1));
                self.cursor_y = clamp_add(self.cursor_y, -dy, self.height.saturating_sub(1));
                if let Some(index) = self.dragging {
                    let window = &mut self.windows[index];
                    window.x = self
                        .cursor_x
                        .saturating_sub(self.drag_offset_x)
                        .min(self.width.saturating_sub(window.width));
                    window.y = self
                        .cursor_y
                        .saturating_sub(self.drag_offset_y)
                        .min(self.height.saturating_sub(window.height + TASKBAR_HEIGHT));
                }
                old_x != self.cursor_x || old_y != self.cursor_y
            }
            InputEvent::MouseButtons { buttons } => {
                let pressed = buttons & !self.buttons;
                let released = self.buttons & !buttons;
                self.buttons = buttons;
                if released & 1 != 0 {
                    self.dragging = None;
                }
                if pressed & 1 != 0 {
                    self.left_click();
                }
                pressed != 0 || released != 0
            }
            InputEvent::Key {
                scancode,
                extended,
                pressed,
                character,
            } => {
                if !pressed {
                    return false;
                }
                if !extended && scancode == 0x01 {
                    self.menu_open = false;
                    return true;
                }
                if !extended && scancode == 0x0E && self.terminal_focused {
                    self.terminal_len = self.terminal_len.saturating_sub(1);
                    self.terminal_buffer[self.terminal_len] = 0;
                    return true;
                }
                if !extended && scancode == 0x1C && self.terminal_focused {
                    self.terminal_len = 0;
                    return true;
                }
                if self.terminal_focused
                    && let Some(byte) = character
                    && (byte.is_ascii_graphic() || byte == b' ')
                    && self.terminal_len < self.terminal_buffer.len()
                {
                    self.terminal_buffer[self.terminal_len] = byte;
                    self.terminal_len += 1;
                    return true;
                }
                false
            }
        }
    }

    fn left_click(&mut self) {
        let x = self.cursor_x;
        let y = self.cursor_y;
        if y >= self.height.saturating_sub(TASKBAR_HEIGHT) && x <= 112 {
            self.menu_open = !self.menu_open;
            return;
        }

        if self.menu_open {
            let menu_y = self.height.saturating_sub(TASKBAR_HEIGHT + 158);
            if (10..246).contains(&x) {
                let app = if (menu_y + 65..menu_y + 93).contains(&y) {
                    Some(App::SystemInfo)
                } else if (menu_y + 94..menu_y + 116).contains(&y) {
                    Some(App::Settings)
                } else if (menu_y + 117..menu_y + 145).contains(&y) {
                    Some(App::Terminal)
                } else {
                    None
                };
                if let Some(app) = app {
                    self.open_app(app);
                }
                self.menu_open = false;
                return;
            }
            self.menu_open = false;
        }

        if x <= 170 && (72..126).contains(&y) {
            self.open_app(App::SystemInfo);
            return;
        }
        if x <= 170 && (142..196).contains(&y) {
            self.open_app(App::Settings);
            return;
        }

        let hit = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, window)| {
                window.open
                    && x >= window.x
                    && x < window.x + window.width
                    && y >= window.y
                    && y < window.y + window.height
            })
            .max_by_key(|(_, window)| window.z)
            .map(|(index, _)| index);

        if let Some(index) = hit {
            self.raise_window(index);
            let window = self.windows[index];
            if x >= window.x + window.width.saturating_sub(32)
                && y >= window.y + 4
                && y < window.y + 28
            {
                self.windows[index].open = false;
                self.dragging = None;
                self.terminal_focused = false;
                return;
            }
            self.terminal_focused = window.app == App::Terminal;
            if y < window.y + 32 {
                self.dragging = Some(index);
                self.drag_offset_x = x.saturating_sub(window.x);
                self.drag_offset_y = y.saturating_sub(window.y);
            }
        } else {
            self.terminal_focused = false;
        }
    }

    fn open_app(&mut self, app: App) {
        if let Some(index) = self
            .windows
            .iter()
            .position(|window| window.open && window.app == app)
        {
            self.raise_window(index);
            self.terminal_focused = app == App::Terminal;
            return;
        }
        let Some(index) = self.windows.iter().position(|window| !window.open) else {
            return;
        };
        let width = self.width.saturating_sub(40).clamp(260, 460);
        let height = self.height.saturating_sub(90).clamp(180, 270);
        let offset = index * 24;
        let x =
            (self.width.saturating_sub(width) / 2 + offset).min(self.width.saturating_sub(width));
        let y = (self.height.saturating_sub(height) / 2 + offset)
            .min(self.height.saturating_sub(height + TASKBAR_HEIGHT));
        self.windows[index] = Window {
            app,
            x,
            y,
            width,
            height,
            z: self.next_z(),
            open: true,
        };
        self.terminal_focused = app == App::Terminal;
    }

    fn next_z(&self) -> u8 {
        self.windows
            .iter()
            .filter(|window| window.open)
            .map(|window| window.z)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    fn raise_window(&mut self, index: usize) {
        let z = self.next_z();
        self.windows[index].z = z;
    }
}

fn clamp_add(value: usize, delta: i16, maximum: usize) -> usize {
    if delta >= 0 {
        value.saturating_add(delta as usize).min(maximum)
    } else {
        value.saturating_sub(delta.unsigned_abs() as usize)
    }
}

fn window_title(app: App) -> &'static str {
    match app {
        App::SystemInfo => "SYSTEM INFORMATION",
        App::Settings => "SETTINGS",
        App::Terminal => "TERMINAL",
    }
}

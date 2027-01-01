//! Framebuffer desktop driven by decoded PS2 events.
//!
//! Applications expose only operations implemented by the kernel. Terminal
//! commands are bounded built-ins; no persistent filesystem is claimed.

use crate::graphics::Framebuffer;
use crate::input::InputEvent;

const TASKBAR_HEIGHT: usize = 56;
const MAX_WINDOWS: usize = 3;
const WINDOW_HEADER: usize = 42;
const MIN_WINDOW_WIDTH: usize = 240;
const MIN_WINDOW_HEIGHT: usize = 170;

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
    z: u32,
    open: bool,
    minimized: bool,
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
        minimized: false,
    };
}

#[derive(Clone, Copy)]
enum WindowGesture {
    Move {
        index: usize,
        offset_x: usize,
        offset_y: usize,
    },
    Resize {
        index: usize,
    },
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct DesktopSnapshot {
    pub(super) start_menu_open: bool,
    pub(super) open_windows: usize,
    pub(super) minimized_windows: usize,
    pub(super) terminal_len: usize,
    pub(super) terminal_commands: u64,
    pub(super) cursor: (usize, usize),
    pub(super) top_window_position: Option<(usize, usize)>,
    pub(super) top_window_size: Option<(usize, usize)>,
}

pub(super) struct Desktop {
    width: usize,
    height: usize,
    cursor_x: usize,
    cursor_y: usize,
    buttons: u8,
    menu_open: bool,
    windows: [Window; MAX_WINDOWS],
    gesture: Option<WindowGesture>,
    active_window: Option<usize>,
    terminal_buffer: [u8; 64],
    terminal_len: usize,
    terminal_output: &'static str,
    terminal_commands: u64,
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
            gesture: None,
            active_window: None,
            terminal_buffer: [0; 64],
            terminal_len: 0,
            terminal_output: "Type help for available commands.",
            terminal_commands: 0,
        }
    }

    pub(super) fn draw(&self, framebuffer: &mut Framebuffer) {
        let (width, height) = framebuffer.dimensions();
        framebuffer.clear(0x121923);
        framebuffer.fill_rect(0, 0, width, 48, 0x1a2635);
        framebuffer.fill_rect(0, 47, width, 1, 0x344357);
        framebuffer.fill_rect(0, 0, 5, height, 0x7595f5);
        framebuffer.draw_text(28, 17, "YVANO OS", 0xe8eef8, 2);
        framebuffer.draw_text(width.saturating_sub(164), 20, "UEFI GOP - PS2", 0x9aacc5, 1);

        framebuffer.draw_text(36, 76, "YOUR WORKSPACE", 0xe8eef8, 2);
        framebuffer.draw_text(36, 101, "A GRAPHITE KERNEL DESKTOP", 0x91a6c4, 2);

        for slot in 0..MAX_WINDOWS {
            self.draw_app_card(framebuffer, slot);
        }
        self.draw_session_panel(framebuffer);

        let mut drawn = [false; MAX_WINDOWS];
        for _ in 0..MAX_WINDOWS {
            let next = self
                .windows
                .iter()
                .enumerate()
                .filter(|(index, window)| window.open && !window.minimized && !drawn[*index])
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

    fn draw_app_card(&self, framebuffer: &mut Framebuffer, slot: usize) {
        let Some(app) = app_for_slot(slot) else {
            return;
        };
        let step = (self
            .height
            .saturating_sub(TASKBAR_HEIGHT + 136 + 64)
            / 2)
            .clamp(40, 98);
        let x = 32;
        let y = 136 + slot * step;
        let width = 320;
        let height = 64;
        framebuffer.fill_rect(x + 3, y + 4, width, height, 0x0c121a);
        framebuffer.fill_rect(x, y, width, height, 0x1d2a3a);
        framebuffer.fill_rect(x, y, 3, height, app_color(app));
        self.draw_app_icon(framebuffer, x + 16, y + 12, app);
        framebuffer.draw_text(x + 74, y + 17, app_card_title(app), 0xe8eef8, 2);
        framebuffer.draw_text(x + 74, y + 42, app_card_subtitle(app), 0x91a6c4, 1);
    }

    fn draw_session_panel(&self, framebuffer: &mut Framebuffer) {
        if self.width < 1024 || self.height < 500 {
            return;
        }
        let x = 380;
        let y = 136;
        let width = self.width.saturating_sub(x + 32);
        let height = 252;
        framebuffer.fill_rect(x + 4, y + 5, width, height, 0x0c121a);
        framebuffer.fill_rect(x, y, width, height, 0x1b2838);
        framebuffer.fill_rect(x, y, 4, height, 0x7595f5);
        framebuffer.draw_text(x + 24, y + 20, "SESSION OVERVIEW", 0xe8eef8, 2);
        framebuffer.draw_text(x + 24, y + 49, "BUILT-IN COMPONENT STATUS", 0x91a6c4, 1);

        let column_gap = 12;
        let column_width = width.saturating_sub(48 + 2 * column_gap) / 3;
        let labels = ["GRAPHICS", "INPUT", "STORAGE"];
        let values = ["UEFI GOP READY", "PS2 POLLING", "NO DRIVER"];
        let details = [
            "Framebuffer rendering",
            "Keyboard and mouse path",
            "No block device mounted",
        ];
        for (column, ((label, value), detail)) in labels
            .iter()
            .zip(values.iter())
            .zip(details.iter())
            .enumerate()
        {
            let card_x = x + 24 + column * (column_width + column_gap);
            let card_y = y + 84;
            framebuffer.fill_rect(card_x, card_y, column_width, 132, 0x243449);
            framebuffer.fill_rect(card_x, card_y, column_width, 2, 0x405a78);
            framebuffer.draw_text(card_x + 14, card_y + 18, label, 0x91a6c4, 1);
            framebuffer.draw_text(card_x + 14, card_y + 46, value, 0xe8eef8, 2);
            framebuffer.draw_text(card_x + 14, card_y + 88, detail, 0x91a6c4, 1);
        }
    }

    fn draw_app_icon(&self, framebuffer: &mut Framebuffer, x: usize, y: usize, app: App) {
        let color = app_color(app);
        framebuffer.fill_rect(x, y, 40, 40, color);
        match app {
            App::SystemInfo => {
                framebuffer.fill_rect(x + 8, y + 8, 24, 24, 0xeaf0f8);
                framebuffer.fill_rect(x + 13, y + 13, 14, 14, 0x26374b);
                framebuffer.fill_rect(x + 17, y + 3, 6, 5, 0xeaf0f8);
                framebuffer.fill_rect(x + 17, y + 32, 6, 5, 0xeaf0f8);
            }
            App::Settings => {
                framebuffer.fill_rect(x + 7, y + 7, 26, 26, 0xeaf0f8);
                framebuffer.fill_rect(x + 12, y + 12, 16, 16, 0x3a536f);
                framebuffer.fill_rect(x + 17, y + 17, 6, 6, color);
            }
            App::Terminal => {
                framebuffer.fill_rect(x + 6, y + 7, 28, 26, 0x111923);
                framebuffer.draw_text(x + 11, y + 16, ">", 0xeaf0f8, 2);
            }
        }
    }

    fn draw_taskbar(&self, framebuffer: &mut Framebuffer) {
        let y = self.height.saturating_sub(TASKBAR_HEIGHT);
        framebuffer.fill_rect(0, y, self.width, TASKBAR_HEIGHT, 0x1a2431);
        framebuffer.fill_rect(0, y, self.width, 1, 0x3a4b60);
        framebuffer.fill_rect(12, y + 8, 112, 40, 0x344d70);
        framebuffer.fill_rect(18, y + 14, 28, 28, 0x7595f5);
        framebuffer.draw_text(23, y + 23, "Y", 0xffffff, 2);
        framebuffer.draw_text(54, y + 21, "START", 0xe8eef8, 2);

        for slot in 0..MAX_WINDOWS {
            let Some(index) = self.window_index_for_app(app_for_slot(slot).unwrap()) else {
                continue;
            };
            let Some((x, width)) = self.taskbar_button(slot) else {
                continue;
            };
            let window = &self.windows[index];
            let active = self.active_window == Some(index) && !window.minimized;
            framebuffer.fill_rect(
                x,
                y + 8,
                width,
                40,
                if active { 0x2b3d54 } else { 0x222f40 },
            );
            framebuffer.draw_text(x + 9, y + 21, app_short_title(window.app), 0xe0e8f4, 2);
            if active {
                framebuffer.fill_rect(x + 8, y + 45, width.saturating_sub(16), 2, 0x7595f5);
            } else if window.minimized {
                framebuffer.fill_rect(x + 8, y + 45, width.saturating_sub(16), 1, 0x56677e);
            }
        }

        framebuffer.draw_text(
            self.width.saturating_sub(124),
            y + 24,
            "PS2 AND GOP",
            0x9aacc5,
            1,
        );
    }

    fn draw_start_menu(&self, framebuffer: &mut Framebuffer) {
        let menu_y = self.height.saturating_sub(TASKBAR_HEIGHT + 210);
        framebuffer.fill_rect(16, menu_y + 5, 264, 210, 0x0c121a);
        framebuffer.fill_rect(12, menu_y, 264, 210, 0x202c3b);
        framebuffer.fill_rect(12, menu_y, 4, 210, 0x7595f5);
        framebuffer.draw_text(32, menu_y + 18, "YVANO", 0xe8eef8, 2);
        framebuffer.draw_text(32, menu_y + 47, "APPLICATIONS", 0x91a6c4, 2);
        framebuffer.fill_rect(28, menu_y + 68, 226, 1, 0x3b4b60);
        self.draw_menu_item(framebuffer, menu_y + 84, App::SystemInfo);
        self.draw_menu_item(framebuffer, menu_y + 126, App::Settings);
        self.draw_menu_item(framebuffer, menu_y + 168, App::Terminal);
    }

    fn draw_menu_item(&self, framebuffer: &mut Framebuffer, y: usize, app: App) {
        self.draw_app_icon(framebuffer, 30, y, app);
        framebuffer.draw_text(84, y + 7, menu_item_title(app), 0xe8eef8, 2);
        framebuffer.draw_text(84, y + 27, app_card_subtitle(app), 0x91a6c4, 1);
    }

    fn draw_window(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let w = window.width;
        let h = window.height;
        framebuffer.fill_rect(x + 6, y + 7, w, h, 0x0a0f15);
        framebuffer.fill_rect(x, y, w, h, 0x222e3e);
        framebuffer.fill_rect(x, y, w, WINDOW_HEADER, 0x2c3e53);
        framebuffer.fill_rect(x, y, w, 2, 0x7595f5);
        framebuffer.draw_text(x + 18, y + 16, window_title(window.app), 0xf0f4fa, 2);

        let minimize_x = x + w.saturating_sub(66);
        let close_x = x + w.saturating_sub(34);
        framebuffer.fill_rect(minimize_x, y + 10, 24, 22, 0x40546c);
        framebuffer.draw_text(minimize_x + 8, y + 18, "-", 0xffffff, 1);
        framebuffer.fill_rect(close_x, y + 10, 24, 22, 0x8d5360);
        framebuffer.draw_text(close_x + 8, y + 18, "X", 0xffffff, 1);

        match window.app {
            App::SystemInfo => {
                framebuffer.draw_text(x + 22, y + 64, "YVANO OS 0.2.0", 0xe8eef8, 2);
                if h >= 340 {
                    framebuffer.draw_text(x + 22, y + 108, "KERNEL", 0x91a6c4, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 130,
                        "RUST NO-STD X86-64 UEFI",
                        0xe8eef8,
                        2,
                    );
                    framebuffer.draw_text(x + 22, y + 172, "DISPLAY", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 194, "UEFI GOP FRAMEBUFFER", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 236, "INPUT", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 258, "LEGACY PS2 POLLING", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 300, "STORAGE", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 322, "NO KERNEL DISK DRIVER", 0xd6ad80, 2);
                } else {
                    framebuffer.draw_text(x + 22, y + 100, "KERNEL: RUST NO_STD", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 124, "DISPLAY: UEFI GOP", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 148, "INPUT: PS2 POLLING", 0xe8eef8, 2);
                    if h >= 210 {
                        framebuffer.draw_text(x + 22, y + 172, "STORAGE: NO DRIVER", 0xd6ad80, 2);
                    }
                }
            }
            App::Settings => {
                framebuffer.draw_text(x + 22, y + 70, "DISPLAY: UEFI GOP", 0xe8eef8, 2);
                framebuffer.draw_text(x + 22, y + 104, "INPUT: PS2 POLLING", 0xe8eef8, 2);
                framebuffer.draw_text(x + 22, y + 138, "THEME: GRAPHITE BLUE", 0xe8eef8, 2);
                if h >= 240 {
                    framebuffer.draw_text(
                        x + 22,
                        y + 184,
                        "HARDWARE SETTINGS ARE READ-ONLY",
                        0xd6ad80,
                        2,
                    );
                }
            }
            App::Terminal => {
                framebuffer.draw_text(x + 22, y + 64, "KERNEL BUILT-IN CONSOLE", 0x91a6c4, 2);
                framebuffer.fill_rect(x + 18, y + 86, w.saturating_sub(36), 66, 0x111923);
                framebuffer.draw_text(x + 28, y + 98, self.terminal_output, 0xb4c2d5, 2);
                framebuffer.draw_text(x + 28, y + 128, ">", 0x7595f5, 2);
                let text =
                    core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
                framebuffer.draw_text(x + 42, y + 128, text, 0xe8eef8, 2);
                framebuffer.draw_text(x + 22, y + 164, "HELP CLEAR ABOUT STATUS", 0x91a6c4, 2);
                if h >= 230 {
                    framebuffer.draw_text(
                        x + 22,
                        y + 190,
                        "NO SHELL OR FILESYSTEM COMMANDS",
                        0xd6ad80,
                        2,
                    );
                }
            }
        }

        framebuffer.fill_rect(
            x + w.saturating_sub(18),
            y + h.saturating_sub(18),
            12,
            12,
            0x7595f5,
        );
    }

    fn draw_cursor(&self, framebuffer: &mut Framebuffer) {
        let x = self.cursor_x;
        let y = self.cursor_y;
        for row in 0..18 {
            framebuffer.fill_rect(x, y + row, 1 + row / 2, 1, 0xf4f7fc);
        }
        framebuffer.fill_rect(x + 4, y + 10, 5, 8, 0x7595f5);
    }

    pub(super) fn snapshot(&self) -> DesktopSnapshot {
        let open_windows = self.windows.iter().filter(|window| window.open).count();
        let minimized_windows = self
            .windows
            .iter()
            .filter(|window| window.open && window.minimized)
            .count();
        let top = self
            .windows
            .iter()
            .filter(|window| window.open && !window.minimized)
            .max_by_key(|window| window.z);

        DesktopSnapshot {
            start_menu_open: self.menu_open,
            open_windows,
            minimized_windows,
            terminal_len: self.terminal_len,
            terminal_commands: self.terminal_commands,
            cursor: (self.cursor_x, self.cursor_y),
            top_window_position: top.map(|window| (window.x, window.y)),
            top_window_size: top.map(|window| (window.width, window.height)),
        }
    }

    pub(super) fn handle_event(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::MouseMove { dx, dy } => {
                let old_x = self.cursor_x;
                let old_y = self.cursor_y;
                self.cursor_x = clamp_add(self.cursor_x, dx, self.width.saturating_sub(1));
                self.cursor_y = clamp_add(self.cursor_y, -dy, self.height.saturating_sub(1));
                match self.gesture {
                    Some(WindowGesture::Move {
                        index,
                        offset_x,
                        offset_y,
                    }) => {
                        let window = &mut self.windows[index];
                        window.x = self
                            .cursor_x
                            .saturating_sub(offset_x)
                            .min(self.width.saturating_sub(window.width));
                        window.y = self
                            .cursor_y
                            .saturating_sub(offset_y)
                            .min(self.height.saturating_sub(window.height + TASKBAR_HEIGHT));
                    }
                    Some(WindowGesture::Resize { index }) => {
                        let window = &mut self.windows[index];
                        let max_width = self.width.saturating_sub(window.x).max(120);
                        let max_height = self
                            .height
                            .saturating_sub(TASKBAR_HEIGHT + window.y)
                            .max(120);
                        let min_width = MIN_WINDOW_WIDTH.min(max_width);
                        let min_height = MIN_WINDOW_HEIGHT.min(max_height);
                        window.width = self
                            .cursor_x
                            .saturating_sub(window.x)
                            .clamp(min_width, max_width);
                        window.height = self
                            .cursor_y
                            .saturating_sub(window.y)
                            .clamp(min_height, max_height);
                    }
                    None => {}
                }
                old_x != self.cursor_x || old_y != self.cursor_y || self.gesture.is_some()
            }
            InputEvent::MouseButtons { buttons } => {
                let pressed = buttons & !self.buttons;
                let released = self.buttons & !buttons;
                self.buttons = buttons;
                if released & 1 != 0 {
                    self.gesture = None;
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
                if !self.terminal_is_active() {
                    return false;
                }
                if !extended && scancode == 0x0E {
                    self.terminal_len = self.terminal_len.saturating_sub(1);
                    self.terminal_buffer[self.terminal_len] = 0;
                    return true;
                }
                if !extended && scancode == 0x1C {
                    self.execute_terminal_command();
                    return true;
                }
                if let Some(byte) = character
                    && (byte.is_ascii_graphic() || byte == b' ')
                    && self.terminal_len < 56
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
        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        if y >= taskbar_y {
            if x <= 112 {
                self.menu_open = !self.menu_open;
                return;
            }
            for slot in 0..MAX_WINDOWS {
                if let (Some(app), Some((button_x, button_width))) =
                    (app_for_slot(slot), self.taskbar_button(slot))
                    && x >= button_x
                    && x < button_x + button_width
                    && let Some(index) = self.window_index_for_app(app)
                {
                    self.windows[index].minimized = false;
                    self.raise_window(index);
                    self.menu_open = false;
                    return;
                }
            }
        }

        if self.menu_open {
            let menu_y = self.height.saturating_sub(TASKBAR_HEIGHT + 210);
            if (12..276).contains(&x) {
                let app = if (menu_y + 78..menu_y + 120).contains(&y) {
                    Some(App::SystemInfo)
                } else if (menu_y + 120..menu_y + 162).contains(&y) {
                    Some(App::Settings)
                } else if (menu_y + 162..menu_y + 204).contains(&y) {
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

        for slot in 0..MAX_WINDOWS {
            let step = (self
                .height
                .saturating_sub(TASKBAR_HEIGHT + 136 + 64)
                / 2)
                .clamp(40, 98);
            let card_y = 136 + slot * step;
            if (32..352).contains(&x) && (card_y..card_y + 64).contains(&y) {
                if let Some(app) = app_for_slot(slot) {
                    self.open_app(app);
                }
                return;
            }
        }

        let hit = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, window)| {
                window.open
                    && !window.minimized
                    && x >= window.x
                    && x < window.x + window.width
                    && y >= window.y
                    && y < window.y + window.height
            })
            .max_by_key(|(_, window)| window.z)
            .map(|(index, _)| index);

        if let Some(index) = hit {
            self.raise_window(index);
            self.active_window = Some(index);
            let window = self.windows[index];
            let local_x = x.saturating_sub(window.x);
            let local_y = y.saturating_sub(window.y);
            if local_y < WINDOW_HEADER && local_x >= window.width.saturating_sub(34) {
                self.windows[index].open = false;
                self.windows[index].minimized = false;
                self.gesture = None;
                self.refresh_active_window();
                return;
            }
            if local_y < WINDOW_HEADER && local_x >= window.width.saturating_sub(66) {
                self.windows[index].minimized = true;
                self.gesture = None;
                self.refresh_active_window();
                return;
            }
            if local_x >= window.width.saturating_sub(22)
                && local_y >= window.height.saturating_sub(22)
            {
                self.gesture = Some(WindowGesture::Resize { index });
                return;
            }
            if local_y < WINDOW_HEADER {
                self.gesture = Some(WindowGesture::Move {
                    index,
                    offset_x: local_x,
                    offset_y: local_y,
                });
            }
        } else {
            self.active_window = None;
        }
    }

    fn open_app(&mut self, app: App) {
        if let Some(index) = self.window_index_for_app(app) {
            self.windows[index].minimized = false;
            self.raise_window(index);
            return;
        }
        let Some(index) = self.windows.iter().position(|window| !window.open) else {
            return;
        };
        let width = self
            .width
            .saturating_sub(80)
            .clamp(120, 820)
            .min(self.width.saturating_sub(16).max(120));
        let height = self
            .height
            .saturating_sub(TASKBAR_HEIGHT + 80)
            .clamp(120, 560)
            .min(self.height.saturating_sub(TASKBAR_HEIGHT + 8).max(120));
        let offset = index * 28;
        let x =
            (self.width.saturating_sub(width) / 2 + offset).min(self.width.saturating_sub(width));
        let y = (self.height.saturating_sub(height + TASKBAR_HEIGHT) / 2 + offset)
            .min(self.height.saturating_sub(height + TASKBAR_HEIGHT));
        self.windows[index] = Window {
            app,
            x,
            y,
            width,
            height,
            z: self.next_z(),
            open: true,
            minimized: false,
        };
        self.active_window = Some(index);
    }

    fn execute_terminal_command(&mut self) {
        let command =
            core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
        self.terminal_output = if command.eq_ignore_ascii_case("help") {
            "help  clear  about  status"
        } else if command.eq_ignore_ascii_case("clear") {
            ""
        } else if command.eq_ignore_ascii_case("about") {
            "YVANO 0.2.0 | Rust x86_64 UEFI kernel"
        } else if command.eq_ignore_ascii_case("status") {
            "GOP + PS2 polling | no USB or disk driver"
        } else if command.is_empty() {
            ""
        } else {
            "Unknown command. Type help."
        };
        self.terminal_len = 0;
        self.terminal_buffer.fill(0);
        self.terminal_commands = self.terminal_commands.saturating_add(1);
    }

    fn terminal_is_active(&self) -> bool {
        self.active_window
            .map(|index| {
                self.windows[index].open
                    && !self.windows[index].minimized
                    && self.windows[index].app == App::Terminal
            })
            .unwrap_or(false)
    }

    fn window_index_for_app(&self, app: App) -> Option<usize> {
        self.windows
            .iter()
            .position(|window| window.open && window.app == app)
    }

    fn taskbar_button(&self, slot: usize) -> Option<(usize, usize)> {
        let width = 112usize;
        let x = 120usize.saturating_add(slot.saturating_mul(120));
        if x + width <= self.width.saturating_sub(128) {
            Some((x, width))
        } else {
            None
        }
    }

    fn next_z(&self) -> u32 {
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
        self.windows[index].minimized = false;
        self.active_window = Some(index);
    }

    fn refresh_active_window(&mut self) {
        self.active_window = self
            .windows
            .iter()
            .enumerate()
            .filter(|(_, window)| window.open && !window.minimized)
            .max_by_key(|(_, window)| window.z)
            .map(|(index, _)| index);
    }
}

fn app_for_slot(slot: usize) -> Option<App> {
    match slot {
        0 => Some(App::SystemInfo),
        1 => Some(App::Settings),
        2 => Some(App::Terminal),
        _ => None,
    }
}

fn app_color(app: App) -> u32 {
    match app {
        App::SystemInfo => 0x7595f5,
        App::Settings => 0x4f789e,
        App::Terminal => 0x527f89,
    }
}

fn app_card_title(app: App) -> &'static str {
    match app {
        App::SystemInfo => "SYSTEM INFORMATION",
        App::Settings => "SETTINGS",
        App::Terminal => "TERMINAL",
    }
}

fn app_card_subtitle(app: App) -> &'static str {
    match app {
        App::SystemInfo => "Kernel and device status",
        App::Settings => "Current display and input",
        App::Terminal => "Built-in kernel commands",
    }
}

fn menu_item_title(app: App) -> &'static str {
    match app {
        App::SystemInfo => "SYSTEM INFO",
        App::Settings => "SETTINGS",
        App::Terminal => "TERMINAL",
    }
}

fn app_short_title(app: App) -> &'static str {
    match app {
        App::SystemInfo => "SYSTEM",
        App::Settings => "SETTINGS",
        App::Terminal => "TERMINAL",
    }
}

fn window_title(app: App) -> &'static str {
    match app {
        App::SystemInfo => "SYSTEM INFORMATION",
        App::Settings => "SETTINGS",
        App::Terminal => "TERMINAL",
    }
}

fn clamp_add(value: usize, delta: i16, maximum: usize) -> usize {
    if delta >= 0 {
        value.saturating_add(delta as usize).min(maximum)
    } else {
        value.saturating_sub(delta.unsigned_abs() as usize)
    }
}

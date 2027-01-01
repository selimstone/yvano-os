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
const CURSOR_WIDTH: usize = 9;
const CURSOR_HEIGHT: usize = 18;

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
struct WindowSnapshot {
    app: App,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    z: u32,
    open: bool,
    minimized: bool,
}

impl WindowSnapshot {
    fn visible(self) -> bool {
        self.open && !self.minimized
    }
}

#[derive(Clone, Copy, PartialEq)]
struct DamageRect {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct DesktopSnapshot {
    pub(super) start_menu_open: bool,
    context_menu_open: bool,
    context_menu_position: (usize, usize),
    active_window: Option<usize>,
    windows: [WindowSnapshot; MAX_WINDOWS],
    pub(super) open_windows: usize,
    pub(super) minimized_windows: usize,
    pub(super) terminal_len: usize,
    pub(super) terminal_commands: u64,
    pub(super) cursor: (usize, usize),
    pub(super) top_window_position: Option<(usize, usize)>,
    pub(super) top_window_size: Option<(usize, usize)>,
}

impl DesktopSnapshot {
    pub(super) fn interaction_changed(self, other: Self) -> bool {
        self.start_menu_open != other.start_menu_open
            || self.context_menu_open != other.context_menu_open
            || self.context_menu_position != other.context_menu_position
            || self.active_window != other.active_window
            || self.windows != other.windows
            || self.terminal_len != other.terminal_len
            || self.terminal_commands != other.terminal_commands
    }
}

pub(super) struct Desktop {
    width: usize,
    height: usize,
    cursor_x: usize,
    cursor_y: usize,
    buttons: u8,
    menu_open: bool,
    context_menu_open: bool,
    context_menu_x: usize,
    context_menu_y: usize,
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
            context_menu_open: false,
            context_menu_x: 0,
            context_menu_y: 0,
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
        self.draw_scene(framebuffer, true);
    }

    /// Repaint only rectangles affected by a state transition. Each region is
    /// recomposited from the wallpaper up, preserving the correct window stacking.
    pub(super) fn redraw_changes(
        &self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> bool {
        // Moving the topmost opaque window is a special case: only the newly
        // exposed part of the old position needs scene composition. The new
        // position can be painted directly without redrawing wallpaper,
        // unrelated windows, the dock, and desktop chrome underneath it.
        if self.redraw_window_move(framebuffer, before, after) {
            framebuffer.clear_clip();
            self.draw_cursor(framebuffer);
            return true;
        }
        if self.redraw_window_raise(framebuffer, before, after) {
            framebuffer.clear_clip();
            self.redraw_taskbar(framebuffer);
            framebuffer.clear_clip();
            self.draw_cursor(framebuffer);
            // The bool return is reserved for the window-drag path because
            // main.rs reports that path with a drag-specific diagnostic.
            return false;
        }

        let mut damage: [Option<DamageRect>; 20] = [None; 20];

        if before.cursor != after.cursor {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: before.cursor.0,
                    y: before.cursor.1,
                    width: CURSOR_WIDTH,
                    height: CURSOR_HEIGHT,
                },
            );
        }

        if before.start_menu_open != after.start_menu_open {
            let (x, y, width, height) = self.start_menu_bounds();
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x,
                    y,
                    width,
                    height,
                },
            );
        }

        if before.context_menu_open {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: before.context_menu_position.0,
                    y: before.context_menu_position.1,
                    width: 200,
                    height: 132,
                },
            );
        }
        if after.context_menu_open {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: self.context_menu_x,
                    y: self.context_menu_y,
                    width: 200,
                    height: 132,
                },
            );
        }

        let mut taskbar_changed = before.active_window != after.active_window
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows;
        for index in 0..MAX_WINDOWS {
            let old = before.windows[index];
            let new = after.windows[index];
            if old == new {
                continue;
            }
            if old.visible() {
                Self::push_damage(&mut damage, Self::window_damage(old));
            }
            if new.visible() {
                Self::push_damage(&mut damage, Self::window_damage(new));
            }
            taskbar_changed |= old.app != new.app
                || old.z != new.z
                || old.open != new.open
                || old.minimized != new.minimized;
        }

        if (before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands)
            && let Some(index) = self.active_window
            && self.windows[index].open
            && !self.windows[index].minimized
            && self.windows[index].app == App::Terminal
        {
            let window = self.windows[index];
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: window.x,
                    y: window.y,
                    width: window.width.saturating_add(8),
                    height: window.height.saturating_add(9),
                },
            );
        }

        for rect in damage.into_iter().flatten() {
            framebuffer.set_clip(rect.x, rect.y, rect.width, rect.height);
            self.draw_scene(framebuffer, false);
        }
        framebuffer.clear_clip();
        if taskbar_changed {
            self.redraw_taskbar(framebuffer);
        }
        framebuffer.clear_clip();
        self.draw_cursor(framebuffer);
        false
    }

    /// Update only the centered dock area; the rest of the bottom bar is
    /// already solid black and does not need to be repainted on every action.
    fn redraw_taskbar(&self, framebuffer: &mut Framebuffer) {
        let dock_width = 4 * 56 + 3 * 12 + 24;
        let dock_x = self.width.saturating_sub(dock_width) / 2;
        framebuffer.set_clip(
            dock_x,
            self.height.saturating_sub(TASKBAR_HEIGHT + 4),
            dock_width,
            TASKBAR_HEIGHT + 8,
        );
        self.draw_taskbar(framebuffer);
        framebuffer.clear_clip();
    }

    /// When an already-open window is selected from the dock, raising it to
    /// the top only changes pixels inside that window's own bounds.
    fn redraw_window_raise(
        &self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> bool {
        if before.start_menu_open
            || after.start_menu_open
            || before.context_menu_open
            || after.context_menu_open
            || before.context_menu_open != after.context_menu_open
            || before.context_menu_position != after.context_menu_position
            || before.active_window == after.active_window
            || before.cursor != after.cursor
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands
        {
            return false;
        }

        let mut raised_index = None;
        for index in 0..MAX_WINDOWS {
            let old = before.windows[index];
            let new = after.windows[index];
            if old == new {
                continue;
            }
            if raised_index.is_some()
                || !old.visible()
                || !new.visible()
                || old.app != new.app
                || old.x != new.x
                || old.y != new.y
                || old.width != new.width
                || old.height != new.height
                || old.open != new.open
                || old.minimized != new.minimized
                || old.z == new.z
            {
                return false;
            }
            raised_index = Some(index);
        }

        let Some(index) = raised_index else {
            return false;
        };
        if after.active_window != Some(index)
            || after.windows.iter().enumerate().any(|(other, window)| {
                other != index && window.visible() && window.z >= after.windows[index].z
            })
        {
            return false;
        }

        let window = after.windows[index];
        let bounds = Self::window_damage(window);
        framebuffer.set_clip(bounds.x, bounds.y, bounds.width, bounds.height);
        self.draw_window(framebuffer, &self.windows[index]);
        true
    }

    fn redraw_window_move(
        &self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> bool {
        if before.start_menu_open
            || after.start_menu_open
            || before.context_menu_open
            || after.context_menu_open
            || before.context_menu_open != after.context_menu_open
            || before.context_menu_position != after.context_menu_position
            || before.active_window != after.active_window
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands
            || before.top_window_size != after.top_window_size
        {
            return false;
        }

        let mut moved_index = None;
        for index in 0..MAX_WINDOWS {
            let old = before.windows[index];
            let new = after.windows[index];
            if old == new {
                continue;
            }
            if moved_index.is_some()
                || !old.visible()
                || !new.visible()
                || old.app != new.app
                || old.width != new.width
                || old.height != new.height
                || old.z != new.z
                || (old.x == new.x && old.y == new.y)
            {
                return false;
            }
            moved_index = Some(index);
        }

        let Some(index) = moved_index else {
            return false;
        };
        let old_window = before.windows[index];
        let new_window = after.windows[index];

        // The fast path is valid only for the topmost window. Otherwise a
        // higher window could cover part of the moved window after repaint.
        if before
            .windows
            .iter()
            .enumerate()
            .any(|(other_index, window)| {
                other_index != index && window.visible() && window.z > old_window.z
            })
        {
            return false;
        }

        let old_bounds = Self::window_damage(old_window);
        let new_bounds = Self::window_damage(new_window);

        // Paint the new window first. During very fast movement this avoids
        // exposing a temporarily cleared desktop area before the window is
        // visible at its destination (a noticeable black/flicker flash on GOP).
        // The new surface is opaque and topmost, so no background repaint is
        // needed beneath it.
        framebuffer.set_clip(
            new_bounds.x,
            new_bounds.y,
            new_bounds.width,
            new_bounds.height,
        );
        self.draw_window(framebuffer, &self.windows[index]);

        // Restore pixels left behind by the old window only after the new
        // surface is present. These strips never overlap the new window bounds.
        for exposed in Self::subtract_damage(old_bounds, new_bounds)
            .into_iter()
            .flatten()
        {
            framebuffer.set_clip(exposed.x, exposed.y, exposed.width, exposed.height);
            self.draw_scene(framebuffer, false);
        }

        // Remove the previous cursor image after the window has moved.
        if before.cursor != after.cursor {
            framebuffer.set_clip(
                before.cursor.0,
                before.cursor.1,
                CURSOR_WIDTH,
                CURSOR_HEIGHT,
            );
            self.draw_scene(framebuffer, false);
        }

        true
    }

    fn subtract_damage(rect: DamageRect, cut: DamageRect) -> [Option<DamageRect>; 4] {
        let rect_right = rect.x.saturating_add(rect.width);
        let rect_bottom = rect.y.saturating_add(rect.height);
        let cut_right = cut.x.saturating_add(cut.width);
        let cut_bottom = cut.y.saturating_add(cut.height);

        let left = rect.x.max(cut.x);
        let top = rect.y.max(cut.y);
        let right = rect_right.min(cut_right);
        let bottom = rect_bottom.min(cut_bottom);

        if left >= right || top >= bottom {
            return [Some(rect), None, None, None];
        }

        let mut pieces = [None; 4];
        if rect.y < top {
            pieces[0] = Some(DamageRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: top - rect.y,
            });
        }
        if bottom < rect_bottom {
            pieces[1] = Some(DamageRect {
                x: rect.x,
                y: bottom,
                width: rect.width,
                height: rect_bottom - bottom,
            });
        }
        if rect.x < left {
            pieces[2] = Some(DamageRect {
                x: rect.x,
                y: top,
                width: left - rect.x,
                height: bottom - top,
            });
        }
        if right < rect_right {
            pieces[3] = Some(DamageRect {
                x: right,
                y: top,
                width: rect_right - right,
                height: bottom - top,
            });
        }
        pieces
    }

    fn push_damage(damage: &mut [Option<DamageRect>; 20], mut rect: DamageRect) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }

        // A dragged window's old and new bounds usually overlap. Merge them
        // (including touching edges) so the shared pixels are rendered once.
        let mut index = 0;
        while index < damage.len() {
            if let Some(existing) = damage[index] {
                let rect_right = rect.x.saturating_add(rect.width);
                let rect_bottom = rect.y.saturating_add(rect.height);
                let existing_right = existing.x.saturating_add(existing.width);
                let existing_bottom = existing.y.saturating_add(existing.height);
                let overlaps = rect.x <= existing_right
                    && existing.x <= rect_right
                    && rect.y <= existing_bottom
                    && existing.y <= rect_bottom;

                if overlaps {
                    let left = rect.x.min(existing.x);
                    let top = rect.y.min(existing.y);
                    let right = rect_right.max(existing_right);
                    let bottom = rect_bottom.max(existing_bottom);
                    rect = DamageRect {
                        x: left,
                        y: top,
                        width: right.saturating_sub(left),
                        height: bottom.saturating_sub(top),
                    };
                    damage[index] = None;
                    index = 0;
                    continue;
                }
            }
            index += 1;
        }

        if let Some(slot) = damage.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(rect);
        }
    }

    fn window_damage(window: WindowSnapshot) -> DamageRect {
        DamageRect {
            x: window.x,
            y: window.y,
            width: window.width.saturating_add(8),
            height: window.height.saturating_add(9),
        }
    }

    fn start_menu_bounds(&self) -> (usize, usize, usize, usize) {
        let width = 320usize.min(self.width.saturating_sub(24));
        let height = 244usize;
        let x = self.width.saturating_sub(width) / 2;
        let y = self.height.saturating_sub(TASKBAR_HEIGHT + height + 12);
        (x, y, width + 5, height + 6)
    }

    fn draw_scene(&self, framebuffer: &mut Framebuffer, include_cursor: bool) {
        let (width, height) = framebuffer.dimensions();
        draw_wallpaper(framebuffer, width, height);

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
        self.draw_top_status(framebuffer);
        if self.menu_open {
            self.draw_start_menu(framebuffer);
        }
        if self.context_menu_open {
            self.draw_context_menu(framebuffer);
        }
        if include_cursor {
            self.draw_cursor(framebuffer);
        }
    }

    fn draw_top_status(&self, framebuffer: &mut Framebuffer) {
        let label = "YVANO OS  -  DESKTOP";
        let x = self.width.saturating_sub(label.len() * 12) / 2;
        framebuffer.draw_text(x, 9, label, 0xf0f0f0, 2);
    }

    fn draw_app_icon(&self, framebuffer: &mut Framebuffer, x: usize, y: usize, app: App) {
        let color = app_color(app);
        framebuffer.fill_rect(x, y, 52, 52, color);
        match app {
            App::SystemInfo => {
                framebuffer.fill_rect(x + 11, y + 10, 30, 30, 0xf4f4f4);
                framebuffer.fill_rect(x + 16, y + 15, 20, 20, 0x7597a8);
                framebuffer.fill_rect(x + 23, y + 5, 6, 5, 0xf4f4f4);
                framebuffer.fill_rect(x + 23, y + 40, 6, 5, 0xf4f4f4);
            }
            App::Settings => {
                framebuffer.fill_rect(x + 10, y + 10, 32, 32, 0xf7f7f7);
                framebuffer.fill_rect(x + 16, y + 16, 20, 20, 0x58a78e);
                framebuffer.fill_rect(x + 23, y + 23, 6, 6, 0xf7f7f7);
            }
            App::Terminal => {
                framebuffer.fill_rect(x + 8, y + 9, 36, 34, 0x202020);
                framebuffer.draw_text(x + 16, y + 20, ">_", 0xffffff, 2);
            }
        }
    }

    fn draw_taskbar(&self, framebuffer: &mut Framebuffer) {
        let dock_width = 4 * 56 + 3 * 12 + 24;
        let dock_x = self.width.saturating_sub(dock_width) / 2;
        let dock_y = self.height.saturating_sub(TASKBAR_HEIGHT - 4);
        framebuffer.fill_rect(0, self.height.saturating_sub(48), self.width, 48, 0x080808);
        framebuffer.fill_rect(dock_x, dock_y, dock_width, 58, 0x171717);
        framebuffer.fill_rect(dock_x, dock_y, dock_width, 1, 0x303030);

        // Launcher tile.
        framebuffer.fill_rect(dock_x + 12, dock_y + 3, 52, 52, 0x83a33b);
        framebuffer.draw_text(dock_x + 22, dock_y + 18, "Y", 0xffffff, 3);

        for slot in 0..MAX_WINDOWS {
            let app = app_for_slot(slot).unwrap();
            let x = dock_x + 12 + (slot + 1) * 68;
            self.draw_app_icon(framebuffer, x, dock_y + 3, app);
            if let Some(index) = self.window_index_for_app(app) {
                let window = &self.windows[index];
                let marker = if self.active_window == Some(index) && !window.minimized {
                    0xf0f0f0
                } else {
                    0x777777
                };
                framebuffer.fill_rect(x + 18, dock_y + 56, 16, 2, marker);
            }
        }
    }

    fn draw_start_menu(&self, framebuffer: &mut Framebuffer) {
        let menu_width = 320usize.min(self.width.saturating_sub(24));
        let menu_height = 244usize;
        let menu_x = self.width.saturating_sub(menu_width) / 2;
        let menu_y = self
            .height
            .saturating_sub(TASKBAR_HEIGHT + menu_height + 12);
        framebuffer.fill_rect(menu_x + 5, menu_y + 6, menu_width, menu_height, 0x080808);
        framebuffer.fill_rect(menu_x, menu_y, menu_width, menu_height, 0x202020);
        framebuffer.fill_rect(menu_x, menu_y, menu_width, 1, 0x555555);
        framebuffer.draw_text(menu_x + 22, menu_y + 18, "YVANO", 0xffffff, 3);
        framebuffer.draw_text(menu_x + 22, menu_y + 52, "APPLICATIONS", 0xbcbcbc, 2);
        framebuffer.fill_rect(menu_x + 20, menu_y + 76, menu_width - 40, 1, 0x494949);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 91, App::SystemInfo);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 137, App::Settings);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 183, App::Terminal);
    }

    fn draw_context_menu(&self, framebuffer: &mut Framebuffer) {
        let x = self.context_menu_x;
        let y = self.context_menu_y;
        framebuffer.fill_rect(x + 4, y + 5, 196, 126, 0x050505);
        framebuffer.fill_rect(x, y, 196, 126, 0x242424);
        framebuffer.fill_rect(x, y, 196, 1, 0x606060);
        framebuffer.draw_text(x + 14, y + 12, "DESKTOP", 0xaaaaaa, 1);
        framebuffer.fill_rect(x + 10, y + 32, 176, 1, 0x484848);
        framebuffer.draw_text(x + 14, y + 44, "Refresh", 0xf0f0f0, 2);
        framebuffer.draw_text(x + 14, y + 72, "System Information", 0xf0f0f0, 1);
        framebuffer.draw_text(x + 14, y + 98, "Settings", 0xf0f0f0, 1);
    }

    fn draw_menu_item(&self, framebuffer: &mut Framebuffer, menu_x: usize, y: usize, app: App) {
        self.draw_app_icon(framebuffer, menu_x + 18, y, app);
        framebuffer.draw_text(menu_x + 86, y + 9, menu_item_title(app), 0xf1f1f1, 2);
        framebuffer.draw_text(menu_x + 86, y + 29, app_card_subtitle(app), 0xb0b0b0, 1);
    }

    fn draw_window(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let w = window.width;
        let h = window.height;
        framebuffer.fill_rect(x + 6, y + 7, w, h, 0x050505);
        framebuffer.fill_rect(x, y, w, h, 0x252525);
        framebuffer.fill_rect(x, y, w, WINDOW_HEADER, 0x303030);
        framebuffer.fill_rect(x, y, w, 2, 0x777777);
        framebuffer.draw_text(x + 18, y + 16, window_title(window.app), 0xf0f4fa, 2);

        let minimize_x = x + w.saturating_sub(66);
        let close_x = x + w.saturating_sub(34);
        framebuffer.fill_rect(minimize_x, y + 10, 24, 22, 0x555555);
        framebuffer.draw_text(minimize_x + 8, y + 18, "-", 0xffffff, 1);
        framebuffer.fill_rect(close_x, y + 10, 24, 22, 0x9b3434);
        framebuffer.draw_text(close_x + 8, y + 18, "X", 0xffffff, 1);

        match window.app {
            App::SystemInfo => {
                framebuffer.draw_text(x + 22, y + 64, "YVANO OS 0.2.0", 0xe8eef8, 2);
                if h >= 340 {
                    framebuffer.draw_text(x + 22, y + 108, "KERNEL", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 130, "RUST NO-STD X86-64 UEFI", 0xe8eef8, 2);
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
            context_menu_open: self.context_menu_open,
            context_menu_position: (self.context_menu_x, self.context_menu_y),
            active_window: self.active_window,
            windows: core::array::from_fn(|index| {
                let window = self.windows[index];
                WindowSnapshot {
                    app: window.app,
                    x: window.x,
                    y: window.y,
                    width: window.width,
                    height: window.height,
                    z: window.z,
                    open: window.open,
                    minimized: window.minimized,
                }
            }),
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
                if pressed & 2 != 0 {
                    self.right_click();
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
                    self.context_menu_open = false;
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

    fn right_click(&mut self) {
        self.menu_open = false;
        let menu_width = 196usize;
        let menu_height = 126usize;
        self.context_menu_x = self.cursor_x.min(self.width.saturating_sub(menu_width));
        self.context_menu_y = self
            .cursor_y
            .min(self.height.saturating_sub(TASKBAR_HEIGHT + menu_height));
        self.context_menu_open = true;
        self.gesture = None;
    }

    fn left_click(&mut self) {
        let x = self.cursor_x;
        let y = self.cursor_y;
        if self.context_menu_open {
            let menu_x = self.context_menu_x;
            let menu_y = self.context_menu_y;
            if (menu_x..menu_x + 196).contains(&x) && (menu_y + 36..menu_y + 126).contains(&y) {
                if (menu_y + 36..menu_y + 68).contains(&y) {
                    self.context_menu_open = false;
                    return;
                }
                let app = if y < menu_y + 96 {
                    Some(App::SystemInfo)
                } else {
                    Some(App::Settings)
                };
                if let Some(app) = app {
                    self.open_app(app);
                }
                self.context_menu_open = false;
                return;
            }
            self.context_menu_open = false;
        }
        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        if y >= taskbar_y {
            let dock_width = 4 * 56 + 3 * 12 + 24;
            let dock_x = self.width.saturating_sub(dock_width) / 2;
            let dock_y = self.height.saturating_sub(TASKBAR_HEIGHT - 4);
            if x >= dock_x + 12 && x < dock_x + dock_width - 12 && y >= dock_y {
                let slot = x.saturating_sub(dock_x + 12) / 68;
                if slot == 0 {
                    self.menu_open = !self.menu_open;
                    return;
                }
                if let Some(app) = app_for_slot(slot - 1)
                    && let Some(index) = self.window_index_for_app(app)
                {
                    self.windows[index].minimized = false;
                    self.raise_window(index);
                    self.menu_open = false;
                    return;
                } else if let Some(app) = app_for_slot(slot - 1) {
                    self.open_app(app);
                    self.menu_open = false;
                    return;
                }
            }
        }

        if self.menu_open {
            let menu_width = 320usize.min(self.width.saturating_sub(24));
            let menu_height = 244usize;
            let menu_x = self.width.saturating_sub(menu_width) / 2;
            let menu_y = self
                .height
                .saturating_sub(TASKBAR_HEIGHT + menu_height + 12);
            if (menu_x..menu_x + menu_width).contains(&x) {
                let app = if (menu_y + 84..menu_y + 130).contains(&y) {
                    Some(App::SystemInfo)
                } else if (menu_y + 130..menu_y + 176).contains(&y) {
                    Some(App::Settings)
                } else if (menu_y + 176..menu_y + 222).contains(&y) {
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
            let step = (self.height.saturating_sub(TASKBAR_HEIGHT + 136 + 64) / 2).clamp(40, 98);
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
        let offset = index * 56;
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
        let already_frontmost = self.active_window == Some(index)
            && self.windows[index].open
            && !self.windows[index].minimized
            && self
                .windows
                .iter()
                .filter(|window| window.open && !window.minimized)
                .all(|window| window.z <= self.windows[index].z);
        if already_frontmost {
            return;
        }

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

fn draw_wallpaper(framebuffer: &mut Framebuffer, width: usize, height: usize) {
    let (clip_left, clip_top, clip_right, clip_bottom) = framebuffer.clip_bounds();
    for y in clip_top..clip_bottom {
        let shade = 20usize + (y.saturating_mul(34) / height.max(1));
        let channel = shade.min(54) as u32;
        let color = (channel << 16) | (channel << 8) | channel;
        framebuffer.fill_rect(clip_left, y, clip_right.saturating_sub(clip_left), 1, color);
    }

    let h = height;
    draw_ridge(
        framebuffer,
        width,
        height,
        [
            h * 58 / 100,
            h * 57 / 100,
            h * 62 / 100,
            h * 59 / 100,
            h * 61 / 100,
            h * 56 / 100,
        ],
        0x292929,
    );
    draw_ridge(
        framebuffer,
        width,
        height,
        [
            h * 68 / 100,
            h * 65 / 100,
            h * 70 / 100,
            h * 66 / 100,
            h * 68 / 100,
            h * 64 / 100,
        ],
        0x202020,
    );
    draw_ridge(
        framebuffer,
        width,
        height,
        [
            h * 82 / 100,
            h * 78 / 100,
            h * 85 / 100,
            h * 81 / 100,
            h * 75 / 100,
            h * 76 / 100,
        ],
        0x111111,
    );
    draw_ridge(
        framebuffer,
        width,
        height,
        [
            h * 86 / 100,
            h * 84 / 100,
            h * 88 / 100,
            h * 85 / 100,
            h * 79 / 100,
            h * 78 / 100,
        ],
        0x050505,
    );
}

fn draw_ridge(
    framebuffer: &mut Framebuffer,
    width: usize,
    height: usize,
    points: [usize; 6],
    color: u32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (clip_left, clip_top, clip_right, clip_bottom) = framebuffer.clip_bounds();
    for x in clip_left..clip_right {
        let scaled = x.saturating_mul(5);
        let segment = (scaled / width).min(4);
        let remainder = scaled.saturating_sub(segment * width);
        let start = points[segment];
        let end = points[segment + 1];
        let y = if end >= start {
            start + (end - start).saturating_mul(remainder) / width
        } else {
            start.saturating_sub(start - end).saturating_add(
                (start - end).saturating_mul(width.saturating_sub(remainder)) / width,
            )
        }
        .min(height.saturating_sub(1));
        let fill_top = y.max(clip_top);
        let fill_bottom = height.min(clip_bottom);
        framebuffer.fill_rect(x, fill_top, 1, fill_bottom.saturating_sub(fill_top), color);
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
        App::SystemInfo => 0x4f9ed1,
        App::Settings => 0x56b58b,
        App::Terminal => 0xd94c58,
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

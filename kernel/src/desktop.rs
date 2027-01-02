//! Framebuffer desktop driven by decoded PS2 events.
//!
//! Applications expose only operations implemented by the kernel. Terminal
//! commands are bounded built-ins; no persistent filesystem is claimed.

use crate::graphics::Framebuffer;
use crate::input::InputEvent;
use crate::notifications::NotificationCenter;
use crate::ramfs::{EntryKind, RamFs};

const TASKBAR_HEIGHT: usize = 74;
const MAX_WINDOWS: usize = 4;
const WINDOW_HEADER: usize = 42;
const MIN_WINDOW_WIDTH: usize = 240;
const MIN_WINDOW_HEIGHT: usize = 170;
const CURSOR_WIDTH: usize = 20;
const CURSOR_HEIGHT: usize = 26;

fn two_digits(value: u8) -> [u8; 2] {
    [b'0' + (value / 10), b'0' + (value % 10)]
}

#[derive(Clone, Copy, PartialEq)]
enum App {
    Files,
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
    maximized: bool,
    restore_x: usize,
    restore_y: usize,
    restore_width: usize,
    restore_height: usize,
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
        maximized: false,
        restore_x: 0,
        restore_y: 0,
        restore_width: 0,
        restore_height: 0,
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
    maximized: bool,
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
    context_menu_kind: u8,
    pub(super) active_window: Option<usize>,
    pub(super) cursor_on_taskbar: bool,
    windows: [WindowSnapshot; MAX_WINDOWS],
    pub(super) open_windows: usize,
    pub(super) minimized_windows: usize,
    pub(super) terminal_len: usize,
    pub(super) terminal_commands: u64,
    pub(super) cursor: (usize, usize),
    pub(super) top_window_position: Option<(usize, usize)>,
    pub(super) top_window_size: Option<(usize, usize)>,
    pub(super) top_window_maximized: Option<bool>,
    pub(super) notification_open: bool,
    notification_len: usize,
    notification_unread: usize,
    pub(super) file_operations: u64,
    current_directory: usize,
    selected_entry: Option<usize>,
    file_preview: Option<usize>,
    pub(super) file_name_editing: bool,
    pub(super) file_name_len: usize,
    clock: Option<crate::rtc::RtcTime>,
    pub(super) turkish_input_chars: u64,
}

impl DesktopSnapshot {
    pub(super) fn interaction_changed(self, other: Self) -> bool {
        self.start_menu_open != other.start_menu_open
            || self.context_menu_open != other.context_menu_open
            || self.context_menu_position != other.context_menu_position
            || self.context_menu_kind != other.context_menu_kind
            || self.active_window != other.active_window
            || self.windows != other.windows
            || self.terminal_len != other.terminal_len
            || self.terminal_commands != other.terminal_commands
            || self.notification_open != other.notification_open
            || self.notification_len != other.notification_len
            || self.notification_unread != other.notification_unread
            || self.file_operations != other.file_operations
            || self.current_directory != other.current_directory
            || self.selected_entry != other.selected_entry
            || self.file_preview != other.file_preview
            || self.file_name_editing != other.file_name_editing
            || self.file_name_len != other.file_name_len
            || self.clock != other.clock
    }
}

#[derive(Clone, Copy)]
pub(super) enum PowerAction {
    Shutdown,
    Reboot,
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
    context_menu_kind: u8,
    context_menu_window: Option<usize>,
    context_menu_app: Option<App>,
    context_menu_file: Option<usize>,
    windows: [Window; MAX_WINDOWS],
    gesture: Option<WindowGesture>,
    active_window: Option<usize>,
    terminal_buffer: [u8; 64],
    terminal_len: usize,
    terminal_output: &'static str,
    terminal_commands: u64,
    power_action: Option<PowerAction>,
    clock: Option<crate::rtc::RtcTime>,
    notifications: NotificationCenter,
    notification_open: bool,
    ramfs: RamFs,
    current_directory: usize,
    selected_entry: Option<usize>,
    file_preview: Option<usize>,
    file_name_editing: bool,
    file_name_buffer: [u8; 32],
    file_name_len: usize,
    editing_entry: Option<usize>,
    file_operations: u64,
    turkish_input_chars: u64,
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
            context_menu_kind: 0,
            context_menu_window: None,
            context_menu_app: None,
            context_menu_file: None,
            windows: [Window::EMPTY; MAX_WINDOWS],
            gesture: None,
            active_window: None,
            terminal_buffer: [0; 64],
            terminal_len: 0,
            terminal_output: "Komutlar için yardim yazın.",
            terminal_commands: 0,
            power_action: None,
            clock: None,
            notifications: {
                let mut center = NotificationCenter::new();
                center.push("YVANO OS baslatildi");
                center
            },
            notification_open: false,
            ramfs: RamFs::new(),
            current_directory: 0,
            selected_entry: None,
            file_preview: None,
            file_name_editing: false,
            file_name_buffer: [0; 32],
            file_name_len: 0,
            editing_entry: None,
            file_operations: 0,
            turkish_input_chars: 0,
        }
    }

    pub(super) fn take_power_action(&mut self) -> Option<PowerAction> {
        self.power_action.take()
    }

    pub(super) fn report_power_action_unavailable(&mut self) {
        self.terminal_output = "Firmware guc istegini tamamlayamadi";
        self.terminal_commands = self.terminal_commands.saturating_add(1);
        self.notifications
            .push("Firmware guc islemini desteklemiyor");
        self.notifications.mark_all_read();
        self.notification_open = true;
    }

    pub(super) fn update_clock(&mut self, time: Option<crate::rtc::RtcTime>) -> bool {
        if self.clock == time {
            return false;
        }

        if self.clock.is_none() && time.is_some() {
            self.notifications.push("Saat/tarih kaynagi hazir");
        } else if self.clock.is_some() && time.is_none() {
            self.notifications.push("RTC saat servisi kullanilamiyor");
        }

        self.clock = time;
        true
    }

    pub(super) fn draw(&self, framebuffer: &mut Framebuffer) {
        self.draw_scene(framebuffer, true);
    }

    /// Recompose only the framebuffer regions affected by a state transition.
    /// Every damaged region is rebuilt from the wallpaper upwards so window
    /// stacking, rounded shadows and overlays remain visually consistent.
    pub(super) fn redraw_changes(
        &self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> bool {
        let no_visual_change = before == after
            || (!before.interaction_changed(after) && before.cursor == after.cursor);
        if no_visual_change {
            return false;
        }

        if self.redraw_window_move(framebuffer, before, after) {
            return true;
        }
        if self.redraw_window_raise(framebuffer, before, after) {
            return false;
        }

        let mut damage: [Option<DamageRect>; 24] = [None; 24];
        let cursor_changed = before.cursor != after.cursor;
        let mut taskbar_changed = before.active_window != after.active_window
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.clock != after.clock
            || before.notification_unread != after.notification_unread
            || before.notification_len != after.notification_len;

        if cursor_changed {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: before.cursor.0,
                    y: before.cursor.1,
                    width: CURSOR_WIDTH,
                    height: CURSOR_HEIGHT,
                },
            );
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: after.cursor.0,
                    y: after.cursor.1,
                    width: CURSOR_WIDTH,
                    height: CURSOR_HEIGHT,
                },
            );

            // Redraw only the old/new hover controls. Moving across an empty
            // part of the taskbar must not repaint the entire bottom panel.
            let old_hover = self.taskbar_hover_bounds(before.cursor.0, before.cursor.1);
            let new_hover = self.taskbar_hover_bounds(after.cursor.0, after.cursor.1);
            if old_hover != new_hover {
                if let Some(bounds) = old_hover {
                    Self::push_damage(&mut damage, bounds);
                }
                if let Some(bounds) = new_hover {
                    Self::push_damage(&mut damage, bounds);
                }
            }

            // Hover feedback is limited to the actual interactive surface:
            // the taskbar, a window title bar, or the open launcher.
            for window in self
                .windows
                .iter()
                .filter(|window| window.open && !window.minimized)
            {
                let in_old_header = before.cursor.0 >= window.x
                    && before.cursor.0 < window.x.saturating_add(window.width)
                    && before.cursor.1 >= window.y
                    && before.cursor.1 < window.y.saturating_add(WINDOW_HEADER);
                let in_new_header = after.cursor.0 >= window.x
                    && after.cursor.0 < window.x.saturating_add(window.width)
                    && after.cursor.1 >= window.y
                    && after.cursor.1 < window.y.saturating_add(WINDOW_HEADER);
                if in_old_header || in_new_header {
                    Self::push_damage(
                        &mut damage,
                        Self::window_damage(WindowSnapshot {
                            app: window.app,
                            x: window.x,
                            y: window.y,
                            width: window.width,
                            height: WINDOW_HEADER,
                            z: window.z,
                            open: true,
                            minimized: false,
                            maximized: window.maximized,
                        }),
                    );
                }
            }
            if self.menu_open {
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
            // The launcher has an active visual state. Repaint its own surface
            // as well so closing Start away from the button cannot leave a
            // stale highlighted icon behind.
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: 58,
                    y: self.height.saturating_sub(TASKBAR_HEIGHT) + 11,
                    width: 52,
                    height: 52,
                },
            );
        }

        let context_menu_changed = before.context_menu_open != after.context_menu_open
            || before.context_menu_position != after.context_menu_position
            || before.context_menu_kind != after.context_menu_kind;
        if context_menu_changed {
            if before.context_menu_open {
                Self::push_damage(
                    &mut damage,
                    self.context_menu_bounds(
                        before.context_menu_position,
                        before.context_menu_kind,
                    ),
                );
            }
            if after.context_menu_open {
                Self::push_damage(
                    &mut damage,
                    self.context_menu_bounds(after.context_menu_position, after.context_menu_kind),
                );
            }
        }

        let notification_changed = before.notification_open != after.notification_open
            || before.notification_len != after.notification_len
            || before.notification_unread != after.notification_unread;
        if notification_changed {
            if before.notification_open {
                let (x, y, width, height) = self.notification_bounds();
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
            if after.notification_open {
                let (x, y, width, height) = self.notification_bounds();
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
        }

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

        let terminal_changed = before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands;

        if terminal_changed
            && let Some(index) = self.active_window
            && self.windows[index].open
            && !self.windows[index].minimized
            && self.windows[index].app == App::Terminal
        {
            let window = self.windows[index];
            // Ordinary typing changes only the input row. Executing a command
            // also changes the output row, so repaint only the console surface.
            let console_changed = before.terminal_commands != after.terminal_commands;
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: window.x.saturating_add(18),
                    y: window
                        .y
                        .saturating_add(if console_changed { 86 } else { 120 }),
                    width: window.width.saturating_sub(36),
                    height: if console_changed { 66 } else { 34 },
                },
            );
        }

        let file_manager_content_changed = before.file_operations != after.file_operations
            || before.current_directory != after.current_directory
            || before.selected_entry != after.selected_entry
            || before.file_preview != after.file_preview;
        let file_name_mode_changed = before.file_name_editing != after.file_name_editing;
        let file_name_text_changed = before.file_name_editing
            && after.file_name_editing
            && before.file_name_len != after.file_name_len;

        if (file_manager_content_changed || file_name_mode_changed || file_name_text_changed)
            && let Some(index) = self.active_window
            && self.windows[index].open
            && !self.windows[index].minimized
            && self.windows[index].app == App::Files
        {
            let window = self.windows[index];
            if file_manager_content_changed {
                // Directory/list/preview changes alter the full file surface.
                Self::push_damage(
                    &mut damage,
                    DamageRect {
                        x: window.x,
                        y: window.y,
                        width: window.width.saturating_add(7),
                        height: window.height.saturating_add(8),
                    },
                );
            } else if file_name_mode_changed {
                // Entering or leaving rename mode changes the toolbar layout.
                Self::push_damage(
                    &mut damage,
                    DamageRect {
                        x: window.x.saturating_add(14),
                        y: window.y.saturating_add(52),
                        width: window.width.saturating_sub(28),
                        height: 40,
                    },
                );
            } else {
                // Keystrokes while renaming repaint only the editable name box.
                Self::push_damage(
                    &mut damage,
                    DamageRect {
                        x: window.x.saturating_add(264),
                        y: window.y.saturating_add(57),
                        width: window.width.saturating_sub(390),
                        height: 30,
                    },
                );
            }
        }

        if taskbar_changed {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: 0,
                    y: self.height.saturating_sub(TASKBAR_HEIGHT),
                    width: self.width,
                    height: TASKBAR_HEIGHT,
                },
            );
        }

        for rect in damage.into_iter().flatten() {
            framebuffer.set_clip(rect.x, rect.y, rect.width, rect.height);
            self.draw_scene(framebuffer, false);
        }

        framebuffer.clear_clip();
        self.draw_cursor(framebuffer);
        false
    }

    fn redraw_taskbar(&self, framebuffer: &mut Framebuffer) {
        framebuffer.set_clip(
            0,
            self.height.saturating_sub(TASKBAR_HEIGHT),
            self.width,
            TASKBAR_HEIGHT,
        );
        self.draw_taskbar(framebuffer);
        framebuffer.clear_clip();
    }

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
            || before.notification_open
            || after.notification_open
            || before.context_menu_position != after.context_menu_position
            || before.active_window == after.active_window
            || before.cursor != after.cursor
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands
            || before.notification_len != after.notification_len
            || before.notification_unread != after.notification_unread
            || before.file_operations != after.file_operations
            || before.current_directory != after.current_directory
            || before.selected_entry != after.selected_entry
            || before.file_preview != after.file_preview
            || before.file_name_editing != after.file_name_editing
            || before.file_name_len != after.file_name_len
            || before.clock != after.clock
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
                || old.maximized != new.maximized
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
        self.redraw_window_shadow_gaps(framebuffer, window);
        framebuffer.clear_clip();
        self.redraw_taskbar(framebuffer);
        framebuffer.clear_clip();
        self.draw_cursor(framebuffer);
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
            || before.notification_open
            || after.notification_open
            || before.context_menu_position != after.context_menu_position
            || before.active_window != after.active_window
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.terminal_len != after.terminal_len
            || before.terminal_commands != after.terminal_commands
            || before.notification_len != after.notification_len
            || before.notification_unread != after.notification_unread
            || before.file_operations != after.file_operations
            || before.current_directory != after.current_directory
            || before.selected_entry != after.selected_entry
            || before.file_preview != after.file_preview
            || before.file_name_editing != after.file_name_editing
            || before.file_name_len != after.file_name_len
            || before.clock != after.clock
            || before.top_window_size != after.top_window_size
            || before.cursor.1 >= self.height.saturating_sub(TASKBAR_HEIGHT)
            || after.cursor.1 >= self.height.saturating_sub(TASKBAR_HEIGHT)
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
                || old.maximized != new.maximized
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

        // Only the topmost opaque window can use the paint-new-first path.
        // Otherwise a higher window could be damaged by the fast repaint.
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
        let left = old_bounds
            .x
            .min(new_bounds.x)
            .min(before.cursor.0)
            .min(after.cursor.0);
        let top = old_bounds
            .y
            .min(new_bounds.y)
            .min(before.cursor.1)
            .min(after.cursor.1);
        let right = old_bounds
            .x
            .saturating_add(old_bounds.width)
            .max(new_bounds.x.saturating_add(new_bounds.width))
            .max(before.cursor.0.saturating_add(CURSOR_WIDTH))
            .max(after.cursor.0.saturating_add(CURSOR_WIDTH));
        let bottom = old_bounds
            .y
            .saturating_add(old_bounds.height)
            .max(new_bounds.y.saturating_add(new_bounds.height))
            .max(before.cursor.1.saturating_add(CURSOR_HEIGHT))
            .max(after.cursor.1.saturating_add(CURSOR_HEIGHT));

        // Recompose the complete old/new window union and both cursor footprints
        // in one clipped scene pass. This avoids a sequence of partially visible
        // intermediate surfaces during fast direct-framebuffer dragging.
        framebuffer.set_clip(
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        );
        self.draw_scene(framebuffer, false);
        framebuffer.clear_clip();
        self.draw_cursor(framebuffer);
        true
    }

    fn push_damage(damage: &mut [Option<DamageRect>; 24], mut rect: DamageRect) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }

        // Merge overlapping/touching areas so each pixel is recomposited once.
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
        // The body starts at (x, y); its shadow extends exactly 7 px right
        // and 8 px down. Keep the damage bounds tight so one-pixel overlaps
        // cannot preserve a stale edge from the previous window position.
        DamageRect {
            x: window.x,
            y: window.y,
            width: window.width.saturating_add(7),
            height: window.height.saturating_add(8),
        }
    }

    fn redraw_window_shadow_gaps(&self, framebuffer: &mut Framebuffer, window: WindowSnapshot) {
        // draw_window paints an opaque body plus a lower-right shadow. The
        // top-right and bottom-left corners of its bounding box are transparent;
        // recompose only those small corners so old overlapping pixels cannot
        // survive a move or focus change.
        let gaps = [
            DamageRect {
                x: window.x.saturating_add(window.width),
                y: window.y,
                width: 7,
                height: 8,
            },
            DamageRect {
                x: window.x,
                y: window.y.saturating_add(window.height),
                width: 7,
                height: 8,
            },
        ];

        for gap in gaps {
            framebuffer.set_clip(gap.x, gap.y, gap.width, gap.height);
            self.draw_scene(framebuffer, false);
        }
        framebuffer.clear_clip();
    }

    fn start_menu_geometry(&self) -> (usize, usize, usize, usize) {
        let width = 320usize.min(self.width.saturating_sub(24));
        let height = 300usize;
        // Align the launcher with the Start button instead of centering it.
        let x = 58usize.min(self.width.saturating_sub(width));
        let y = self.height.saturating_sub(TASKBAR_HEIGHT + height + 12);
        (x, y, width, height)
    }

    fn start_menu_bounds(&self) -> (usize, usize, usize, usize) {
        let (x, y, width, height) = self.start_menu_geometry();
        (x, y, width.saturating_add(7), height.saturating_add(8))
    }

    fn context_menu_bounds(&self, position: (usize, usize), kind: u8) -> DamageRect {
        let height = if kind == 2 || kind == 3 { 160 } else { 132 };
        DamageRect {
            x: position.0,
            y: position.1,
            width: 210,
            height: height + 6,
        }
    }

    fn notification_bounds(&self) -> (usize, usize, usize, usize) {
        let width = 308usize.min(self.width.saturating_sub(24));
        let height = 252usize.min(self.height.saturating_sub(TASKBAR_HEIGHT + 20));
        let x = self.width.saturating_sub(width + 16);
        let y = self.height.saturating_sub(TASKBAR_HEIGHT + height + 12);
        (x, y, width.saturating_add(6), height.saturating_add(7))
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
        if self.notification_open {
            self.draw_notifications(framebuffer);
        }
        if include_cursor {
            self.draw_cursor(framebuffer);
        }
    }

    fn draw_top_status(&self, framebuffer: &mut Framebuffer) {
        let label = "YVANO OS  -  MASAÜSTÜ";
        let x = self.width.saturating_sub(label.chars().count() * 12) / 2;
        framebuffer.draw_text(x, 9, label, 0xf0f0f0, 2);
    }

    fn draw_app_icon(&self, framebuffer: &mut Framebuffer, x: usize, y: usize, app: App) {
        // Consistent graphite glass tile; each foreground glyph is composed
        // from anti-aliased rounded surfaces and vector strokes.
        framebuffer.fill_rounded_rect(x + 2, y + 2, 48, 48, 12, 0x101a29);
        framebuffer.fill_rounded_rect(x + 3, y + 3, 46, 46, 11, 0x1b2b40);
        match app {
            App::Files => {
                framebuffer.fill_rounded_rect(x + 9, y + 17, 34, 25, 5, 0x367fce);
                framebuffer.fill_rounded_rect(x + 10, y + 12, 19, 10, 4, 0x8bc1fa);
                framebuffer.fill_rounded_rect(x + 11, y + 20, 31, 18, 4, 0x4b99e8);
                framebuffer.fill_rounded_rect(x + 14, y + 23, 25, 10, 3, 0x9bcaff);
                framebuffer.draw_line(
                    (x + 14) as f32,
                    (y + 35) as f32,
                    (x + 38) as f32,
                    (y + 35) as f32,
                    1.1,
                    0xd4e8ff,
                );
            }
            App::SystemInfo => {
                // A slim monitor silhouette with a highlighted glass surface.
                framebuffer.fill_rounded_rect(x + 8, y + 8, 36, 29, 7, 0xc6d8ee);
                framebuffer.fill_rounded_rect(x + 11, y + 11, 30, 23, 5, 0x2f639d);
                framebuffer.fill_rounded_rect(x + 14, y + 14, 24, 16, 3, 0x8fc4f2);
                framebuffer.draw_line(
                    (x + 26) as f32,
                    (y + 37) as f32,
                    (x + 26) as f32,
                    (y + 42) as f32,
                    2.4,
                    0xc6d8ee,
                );
                framebuffer.draw_line(
                    (x + 19) as f32,
                    (y + 43) as f32,
                    (x + 33) as f32,
                    (y + 43) as f32,
                    2.4,
                    0xc6d8ee,
                );
                framebuffer.draw_line(
                    (x + 15) as f32,
                    (y + 17) as f32,
                    (x + 30) as f32,
                    (y + 17) as f32,
                    1.0,
                    0xd8ebff,
                );
            }
            App::Settings => {
                // Eight softly capped teeth around a circular gear hub.
                let center_x = x as f32 + 26.0;
                let center_y = y as f32 + 26.0;
                let gear = 0xc7d6e8;
                let teeth = [
                    (26.0, 8.0, 26.0, 14.0),
                    (38.0, 14.0, 34.0, 18.0),
                    (44.0, 26.0, 38.0, 26.0),
                    (38.0, 38.0, 34.0, 34.0),
                    (26.0, 44.0, 26.0, 38.0),
                    (14.0, 38.0, 18.0, 34.0),
                    (8.0, 26.0, 14.0, 26.0),
                    (14.0, 14.0, 18.0, 18.0),
                ];
                for (start_x, start_y, end_x, end_y) in teeth {
                    framebuffer.draw_line(
                        x as f32 + start_x,
                        y as f32 + start_y,
                        x as f32 + end_x,
                        y as f32 + end_y,
                        4.8,
                        gear,
                    );
                }
                framebuffer.fill_circle(center_x, center_y, 11.0, gear);
                framebuffer.fill_circle(center_x, center_y, 6.0, 0x20334b);
                framebuffer.fill_circle(center_x, center_y, 2.6, 0xe5eef9);
            }
            App::Terminal => {
                framebuffer.fill_rounded_rect(x + 7, y + 8, 38, 36, 9, 0x9fb7d3);
                framebuffer.fill_rounded_rect(x + 10, y + 11, 32, 30, 7, 0x101c2c);
                framebuffer.draw_line(
                    (x + 17) as f32,
                    (y + 20) as f32,
                    (x + 23) as f32,
                    (y + 26) as f32,
                    2.6,
                    0xf0f5fc,
                );
                framebuffer.draw_line(
                    (x + 23) as f32,
                    (y + 26) as f32,
                    (x + 17) as f32,
                    (y + 32) as f32,
                    2.6,
                    0xf0f5fc,
                );
                framebuffer.draw_line(
                    (x + 27) as f32,
                    (y + 32) as f32,
                    (x + 35) as f32,
                    (y + 32) as f32,
                    2.2,
                    0x86b6f3,
                );
            }
        }
    }

    fn taskbar_app_x(&self, slot: usize) -> usize {
        self.width / 2 - 136 + slot * 72
    }

    fn taskbar_hover_bounds(&self, x: usize, y: usize) -> Option<DamageRect> {
        let bar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        let control_y = bar_y + 11;
        if y < bar_y {
            return None;
        }

        if (58..110).contains(&x) && (control_y..control_y + 52).contains(&y) {
            return Some(DamageRect {
                x: 58,
                y: control_y,
                width: 52,
                height: 52,
            });
        }

        for slot in 0..3 {
            let app_x = self.taskbar_app_x(slot);
            if (app_x.saturating_sub(5)..app_x.saturating_add(57)).contains(&x)
                && (control_y.saturating_sub(4)..control_y.saturating_add(56)).contains(&y)
            {
                return Some(DamageRect {
                    x: app_x.saturating_sub(4),
                    y: control_y.saturating_sub(3),
                    width: 58,
                    height: 58,
                });
            }
        }

        let bell_x = self.width.saturating_sub(46);
        let bell_y = control_y + 9;
        if (bell_x.saturating_sub(5)..bell_x.saturating_add(38)).contains(&x)
            && (bell_y.saturating_sub(5)..bell_y.saturating_add(38)).contains(&y)
        {
            return Some(DamageRect {
                x: bell_x.saturating_sub(5),
                y: bell_y.saturating_sub(5),
                width: 38,
                height: 38,
            });
        }

        None
    }

    fn draw_taskbar(&self, framebuffer: &mut Framebuffer) {
        let bar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        framebuffer.fill_rounded_rect(
            8,
            bar_y + 3,
            self.width.saturating_sub(16),
            TASKBAR_HEIGHT - 6,
            18,
            0x050911,
        );
        framebuffer.fill_rounded_rect(
            4,
            bar_y,
            self.width.saturating_sub(8),
            TASKBAR_HEIGHT - 6,
            18,
            0x0b111b,
        );
        framebuffer.fill_rect(26, bar_y + 1, self.width.saturating_sub(52), 1, 0x26354a);

        // Left launcher and search group.
        let launcher_x = 58;
        let control_y = bar_y + 11;
        let launcher_hover = self.cursor_x >= launcher_x
            && self.cursor_x < launcher_x + 52
            && self.cursor_y >= control_y
            && self.cursor_y < control_y + 52;
        // YVANO's launcher uses a compact shield-and-monogram mark. The
        // layered rounded-square surface is designed as a native app icon;
        // the emblem itself is drawn with the supersampled vector primitives.
        let launcher_active = self.menu_open;
        let launcher_emphasis = launcher_hover || launcher_active;
        framebuffer.fill_rounded_rect(
            launcher_x.saturating_sub(1),
            control_y + 1,
            54,
            54,
            17,
            0x050a12,
        );
        framebuffer.fill_rounded_rect(
            launcher_x,
            control_y,
            52,
            52,
            16,
            if launcher_emphasis {
                0x729ac8
            } else {
                0x344d6b
            },
        );
        framebuffer.fill_rounded_rect(
            launcher_x + 1,
            control_y + 1,
            50,
            50,
            15,
            if launcher_active { 0x182b43 } else { 0x111d2d },
        );
        framebuffer.fill_rounded_rect(
            launcher_x + 3,
            control_y + 3,
            46,
            46,
            13,
            if launcher_emphasis {
                0x203e60
            } else {
                0x192f49
            },
        );
        framebuffer.fill_rounded_rect(
            launcher_x + 8,
            control_y + 6,
            36,
            2,
            1,
            if launcher_emphasis {
                0x567da8
            } else {
                0x314d6c
            },
        );

        // Fine shield outline: a distinctive silhouette around the Y mark.
        let shield = [
            ((launcher_x + 14) as f32, (control_y + 16) as f32),
            ((launcher_x + 26) as f32, (control_y + 10) as f32),
            ((launcher_x + 38) as f32, (control_y + 16) as f32),
            ((launcher_x + 36) as f32, (control_y + 32) as f32),
            ((launcher_x + 26) as f32, (control_y + 42) as f32),
            ((launcher_x + 16) as f32, (control_y + 32) as f32),
            ((launcher_x + 14) as f32, (control_y + 16) as f32),
        ];
        for edge in shield.windows(2) {
            framebuffer.draw_line(
                edge[0].0,
                edge[0].1,
                edge[1].0,
                edge[1].1,
                1.25,
                if launcher_emphasis {
                    0x8db7e7
                } else {
                    0x59789d
                },
            );
        }

        // A custom Y monogram with softly joined strokes and a brighter stem.
        framebuffer.draw_line(
            (launcher_x + 17) as f32,
            (control_y + 17) as f32,
            (launcher_x + 26) as f32,
            (control_y + 27) as f32,
            4.6,
            0xc6e0ff,
        );
        framebuffer.draw_line(
            (launcher_x + 35) as f32,
            (control_y + 17) as f32,
            (launcher_x + 26) as f32,
            (control_y + 27) as f32,
            4.6,
            0x9fc9f8,
        );
        framebuffer.draw_line(
            (launcher_x + 26) as f32,
            (control_y + 27) as f32,
            (launcher_x + 26) as f32,
            (control_y + 39) as f32,
            4.8,
            0xf1f6ff,
        );
        framebuffer.fill_circle(
            (launcher_x + 26) as f32,
            (control_y + 27) as f32,
            2.0,
            0xf8fbff,
        );

        let search_x = 130;
        let search_width = 320usize.min((self.width / 2).saturating_sub(274));
        // Search is intentionally a visual placeholder in this MVP: no hover
        // state, click action or menu shortcut is attached to this surface.
        framebuffer.fill_rounded_rect(search_x, control_y, search_width, 52, 26, 0x26384e);
        framebuffer.fill_rounded_rect(
            search_x + 1,
            control_y + 1,
            search_width.saturating_sub(2),
            50,
            25,
            0x142235,
        );
        framebuffer.fill_rounded_rect(search_x + 19, control_y + 15, 16, 16, 8, 0xb8cde8);
        framebuffer.fill_rounded_rect(search_x + 22, control_y + 18, 10, 10, 5, 0x142235);
        framebuffer.draw_line(
            (search_x + 32) as f32,
            (control_y + 29) as f32,
            (search_x + 39) as f32,
            (control_y + 36) as f32,
            2.4,
            0xb8cde8,
        );
        framebuffer.draw_text(search_x + 50, control_y + 19, "Ara...", 0xaab8cc, 1);
        framebuffer.fill_rect(475, bar_y + 15, 1, 44, 0x46556a);

        // Centered application group.
        for slot in 0..3 {
            let app = dock_app_for_slot(slot).unwrap();
            let x = self.taskbar_app_x(slot);
            let hovered = self.cursor_x >= x.saturating_sub(5)
                && self.cursor_x < x + 57
                && self.cursor_y >= control_y.saturating_sub(4)
                && self.cursor_y < control_y + 56;
            if hovered {
                framebuffer.fill_rounded_rect(
                    x.saturating_sub(4),
                    control_y - 3,
                    58,
                    58,
                    14,
                    0x26364b,
                );
            }
            self.draw_app_icon(framebuffer, x, control_y, app);

            if let Some(index) = self.window_index_for_app(app) {
                let window = &self.windows[index];
                let marker = if self.active_window == Some(index) && !window.minimized {
                    0x9db8ed
                } else {
                    0x69788d
                };
                framebuffer.fill_rect(x + 18, bar_y + 66, 16, 2, marker);
            }
        }

        // System tray: network, volume, battery, clock and notifications.
        let tray_divider_x = self.width.saturating_sub(292);
        framebuffer.fill_rect(tray_divider_x, bar_y + 15, 1, 44, 0x46556a);

        let wifi_x = self.width.saturating_sub(270);
        // Wi-Fi hardware is not implemented yet. The muted, smoothly drawn
        // signal mark and explicit status keep the tray truthful.
        let unavailable_network = 0x8c9bb0;
        framebuffer.draw_line(
            (wifi_x + 4) as f32,
            (control_y + 18) as f32,
            (wifi_x + 14) as f32,
            (control_y + 10) as f32,
            2.0,
            unavailable_network,
        );
        framebuffer.draw_line(
            (wifi_x + 14) as f32,
            (control_y + 10) as f32,
            (wifi_x + 24) as f32,
            (control_y + 18) as f32,
            2.0,
            unavailable_network,
        );
        framebuffer.draw_line(
            (wifi_x + 8) as f32,
            (control_y + 23) as f32,
            (wifi_x + 14) as f32,
            (control_y + 18) as f32,
            2.0,
            unavailable_network,
        );
        framebuffer.draw_line(
            (wifi_x + 14) as f32,
            (control_y + 18) as f32,
            (wifi_x + 20) as f32,
            (control_y + 23) as f32,
            2.0,
            unavailable_network,
        );
        framebuffer.fill_rounded_rect(wifi_x + 12, control_y + 27, 4, 4, 2, unavailable_network);
        framebuffer.draw_text(wifi_x + 3, control_y + 39, "YOK", 0xd6ad80, 1);

        let volume_x = self.width.saturating_sub(232);
        framebuffer.fill_rounded_rect(volume_x + 3, control_y + 21, 7, 11, 2, 0xb8c7dc);
        framebuffer.draw_line(
            (volume_x + 9) as f32,
            (control_y + 21) as f32,
            (volume_x + 17) as f32,
            (control_y + 15) as f32,
            2.2,
            0xb8c7dc,
        );
        framebuffer.draw_line(
            (volume_x + 17) as f32,
            (control_y + 15) as f32,
            (volume_x + 17) as f32,
            (control_y + 37) as f32,
            2.2,
            0xb8c7dc,
        );
        framebuffer.draw_line(
            (volume_x + 17) as f32,
            (control_y + 37) as f32,
            (volume_x + 9) as f32,
            (control_y + 31) as f32,
            2.2,
            0xb8c7dc,
        );
        framebuffer.draw_line(
            (volume_x + 21) as f32,
            (control_y + 21) as f32,
            (volume_x + 25) as f32,
            (control_y + 26) as f32,
            1.7,
            0x8fa4c2,
        );
        framebuffer.draw_line(
            (volume_x + 25) as f32,
            (control_y + 26) as f32,
            (volume_x + 21) as f32,
            (control_y + 31) as f32,
            1.7,
            0x8fa4c2,
        );

        let battery_x = self.width.saturating_sub(194);
        framebuffer.fill_rounded_rect(battery_x + 3, control_y + 18, 23, 16, 4, 0xb8c7dc);
        framebuffer.fill_rounded_rect(battery_x + 5, control_y + 20, 19, 12, 2, 0x26364a);
        framebuffer.fill_rounded_rect(battery_x + 24, control_y + 22, 3, 8, 2, 0xb8c7dc);
        framebuffer.fill_rounded_rect(battery_x + 7, control_y + 22, 12, 8, 2, 0x85bd9b);

        if let Some(time) = self.clock {
            let hour = two_digits(time.hour);
            let minute = two_digits(time.minute);
            let day = two_digits(time.day);
            let month = two_digits(time.month);
            let year = [
                b'0' + ((time.year / 1000) % 10) as u8,
                b'0' + ((time.year / 100) % 10) as u8,
                b'0' + ((time.year / 10) % 10) as u8,
                b'0' + (time.year % 10) as u8,
            ];
            let clock_text = [hour[0], hour[1], b':', minute[0], minute[1]];
            let date_text = [
                day[0], day[1], b'.', month[0], month[1], b'.', year[0], year[1], year[2], year[3],
            ];
            if let (Ok(clock_text), Ok(date_text)) = (
                core::str::from_utf8(&clock_text),
                core::str::from_utf8(&date_text),
            ) {
                let clock_x = self.width.saturating_sub(146);
                framebuffer.draw_text(clock_x, control_y + 10, clock_text, 0xf2f5fb, 2);
                framebuffer.draw_text(clock_x, control_y + 32, date_text, 0xaab8cc, 1);
            }
        }

        let bell_x = self.width.saturating_sub(46);
        let bell_y = control_y + 9;
        let bell_hover = self.cursor_x >= bell_x.saturating_sub(5)
            && self.cursor_x < bell_x + 38
            && self.cursor_y >= bell_y.saturating_sub(5)
            && self.cursor_y < bell_y + 38;
        if bell_hover || self.notification_open {
            framebuffer.fill_rounded_rect(
                bell_x.saturating_sub(5),
                bell_y.saturating_sub(5),
                38,
                38,
                12,
                0x34465f,
            );
        }
        let bell_color = 0xbecbe0;
        framebuffer.draw_line(
            (bell_x + 7) as f32,
            (bell_y + 23) as f32,
            (bell_x + 10) as f32,
            (bell_y + 13) as f32,
            2.2,
            bell_color,
        );
        framebuffer.draw_line(
            (bell_x + 10) as f32,
            (bell_y + 13) as f32,
            (bell_x + 15) as f32,
            (bell_y + 9) as f32,
            2.2,
            bell_color,
        );
        framebuffer.draw_line(
            (bell_x + 15) as f32,
            (bell_y + 9) as f32,
            (bell_x + 20) as f32,
            (bell_y + 13) as f32,
            2.2,
            bell_color,
        );
        framebuffer.draw_line(
            (bell_x + 20) as f32,
            (bell_y + 13) as f32,
            (bell_x + 23) as f32,
            (bell_y + 23) as f32,
            2.2,
            bell_color,
        );
        framebuffer.draw_line(
            (bell_x + 7) as f32,
            (bell_y + 23) as f32,
            (bell_x + 23) as f32,
            (bell_y + 23) as f32,
            2.2,
            bell_color,
        );
        framebuffer.fill_rounded_rect(bell_x + 11, bell_y + 25, 8, 4, 2, bell_color);
        if self.notifications.unread_count() > 0 {
            framebuffer.fill_rounded_rect(bell_x + 23, bell_y + 3, 7, 7, 4, 0xd95d68);
        }
    }

    fn draw_notifications(&self, framebuffer: &mut Framebuffer) {
        let panel_width = 308usize.min(self.width.saturating_sub(24));
        let panel_height = 252usize.min(self.height.saturating_sub(TASKBAR_HEIGHT + 20));
        let x = self.width.saturating_sub(panel_width + 16);
        let y = self
            .height
            .saturating_sub(TASKBAR_HEIGHT + panel_height + 12);

        framebuffer.fill_rounded_rect(x + 6, y + 7, panel_width, panel_height, 16, 0x070a10);
        framebuffer.fill_rounded_rect(x, y, panel_width, panel_height, 16, 0x202a38);
        framebuffer.fill_rounded_rect(x + 1, y + 1, panel_width - 2, 3, 2, 0x6687bd);
        framebuffer.draw_text(x + 18, y + 14, "BILDIRIMLER", 0xf0f4fa, 2);
        framebuffer.draw_text(
            x + panel_width.saturating_sub(82),
            y + 18,
            "TEMIZLE",
            0xaec1df,
            1,
        );
        framebuffer.fill_rect(x + 14, y + 42, panel_width - 28, 1, 0x46556a);

        if self.notifications.len() == 0 {
            framebuffer.draw_text(x + 18, y + 92, "Yeni bildirim yok", 0xb4c2d5, 1);
        } else {
            for index in 0..self.notifications.len().min(5) {
                let row_y = y + 54 + index * 34;
                if let Some(notification) = self.notifications.get(index) {
                    if notification.unread {
                        framebuffer.fill_rect(x + 16, row_y + 2, 3, 22, 0x7595f5);
                    }
                    framebuffer.draw_text(x + 26, row_y + 5, notification.message, 0xe8eef8, 1);
                    framebuffer.fill_rect(x + 16, row_y + 30, panel_width - 32, 1, 0x2b394c);
                }
            }
        }

        framebuffer.fill_rect(x + 14, y + panel_height - 34, panel_width - 28, 1, 0x46556a);
        framebuffer.draw_text(x + 18, y + panel_height - 25, "Tumunu temizle", 0x9fb5d7, 1);
    }

    fn draw_file_manager(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let width = window.width;
        let height = window.height;

        framebuffer.fill_rounded_rect(x + 14, y + 52, width.saturating_sub(28), 40, 8, 0x1b2635);
        let button_y = y + 57;
        framebuffer.fill_rounded_rect(x + 20, button_y, 116, 30, 8, 0x344b70);
        framebuffer.draw_text(x + 32, button_y + 10, "Yeni klasor", 0xf0f4fa, 1);
        framebuffer.fill_rounded_rect(x + 144, button_y, 104, 30, 8, 0x344b70);
        framebuffer.draw_text(x + 155, button_y + 10, "Yeni dosya", 0xf0f4fa, 1);
        framebuffer.fill_rounded_rect(width + x - 108, button_y, 88, 30, 8, 0x2b394c);
        framebuffer.draw_text(width + x - 91, button_y + 10, "Yukari", 0xb8c7dc, 1);

        if self.file_name_editing {
            framebuffer.fill_rounded_rect(
                x + 264,
                button_y,
                width.saturating_sub(390),
                30,
                7,
                0x101722,
            );
            let name =
                core::str::from_utf8(&self.file_name_buffer[..self.file_name_len]).unwrap_or("");
            framebuffer.draw_text(x + 274, button_y + 10, name, 0xf0f4fa, 1);
            framebuffer.draw_text(
                x + width.saturating_sub(126),
                button_y + 10,
                "ENTER",
                0x9fb5d7,
                1,
            );
        } else if let Some(entry) = self.file_preview {
            framebuffer.draw_text(x + 22, y + 110, "DOSYA ICERIGI", 0x9fb5d7, 1);
            framebuffer.fill_rounded_rect(
                x + 18,
                y + 132,
                width.saturating_sub(36),
                height.saturating_sub(154),
                10,
                0x111923,
            );
            if let Some(content) = self.ramfs.content(entry) {
                framebuffer.draw_text(x + 30, y + 148, content, 0xe8eef8, 1);
            }
            framebuffer.draw_text(
                x + 22,
                y + height.saturating_sub(38),
                "Listeye donmek icin Yukari",
                0xaab8cc,
                1,
            );
        } else {
            framebuffer.draw_text(x + 22, y + 104, "AD", 0x91a6c4, 1);
            framebuffer.draw_text(x + width.saturating_sub(150), y + 104, "TUR", 0x91a6c4, 1);
            framebuffer.fill_rect(x + 18, y + 122, width.saturating_sub(36), 1, 0x46556a);

            let count = self.ramfs.child_count(self.current_directory);
            if count == 0 {
                framebuffer.draw_text(x + 28, y + 148, "Bu klasor bos", 0xaab8cc, 1);
            }

            for row in 0..count.min(12) {
                let Some(entry) = self.ramfs.child_at(self.current_directory, row) else {
                    continue;
                };
                let row_y = y + 130 + row * 30;
                if self.selected_entry == Some(entry) {
                    framebuffer.fill_rounded_rect(
                        x + 18,
                        row_y,
                        width.saturating_sub(36),
                        28,
                        7,
                        0x2b3b52,
                    );
                } else if self.cursor_x >= x + 18
                    && self.cursor_x < x + width.saturating_sub(18)
                    && self.cursor_y >= row_y
                    && self.cursor_y < row_y + 28
                {
                    framebuffer.fill_rounded_rect(
                        x + 18,
                        row_y,
                        width.saturating_sub(36),
                        28,
                        7,
                        0x253347,
                    );
                }

                let is_directory = self.ramfs.kind(entry) == Some(EntryKind::Directory);
                let icon_color = if is_directory { 0xe4b85d } else { 0x8da9cf };
                framebuffer.fill_rounded_rect(x + 28, row_y + 7, 18, 14, 3, icon_color);
                if is_directory {
                    framebuffer.fill_rounded_rect(x + 30, row_y + 4, 9, 5, 2, 0xf0cd7b);
                } else {
                    framebuffer.fill_rect(x + 31, row_y + 10, 12, 1, 0x253347);
                }

                if let Some(name) = self.ramfs.name(entry) {
                    framebuffer.draw_text(x + 56, row_y + 9, name, 0xe8eef8, 1);
                }
                framebuffer.draw_text(
                    x + width.saturating_sub(150),
                    row_y + 9,
                    if is_directory { "Klasor" } else { "Dosya" },
                    0xaab8cc,
                    1,
                );
            }
        }
    }

    fn draw_start_menu(&self, framebuffer: &mut Framebuffer) {
        let (menu_x, menu_y, menu_width, menu_height) = self.start_menu_geometry();
        framebuffer.fill_rounded_rect(
            menu_x + 6,
            menu_y + 7,
            menu_width,
            menu_height,
            16,
            0x070a10,
        );
        framebuffer.fill_rounded_rect(menu_x, menu_y, menu_width, menu_height, 16, 0x202a38);
        framebuffer.fill_rounded_rect(menu_x + 1, menu_y + 1, menu_width - 2, 3, 2, 0x6687bd);
        framebuffer.draw_text(menu_x + 20, menu_y + 14, "YVANO OS", 0xf4f7fc, 2);
        framebuffer.draw_text(menu_x + 20, menu_y + 42, "UYGULAMALAR", 0x9fb5d7, 1);
        framebuffer.fill_rect(menu_x + 16, menu_y + 62, menu_width - 32, 1, 0x46556a);
        framebuffer.fill_rect(menu_x + 14, menu_y + 70, menu_width - 28, 1, 0x2b394c);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 70, App::Files);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 118, App::SystemInfo);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 166, App::Settings);
        self.draw_menu_item(framebuffer, menu_x, menu_y + 214, App::Terminal);
        framebuffer.fill_rounded_rect(menu_x + 16, menu_y + 266, 136, 28, 7, 0x34465f);
        framebuffer.fill_rounded_rect(menu_x + 160, menu_y + 266, 144, 28, 7, 0x3a5272);
        framebuffer.draw_text(menu_x + 58, menu_y + 274, "KAPAT", 0xf0f4fa, 1);
        framebuffer.draw_text(menu_x + 172, menu_y + 274, "YENIDEN BASLAT", 0xf0f4fa, 1);
    }

    fn draw_context_menu(&self, framebuffer: &mut Framebuffer) {
        let x = self.context_menu_x;
        let y = self.context_menu_y;
        let height = if self.context_menu_kind == 2 || self.context_menu_kind == 3 {
            160
        } else {
            132
        };
        framebuffer.fill_rounded_rect(x + 4, y + 5, 204, height, 12, 0x070a10);
        framebuffer.fill_rounded_rect(x, y, 204, height, 12, 0x202a38);
        framebuffer.fill_rounded_rect(x + 1, y + 1, 202, 3, 2, 0x6687bd);
        let heading = match self.context_menu_kind {
            1 => "ALT PANEL",
            2 => "PENCERE",
            3 => "DOSYA",
            _ => "MASAÜSTÜ",
        };
        framebuffer.draw_text(x + 14, y + 11, heading, 0xaec1df, 1);
        framebuffer.fill_rect(x + 10, y + 30, 184, 1, 0x46556a);
        match self.context_menu_kind {
            1 => {
                framebuffer.draw_text(x + 14, y + 42, "Aç", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 70, "Küçült", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 98, "Kapat", 0xf0f4fa, 2);
            }
            2 => {
                framebuffer.draw_text(x + 14, y + 38, "Öne getir", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 66, "Küçült", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 94, "Büyüt / geri yükle", 0xf0f4fa, 1);
                framebuffer.draw_text(x + 14, y + 122, "Kapat", 0xf0f4fa, 2);
            }
            3 => {
                framebuffer.draw_text(x + 14, y + 38, "Aç", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 66, "Kopyala", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 94, "Yeniden adlandır", 0xf0f4fa, 1);
                framebuffer.draw_text(x + 14, y + 122, "Sil", 0xf0f4fa, 2);
            }
            _ => {
                framebuffer.draw_text(x + 14, y + 42, "Yenile", 0xf0f4fa, 2);
                framebuffer.draw_text(x + 14, y + 70, "Sistem Bilgisi", 0xf0f4fa, 1);
                framebuffer.draw_text(x + 14, y + 98, "Ayarlar", 0xf0f4fa, 1);
            }
        }
    }

    fn draw_menu_item(&self, framebuffer: &mut Framebuffer, menu_x: usize, y: usize, app: App) {
        if (menu_x + 12..menu_x + 308).contains(&self.cursor_x)
            && (y..y + 52).contains(&self.cursor_y)
        {
            framebuffer.fill_rounded_rect(menu_x + 10, y, 300, 52, 8, 0x34465f);
        }
        self.draw_app_icon(framebuffer, menu_x + 18, y, app);
        framebuffer.draw_text(menu_x + 86, y + 9, menu_item_title(app), 0xf1f1f1, 2);
        framebuffer.draw_text(menu_x + 86, y + 29, app_card_subtitle(app), 0xb0b0b0, 1);
    }

    fn draw_window(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let w = window.width;
        let h = window.height;
        framebuffer.fill_rounded_rect(x + 7, y + 8, w, h, 14, 0x050911);
        framebuffer.fill_rounded_rect(x, y, w, h, 14, 0x1b2737);
        framebuffer.fill_rounded_rect(x, y, w, WINDOW_HEADER + 6, 14, 0x253449);
        framebuffer.fill_rect(x + 14, y + 30, w.saturating_sub(28), 12, 0x253449);
        framebuffer.fill_rect(x + 14, y + 1, w.saturating_sub(28), 1, 0x6687bd);
        framebuffer.draw_text(x + 18, y + 16, window_title(window.app), 0xf0f4fa, 2);

        let minimize_x = x + w.saturating_sub(102);
        let maximize_x = x + w.saturating_sub(68);
        let close_x = x + w.saturating_sub(34);
        let minimize_hover = (minimize_x..minimize_x + 26).contains(&self.cursor_x)
            && (y + 10..y + 32).contains(&self.cursor_y);
        let maximize_hover = (maximize_x..maximize_x + 26).contains(&self.cursor_x)
            && (y + 10..y + 32).contains(&self.cursor_y);
        let close_hover = (close_x..close_x + 26).contains(&self.cursor_x)
            && (y + 10..y + 32).contains(&self.cursor_y);
        framebuffer.fill_rounded_rect(
            minimize_x,
            y + 10,
            26,
            22,
            6,
            if minimize_hover { 0x536783 } else { 0x34465f },
        );
        framebuffer.draw_text(minimize_x + 9, y + 17, "-", 0xe7edf7, 1);
        framebuffer.fill_rounded_rect(
            maximize_x,
            y + 10,
            26,
            22,
            6,
            if maximize_hover { 0x536783 } else { 0x34465f },
        );
        framebuffer.fill_rounded_rect(maximize_x + 7, y + 15, 12, 11, 2, 0xb9c9df);
        framebuffer.fill_rounded_rect(maximize_x + 9, y + 17, 8, 7, 1, 0x34465f);
        framebuffer.fill_rounded_rect(
            close_x,
            y + 10,
            26,
            22,
            6,
            if close_hover { 0xc65361 } else { 0x9c4652 },
        );
        framebuffer.draw_text(close_x + 9, y + 17, "X", 0xffffff, 1);

        match window.app {
            App::SystemInfo => {
                framebuffer.draw_text(x + 22, y + 64, "YVANO OS 0.3.1", 0xe8eef8, 2);
                if h >= 340 {
                    framebuffer.draw_text(x + 22, y + 108, "ÇEKİRDEK", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 130, "RUST NO-STD X86-64 UEFI", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 172, "EKRAN", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 194, "UEFI GOP GÖRÜNTÜ BELLEĞİ", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 236, "GİRDİ", 0x91a6c4, 2);
                    framebuffer.draw_text(x + 22, y + 258, "PS2 KLAVYE / FARE", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 300, "DEPOLAMA", 0x91a6c4, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 322,
                        "ÇEKİRDEK DİSK SÜRÜCÜSÜ YOK",
                        0xd6ad80,
                        2,
                    );
                } else {
                    framebuffer.draw_text(x + 22, y + 100, "ÇEKİRDEK: RUST NO_STD", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 124, "EKRAN: UEFI GOP", 0xe8eef8, 2);
                    framebuffer.draw_text(x + 22, y + 148, "GİRDİ: PS2 POLLING", 0xe8eef8, 2);
                    if h >= 210 {
                        framebuffer.draw_text(x + 22, y + 172, "DEPOLAMA: SÜRÜCÜ YOK", 0xd6ad80, 2);
                    }
                }
            }
            App::Settings => {
                framebuffer.draw_text(x + 22, y + 70, "EKRAN: UEFI GOP", 0xe8eef8, 2);
                framebuffer.draw_text(x + 22, y + 104, "GİRDİ: PS2 POLLING", 0xe8eef8, 2);
                framebuffer.draw_text(x + 22, y + 138, "TEMA: ANTRASİT MAVİ", 0xe8eef8, 2);
                if h >= 240 {
                    framebuffer.draw_text(
                        x + 22,
                        y + 184,
                        "DONANIM AYARLARI SALT OKUNUR",
                        0xd6ad80,
                        2,
                    );
                }
            }
            App::Files => self.draw_file_manager(framebuffer, window),
            App::Terminal => {
                framebuffer.draw_text(x + 22, y + 64, "ÇEKİRDEK KONSOLU", 0x91a6c4, 2);
                framebuffer.fill_rounded_rect(
                    x + 18,
                    y + 86,
                    w.saturating_sub(36),
                    66,
                    9,
                    0x111923,
                );
                framebuffer.draw_text(x + 28, y + 98, self.terminal_output, 0xb4c2d5, 2);
                framebuffer.draw_text(x + 28, y + 128, ">", 0x7595f5, 2);
                let text =
                    core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
                framebuffer.draw_text(x + 42, y + 128, text, 0xe8eef8, 2);
                framebuffer.draw_text(
                    x + 22,
                    y + 164,
                    "YARDIM TEMİZLE HAKKINDA DURUM",
                    0x91a6c4,
                    2,
                );
                if h >= 230 {
                    framebuffer.draw_text(
                        x + 22,
                        y + 190,
                        "KABUK VE RAM DOSYA SİSTEMİ",
                        0xd6ad80,
                        2,
                    );
                }
            }
        }

        let grip_x = x + w.saturating_sub(18);
        let grip_y = y + h.saturating_sub(18);
        for offset in [4.0_f32, 8.0, 12.0] {
            framebuffer.draw_line(
                grip_x as f32 + offset,
                (grip_y + 12) as f32,
                (grip_x + 12) as f32,
                grip_y as f32 + offset,
                1.4,
                0x7595f5,
            );
        }
    }

    fn draw_cursor(&self, framebuffer: &mut Framebuffer) {
        let x = self.cursor_x as f32;
        let y = self.cursor_y as f32;
        framebuffer.set_clip(self.cursor_x, self.cursor_y, CURSOR_WIDTH, CURSOR_HEIGHT);

        // Smooth, outlined pointer silhouette. The outer dark contour keeps it
        // readable on both the desktop wallpaper and bright window surfaces.
        let points = [
            (x + 1.5, y + 1.5),
            (x + 1.5, y + 18.5),
            (x + 5.8, y + 14.3),
            (x + 10.0, y + 22.0),
            (x + 13.3, y + 20.2),
            (x + 9.1, y + 12.7),
            (x + 16.5, y + 12.7),
            (x + 1.5, y + 1.5),
        ];
        for segment in points.windows(2) {
            framebuffer.draw_line(
                segment[0].0,
                segment[0].1,
                segment[1].0,
                segment[1].1,
                4.0,
                0x07111e,
            );
        }
        for segment in points.windows(2) {
            framebuffer.draw_line(
                segment[0].0,
                segment[0].1,
                segment[1].0,
                segment[1].1,
                1.9,
                0xf5f8ff,
            );
        }
        framebuffer.clear_clip();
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
            context_menu_kind: self.context_menu_kind,
            active_window: self.active_window,
            cursor_on_taskbar: self.cursor_y >= self.height.saturating_sub(TASKBAR_HEIGHT),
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
                    maximized: window.maximized,
                }
            }),
            open_windows,
            minimized_windows,
            terminal_len: self.terminal_len,
            terminal_commands: self.terminal_commands,
            cursor: (self.cursor_x, self.cursor_y),
            top_window_position: top.map(|window| (window.x, window.y)),
            top_window_size: top.map(|window| (window.width, window.height)),
            top_window_maximized: top.map(|window| window.maximized),
            notification_open: self.notification_open,
            notification_len: self.notifications.len(),
            notification_unread: self.notifications.unread_count(),
            file_operations: self.file_operations,
            current_directory: self.current_directory,
            selected_entry: self.selected_entry,
            file_preview: self.file_preview,
            file_name_editing: self.file_name_editing,
            file_name_len: self.file_name_len,
            clock: self.clock,
            turkish_input_chars: self.turkish_input_chars,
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
                if character.is_some_and(is_turkish_character) {
                    self.turkish_input_chars = self.turkish_input_chars.saturating_add(1);
                }
                if !extended && scancode == 0x01 {
                    self.menu_open = false;
                    self.context_menu_open = false;
                    if self.file_name_editing {
                        self.file_name_editing = false;
                        self.editing_entry = None;
                        self.file_name_buffer.fill(0);
                        self.file_name_len = 0;
                    }
                    return true;
                }
                if self.file_name_editing && self.file_manager_is_active() {
                    if !extended && scancode == 0x0E {
                        if self.file_name_len > 0 {
                            self.file_name_len -= 1;
                            while self.file_name_len > 0
                                && self.file_name_buffer[self.file_name_len] & 0xC0 == 0x80
                            {
                                self.file_name_len -= 1;
                            }
                            self.file_name_buffer[self.file_name_len..].fill(0);
                        }
                        return true;
                    }
                    if !extended && scancode == 0x1C {
                        self.commit_file_rename();
                        return true;
                    }
                    if let Some(character) = character
                        && !character.is_control()
                    {
                        let mut encoded = [0u8; 4];
                        let bytes = character.encode_utf8(&mut encoded).as_bytes();
                        let end = self.file_name_len + bytes.len();
                        if end <= self.file_name_buffer.len() {
                            self.file_name_buffer[self.file_name_len..end].copy_from_slice(bytes);
                            self.file_name_len = end;
                        }
                    }
                    return true;
                }
                if !self.terminal_is_active() {
                    return false;
                }
                if !extended && scancode == 0x0E {
                    if self.terminal_len > 0 {
                        self.terminal_len -= 1;
                        while self.terminal_len > 0
                            && self.terminal_buffer[self.terminal_len] & 0xC0 == 0x80
                        {
                            self.terminal_len -= 1;
                        }
                        self.terminal_buffer[self.terminal_len..].fill(0);
                    }
                    return true;
                }
                if !extended && scancode == 0x1C {
                    self.execute_terminal_command();
                    return true;
                }
                if let Some(character) = character
                    && !character.is_control()
                {
                    let mut encoded = [0u8; 4];
                    let bytes = character.encode_utf8(&mut encoded).as_bytes();
                    let end = self.terminal_len + bytes.len();
                    if end <= 56 {
                        self.terminal_buffer[self.terminal_len..end].copy_from_slice(bytes);
                        self.terminal_len = end;
                        return true;
                    }
                }
                false
            }
        }
    }

    fn right_click(&mut self) {
        self.menu_open = false;
        self.gesture = None;
        self.context_menu_window = None;
        self.context_menu_app = None;
        self.context_menu_file = None;

        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        if self.cursor_y >= taskbar_y {
            for slot in 0..3 {
                let app_x = self.taskbar_app_x(slot);
                if (app_x..app_x + 52).contains(&self.cursor_x) {
                    self.context_menu_app = dock_app_for_slot(slot);
                    break;
                }
            }
            self.context_menu_kind = 1;
        } else {
            let hit = self
                .windows
                .iter()
                .enumerate()
                .filter(|(_, window)| {
                    window.open
                        && !window.minimized
                        && self.cursor_x >= window.x
                        && self.cursor_x < window.x + window.width
                        && self.cursor_y >= window.y
                        && self.cursor_y < window.y + window.height
                })
                .max_by_key(|(_, window)| window.z)
                .map(|(index, _)| index);
            if let Some(index) = hit {
                self.context_menu_window = Some(index);
                let window = self.windows[index];
                let local_y = self.cursor_y.saturating_sub(window.y);
                if window.app == App::Files && local_y >= 130 && self.file_preview.is_none() {
                    let row = local_y.saturating_sub(130) / 30;
                    if let Some(entry) = self.ramfs.child_at(self.current_directory, row) {
                        self.context_menu_kind = 3;
                        self.context_menu_file = Some(entry);
                    } else {
                        self.context_menu_kind = 2;
                    }
                } else {
                    self.context_menu_kind = 2;
                }
            } else {
                self.context_menu_kind = 0;
            }
        }

        let menu_height = if self.context_menu_kind == 2 || self.context_menu_kind == 3 {
            160
        } else {
            132
        };
        self.context_menu_x = self.cursor_x.min(self.width.saturating_sub(204));
        self.context_menu_y = self
            .cursor_y
            .min(self.height.saturating_sub(TASKBAR_HEIGHT + menu_height));
        self.context_menu_open = true;
    }

    fn left_click(&mut self) {
        let x = self.cursor_x;
        let y = self.cursor_y;

        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        let bell_x = self.width.saturating_sub(46);
        if y >= taskbar_y && x >= bell_x.saturating_sub(5) && x < bell_x + 34 {
            self.notification_open = !self.notification_open;
            if self.notification_open {
                self.notifications.mark_all_read();
            }
            return;
        }

        if self.notification_open {
            let panel_width = 308usize.min(self.width.saturating_sub(24));
            let panel_height = 252usize.min(self.height.saturating_sub(TASKBAR_HEIGHT + 20));
            let panel_x = self.width.saturating_sub(panel_width + 16);
            let panel_y = self
                .height
                .saturating_sub(TASKBAR_HEIGHT + panel_height + 12);
            if (panel_x..panel_x + panel_width).contains(&x)
                && (panel_y + panel_height - 38..panel_y + panel_height).contains(&y)
            {
                self.notifications.clear();
                return;
            }
            self.notification_open = false;
        }
        if self.context_menu_open {
            let menu_x = self.context_menu_x;
            let menu_y = self.context_menu_y;
            let height = if self.context_menu_kind == 2 || self.context_menu_kind == 3 {
                160
            } else {
                132
            };
            if (menu_x..menu_x + 204).contains(&x) && (menu_y + 34..menu_y + height).contains(&y) {
                let row = y.saturating_sub(menu_y + 34) / 28;
                match self.context_menu_kind {
                    1 => {
                        if let Some(app) = self.context_menu_app {
                            if row == 0 {
                                self.open_app(app);
                            } else if let Some(index) = self.window_index_for_app(app) {
                                if row == 1 {
                                    self.windows[index].minimized = true;
                                    self.refresh_active_window();
                                } else if row == 2 {
                                    self.windows[index].open = false;
                                    self.refresh_active_window();
                                }
                            }
                        } else if row == 0 {
                            self.menu_open = true;
                        }
                    }
                    2 => {
                        if let Some(index) = self.context_menu_window
                            && self.windows[index].open
                        {
                            match row {
                                0 => self.raise_window(index),
                                1 => {
                                    self.windows[index].minimized = true;
                                    self.refresh_active_window();
                                }
                                2 => {
                                    let window = self.windows[index];
                                    if window.maximized {
                                        self.windows[index].x = window.restore_x;
                                        self.windows[index].y = window.restore_y;
                                        self.windows[index].width = window.restore_width;
                                        self.windows[index].height = window.restore_height;
                                        self.windows[index].maximized = false;
                                    } else {
                                        self.windows[index].restore_x = window.x;
                                        self.windows[index].restore_y = window.y;
                                        self.windows[index].restore_width = window.width;
                                        self.windows[index].restore_height = window.height;
                                        self.windows[index].x = 16;
                                        self.windows[index].y = 44;
                                        self.windows[index].width = self.width.saturating_sub(32);
                                        self.windows[index].height =
                                            self.height.saturating_sub(TASKBAR_HEIGHT + 52);
                                        self.windows[index].maximized = true;
                                    }
                                }
                                3 => {
                                    self.windows[index].open = false;
                                    self.refresh_active_window();
                                }
                                _ => {}
                            }
                        }
                    }
                    3 => {
                        if let Some(entry) = self.context_menu_file {
                            match row {
                                0 => {
                                    if self.ramfs.is_directory(entry) {
                                        self.current_directory = entry;
                                        self.file_preview = None;
                                        self.selected_entry = None;
                                    } else {
                                        self.file_preview = Some(entry);
                                        self.selected_entry = Some(entry);
                                    }
                                }
                                1 => {
                                    if let Some(copy) = self.ramfs.copy_entry(entry) {
                                        self.selected_entry = Some(copy);
                                        self.file_operations =
                                            self.file_operations.saturating_add(1);
                                    }
                                }
                                2 => {
                                    self.editing_entry = Some(entry);
                                    self.file_name_buffer.fill(0);
                                    self.file_name_len = 0;
                                    self.file_name_editing = true;
                                }
                                3 => {
                                    if self.ramfs.delete(entry) {
                                        self.file_operations =
                                            self.file_operations.saturating_add(1);
                                    }
                                    self.selected_entry = None;
                                    self.file_preview = None;
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => match row {
                        0 => {}
                        1 => self.open_app(App::SystemInfo),
                        2 => self.open_app(App::Settings),
                        _ => {}
                    },
                }
                self.context_menu_open = false;
                self.context_menu_file = None;
                return;
            }
            self.context_menu_open = false;
            self.context_menu_file = None;
        }
        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        if y >= taskbar_y {
            // Only the dedicated launcher opens Start.
            if (58..110).contains(&x) {
                self.menu_open = !self.menu_open;
                return;
            }

            // Search remains visible but inert until a real search provider is
            // implemented. Consume its click so it cannot reach desktop cards.
            let search_width = 320usize.min((self.width / 2).saturating_sub(274));
            let search_end = 130usize.saturating_add(search_width);
            if (130..search_end).contains(&x) {
                return;
            }

            // The three application slots retain their existing behavior.
            for slot in 0..3 {
                let app_x = self.taskbar_app_x(slot);
                if (app_x..app_x + 52).contains(&x) {
                    let app = dock_app_for_slot(slot).unwrap();
                    if let Some(index) = self.window_index_for_app(app) {
                        self.windows[index].minimized = false;
                        self.raise_window(index);
                    } else {
                        self.open_app(app);
                    }
                    self.menu_open = false;
                    return;
                }
            }

            // The former sixth grid launcher has been removed; its position
            // intentionally remains empty and has no hit target.
            return;
        }

        if self.menu_open {
            let (menu_x, menu_y, menu_width, _menu_height) = self.start_menu_geometry();
            if (menu_x..menu_x + menu_width).contains(&x) {
                if (menu_y + 266..menu_y + 296).contains(&y) {
                    if (menu_x + 16..menu_x + 152).contains(&x) {
                        self.power_action = Some(PowerAction::Shutdown);
                    } else if (menu_x + 160..menu_x + 304).contains(&x) {
                        self.power_action = Some(PowerAction::Reboot);
                    }
                    self.menu_open = false;
                    return;
                }
                let app = if (menu_y + 70..menu_y + 118).contains(&y) {
                    Some(App::Files)
                } else if (menu_y + 118..menu_y + 166).contains(&y) {
                    Some(App::SystemInfo)
                } else if (menu_y + 166..menu_y + 214).contains(&y) {
                    Some(App::Settings)
                } else if (menu_y + 214..menu_y + 262).contains(&y) {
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

        // Desktop launcher cards are a background hit target. They must not
        // consume clicks intended for controls inside an open application window.
        let pointer_over_window = self.windows.iter().any(|window| {
            window.open
                && !window.minimized
                && x >= window.x
                && x < window.x + window.width
                && y >= window.y
                && y < window.y + window.height
        });
        if !pointer_over_window {
            for slot in 0..MAX_WINDOWS {
                let step =
                    (self.height.saturating_sub(TASKBAR_HEIGHT + 136 + 64) / 2).clamp(40, 98);
                let card_y = 136 + slot * step;
                if (32..352).contains(&x) && (card_y..card_y + 64).contains(&y) {
                    if let Some(app) = app_for_slot(slot) {
                        self.open_app(app);
                    }
                    return;
                }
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
            if local_y < WINDOW_HEADER && local_x >= window.width.saturating_sub(68) {
                let current = self.windows[index];
                if current.maximized {
                    self.windows[index].x = current.restore_x;
                    self.windows[index].y = current.restore_y;
                    self.windows[index].width = current.restore_width;
                    self.windows[index].height = current.restore_height;
                    self.windows[index].maximized = false;
                } else {
                    self.windows[index].restore_x = current.x;
                    self.windows[index].restore_y = current.y;
                    self.windows[index].restore_width = current.width;
                    self.windows[index].restore_height = current.height;
                    self.windows[index].x = 16;
                    self.windows[index].y = 44;
                    self.windows[index].width = self.width.saturating_sub(32);
                    self.windows[index].height = self.height.saturating_sub(TASKBAR_HEIGHT + 52);
                    self.windows[index].maximized = true;
                }
                self.gesture = None;
                return;
            }
            if local_y < WINDOW_HEADER && local_x >= window.width.saturating_sub(102) {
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
            if window.app == App::Files && local_y >= WINDOW_HEADER {
                self.handle_file_manager_click(local_x, local_y, window.width);
                self.gesture = None;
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
            maximized: false,
            restore_x: x,
            restore_y: y,
            restore_width: width,
            restore_height: height,
        };
        self.active_window = Some(index);
    }

    fn handle_file_manager_click(&mut self, local_x: usize, local_y: usize, window_width: usize) {
        if self.file_name_editing {
            if (window_width.saturating_sub(126)..window_width.saturating_sub(20))
                .contains(&local_x)
                && (57..88).contains(&local_y)
            {
                self.commit_file_rename();
            }
            return;
        }

        if let Some(entry) = self.file_preview {
            if (window_width.saturating_sub(108)..window_width.saturating_sub(20))
                .contains(&local_x)
                && (57..88).contains(&local_y)
            {
                self.file_preview = None;
                if let Some(parent) = self.ramfs.parent(entry) {
                    self.current_directory = parent;
                }
            }
            return;
        }

        if (20..136).contains(&local_x) && (57..88).contains(&local_y) {
            if let Some(entry) = self.ramfs.create_numbered_folder(self.current_directory) {
                self.selected_entry = Some(entry);
                self.file_operations = self.file_operations.saturating_add(1);
            }
            return;
        }
        if (144..248).contains(&local_x) && (57..88).contains(&local_y) {
            if let Some(entry) = self.ramfs.create_numbered_file(self.current_directory) {
                self.selected_entry = Some(entry);
                self.file_operations = self.file_operations.saturating_add(1);
            }
            return;
        }
        if (window_width.saturating_sub(108)..window_width.saturating_sub(20)).contains(&local_x)
            && (57..88).contains(&local_y)
        {
            if let Some(parent) = self.ramfs.parent(self.current_directory) {
                self.current_directory = parent;
                self.selected_entry = None;
            }
            return;
        }

        if local_y >= 130 {
            let row = local_y.saturating_sub(130) / 30;
            if let Some(entry) = self.ramfs.child_at(self.current_directory, row) {
                self.selected_entry = Some(entry);
                if self.ramfs.is_directory(entry) {
                    self.current_directory = entry;
                    self.selected_entry = None;
                } else {
                    self.file_preview = Some(entry);
                }
            }
        }
    }

    fn commit_file_rename(&mut self) {
        if let Some(entry) = self.editing_entry
            && let Ok(name) = core::str::from_utf8(&self.file_name_buffer[..self.file_name_len])
            && self.ramfs.rename(entry, name)
        {
            self.selected_entry = Some(entry);
            self.file_operations = self.file_operations.saturating_add(1);
        }

        self.file_name_editing = false;
        self.editing_entry = None;
        self.file_name_buffer.fill(0);
        self.file_name_len = 0;
    }

    fn file_manager_is_active(&self) -> bool {
        self.active_window
            .map(|index| {
                self.windows[index].open
                    && !self.windows[index].minimized
                    && self.windows[index].app == App::Files
            })
            .unwrap_or(false)
    }

    fn execute_terminal_command(&mut self) {
        let command = core::str::from_utf8(&self.terminal_buffer[..self.terminal_len])
            .unwrap_or("")
            .trim();
        self.terminal_output = if command.eq_ignore_ascii_case("yardim")
            || command.eq_ignore_ascii_case("help")
        {
            "yardim  temizle  hakkinda  durum  poweroff  reboot"
        } else if command.eq_ignore_ascii_case("temizle") || command.eq_ignore_ascii_case("clear") {
            ""
        } else if command.eq_ignore_ascii_case("hakkinda") || command.eq_ignore_ascii_case("about")
        {
            "YVANO 0.3.1 | Rust x86_64 UEFI cekirdegi"
        } else if command.eq_ignore_ascii_case("durum") || command.eq_ignore_ascii_case("status") {
            "GOP + PS2 | RAM dosya sistemi"
        } else if command.eq_ignore_ascii_case("poweroff")
            || command.eq_ignore_ascii_case("shutdown")
            || command.eq_ignore_ascii_case("kapat")
            || command.eq_ignore_ascii_case("sudo poweroff")
            || command.eq_ignore_ascii_case("sudo shutdown")
        {
            self.power_action = Some(PowerAction::Shutdown);
            "Kapatma istegi firmware'e gonderiliyor"
        } else if command.eq_ignore_ascii_case("reboot")
            || command.eq_ignore_ascii_case("restart")
            || command.eq_ignore_ascii_case("yenidenbaslat")
            || command.eq_ignore_ascii_case("sudo reboot")
        {
            self.power_action = Some(PowerAction::Reboot);
            "Yeniden baslatma istegi firmware'e gonderiliyor"
        } else if command.is_empty() {
            ""
        } else {
            "Bilinmeyen komut. yardim yazin."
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
        let already_front = self.active_window == Some(index)
            && self.windows[index].open
            && !self.windows[index].minimized
            && !self.windows.iter().enumerate().any(|(other, window)| {
                other != index
                    && window.open
                    && !window.minimized
                    && window.z > self.windows[index].z
            });
        if already_front {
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
    // Deep blue graphite gradient, matching the selected Inter-based desktop
    // direction instead of the previous flat monochrome background.
    for y in 0..height {
        let progress = y.saturating_mul(100) / height.max(1);
        let glow_distance = progress.abs_diff(48);
        let glow = 12usize.saturating_sub(glow_distance / 2);
        let red = 7usize + progress / 24;
        let green = 13usize + progress / 7 + glow / 3;
        let blue = 25usize + progress / 3 + glow * 2;
        let color =
            ((red.min(255) as u32) << 16) | ((green.min(255) as u32) << 8) | blue.min(255) as u32;
        framebuffer.fill_rect(0, y, width, 1, color);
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
        0x203b5c,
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
        0x172e4a,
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
        0x10223a,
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
        0x0b182b,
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
    for x in 0..width {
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
        framebuffer.fill_rect(x, y, 1, height.saturating_sub(y), color);
    }

    // A coverage-sampled contour softens the stepped edge of the low-poly
    // wallpaper silhouette without changing its underlying color layers.
    let (red, green, blue) = (
        ((color >> 16) & 0xff) as u8,
        ((color >> 8) & 0xff) as u8,
        (color & 0xff) as u8,
    );
    let edge_color = (u32::from(red.saturating_add(24)) << 16)
        | (u32::from(green.saturating_add(31)) << 8)
        | u32::from(blue.saturating_add(38));
    for segment in 0..5 {
        let start_x = width.saturating_mul(segment) / 5;
        let end_x = width.saturating_mul(segment + 1) / 5;
        framebuffer.draw_line(
            start_x as f32,
            points[segment] as f32,
            end_x as f32,
            points[segment + 1] as f32,
            1.35,
            edge_color,
        );
    }
}

fn app_for_slot(slot: usize) -> Option<App> {
    match slot {
        0 => Some(App::Files),
        1 => Some(App::SystemInfo),
        2 => Some(App::Settings),
        3 => Some(App::Terminal),
        _ => None,
    }
}

fn dock_app_for_slot(slot: usize) -> Option<App> {
    match slot {
        0 => Some(App::Files),
        1 => Some(App::Settings),
        2 => Some(App::Terminal),
        _ => None,
    }
}

fn app_card_subtitle(app: App) -> &'static str {
    match app {
        App::Files => "Dosyalar ve klasörler",
        App::SystemInfo => "Çekirdek ve aygıt durumu",
        App::Settings => "Ekran ve giriş durumu",
        App::Terminal => "Yerleşik çekirdek komutları",
    }
}

fn menu_item_title(app: App) -> &'static str {
    match app {
        App::Files => "DOSYA YÖNETİCİSİ",
        App::SystemInfo => "SİSTEM BİLGİSİ",
        App::Settings => "AYARLAR",
        App::Terminal => "TERMİNAL",
    }
}

fn window_title(app: App) -> &'static str {
    match app {
        App::Files => "DOSYA YÖNETİCİSİ",
        App::SystemInfo => "SİSTEM BİLGİSİ",
        App::Settings => "AYARLAR",
        App::Terminal => "TERMİNAL",
    }
}

fn is_turkish_character(character: char) -> bool {
    matches!(
        character,
        'ğ' | 'Ğ' | 'ü' | 'Ü' | 'ş' | 'Ş' | 'ı' | 'İ' | 'ö' | 'Ö' | 'ç' | 'Ç'
    )
}

fn clamp_add(value: usize, delta: i16, maximum: usize) -> usize {
    if delta >= 0 {
        value.saturating_add(delta as usize).min(maximum)
    } else {
        value.saturating_sub(delta.unsigned_abs() as usize)
    }
}

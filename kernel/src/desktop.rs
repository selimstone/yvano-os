//! Framebuffer desktop driven by decoded PS2 events.
//!
//! Applications expose only operations implemented by the kernel. Terminal
//! commands are bounded built-ins; no persistent filesystem is claimed.

use crate::cursor::{self, CursorKind};
use crate::dock::{self, Dock, Layout};
use crate::font;
use crate::graphics::Framebuffer;
use crate::input::InputEvent;
use crate::notifications::NotificationCenter;
use crate::ramfs::{EntryKind, RamFs};
use crate::theme;
use crate::wallpaper::{SaveStatus, Wallpaper};
use yvano_platform_core::power::PowerAction;

const TASKBAR_HEIGHT: usize = 68;
const ICON_SOURCE: usize = 96;
const ICON_FILES: &[u8] = include_bytes!("../assets/icons/files.rgba");
const ICON_SYSTEM: &[u8] = include_bytes!("../assets/icons/system.rgba");
const ICON_SETTINGS: &[u8] = include_bytes!("../assets/icons/settings.rgba");
const ICON_TERMINAL: &[u8] = include_bytes!("../assets/icons/terminal.rgba");
const ICON_FOLDER: &[u8] = include_bytes!("../assets/icons/folder.rgba");
const ICON_TRASH: &[u8] = include_bytes!("../assets/icons/trash.rgba");
const ICON_TEXT: &[u8] = include_bytes!("../assets/icons/text.rgba");
const ICON_NETWORK: &[u8] = include_bytes!("../assets/icons/network.rgba");
const ICON_WIFI: &[u8] = include_bytes!("../assets/icons/wifi.rgba");
const ICON_BATTERY: &[u8] = include_bytes!("../assets/icons/battery.rgba");
const ICON_START: &[u8] = include_bytes!("../assets/icons/start.rgba");
const ICON_START_ACTIVE: &[u8] = include_bytes!("../assets/icons/start_active.rgba");
const MAX_WINDOWS: usize = 4;
const WINDOW_HEADER: usize = 42;
const MIN_WINDOW_WIDTH: usize = 240;
const MIN_WINDOW_HEIGHT: usize = 170;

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

#[derive(Clone, Copy, Default)]
pub(super) struct RedrawReport {
    pub(super) used_window_move_fast_path: bool,
    pub(super) full_taskbar_redraw: bool,
    pub(super) cursor_only_fast_path: bool,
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
    pub(super) power_confirmation: Option<PowerAction>,
    pub(super) power_failure: Option<PowerAction>,
    search_active: bool,
    search_buffer: [u8; 64],
    search_len: usize,
    pub(super) search_launches: u64,
    pub(super) context_menu_open: bool,
    context_menu_position: (usize, usize),
    context_menu_kind: u8,
    context_hover: Option<usize>,
    pub(super) active_window: Option<usize>,
    pub(super) cursor_on_taskbar: bool,
    pub(super) taskbar_hover: Option<u8>,
    menu_hover: Option<u8>,
    power_button_pressed: bool,
    window_control_hover: Option<(usize, u8)>,
    window_control_pressed: bool,
    cursor_kind: CursorKind,
    dock: Layout,
    start_pressed: bool,
    windows: [WindowSnapshot; MAX_WINDOWS],
    pub(super) open_windows: usize,
    pub(super) minimized_windows: usize,
    pub(super) terminal_len: usize,
    pub(super) terminal_commands: u64,
    pub(super) terminal_output_len: usize,
    pub(super) cursor: (usize, usize),
    pub(super) top_window_position: Option<(usize, usize)>,
    pub(super) top_window_size: Option<(usize, usize)>,
    pub(super) top_window_maximized: Option<bool>,
    pub(super) notification_open: bool,
    notification_len: usize,
    notification_unread: usize,
    pub(super) file_operations: u64,
    pub(super) current_directory: usize,
    file_hover: Option<(usize, usize)>,
    selected_entry: Option<usize>,
    file_preview: Option<usize>,
    file_name_editing: bool,
    file_name_len: usize,
    clock: Option<(u8, u8, u8, u8, u16)>,
    pub(super) turkish_input_chars: u64,
    wallpaper: Wallpaper,
    wallpaper_save_status: SaveStatus,
}

impl DesktopSnapshot {
    pub(super) fn cursor_only_changed(self, other: Self) -> bool {
        if self == other {
            return false;
        }
        let mut comparable = other;
        comparable.cursor = self.cursor;
        comparable.cursor_kind = self.cursor_kind;
        self == comparable
    }

    pub(super) fn interaction_changed(self, other: Self) -> bool {
        self.start_menu_open != other.start_menu_open
            || self.power_confirmation != other.power_confirmation
            || self.power_failure != other.power_failure
            || self.search_active != other.search_active
            || self.search_buffer != other.search_buffer
            || self.search_len != other.search_len
            || self.search_launches != other.search_launches
            || self.context_menu_open != other.context_menu_open
            || self.context_menu_position != other.context_menu_position
            || self.context_menu_kind != other.context_menu_kind
            || self.context_hover != other.context_hover
            || self.active_window != other.active_window
            || self.windows != other.windows
            || self.terminal_len != other.terminal_len
            || self.terminal_commands != other.terminal_commands
            || self.terminal_output_len != other.terminal_output_len
            || self.notification_open != other.notification_open
            || self.notification_len != other.notification_len
            || self.notification_unread != other.notification_unread
            || self.file_operations != other.file_operations
            || self.current_directory != other.current_directory
            || self.file_hover != other.file_hover
            || self.selected_entry != other.selected_entry
            || self.file_preview != other.file_preview
            || self.file_name_editing != other.file_name_editing
            || self.file_name_len != other.file_name_len
            || self.power_button_pressed != other.power_button_pressed
            || self.window_control_pressed != other.window_control_pressed
            || self.wallpaper != other.wallpaper
            || self.wallpaper_save_status != other.wallpaper_save_status
            || self.clock != other.clock
            || self.dock != other.dock
            || self.start_pressed != other.start_pressed
    }
}

pub(super) struct Desktop {
    width: usize,
    height: usize,
    cursor_x: usize,
    cursor_y: usize,
    dock: Dock,
    buttons: u8,
    menu_open: bool,
    power_confirmation: Option<PowerAction>,
    power_failure: Option<PowerAction>,
    power_request: Option<PowerAction>,
    search_active: bool,
    search_buffer: [u8; 64],
    search_len: usize,
    search_launches: u64,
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
    terminal_output: [u8; 256],
    terminal_output_len: usize,
    terminal_commands: u64,
    terminal_directory: usize,
    clock: Option<crate::rtc::RtcTime>,
    notifications: NotificationCenter,
    notification_open: bool,
    ramfs: RamFs,
    current_directory: usize,
    selected_entry: Option<usize>,
    file_preview: Option<usize>,
    file_name_editing: bool,
    file_content_editing: bool,
    file_name_buffer: [u8; 256],
    file_name_len: usize,
    editing_entry: Option<usize>,
    file_operations: u64,
    turkish_input_chars: u64,
    wallpaper: Wallpaper,
    wallpaper_save_status: SaveStatus,
    wallpaper_save_pending: bool,
}

impl Desktop {
    pub(super) fn new(width: usize, height: usize, wallpaper: Wallpaper) -> Self {
        let mut terminal_output = [0; 256];
        let initial_terminal_output =
            b"YVANO OS 0.3.6\nhelp lists the supported RAM shell commands.";
        terminal_output[..initial_terminal_output.len()].copy_from_slice(initial_terminal_output);
        Self {
            width,
            height,
            dock: Dock::new(width, height),
            cursor_x: width / 2,
            cursor_y: height / 2,
            buttons: 0,
            menu_open: false,
            power_confirmation: None,
            power_failure: None,
            power_request: None,
            search_active: false,
            search_buffer: [0; 64],
            search_len: 0,
            search_launches: 0,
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
            terminal_output,
            terminal_output_len: initial_terminal_output.len(),
            terminal_commands: 0,
            terminal_directory: 0,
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
            file_content_editing: false,
            file_name_buffer: [0; 256],
            file_name_len: 0,
            editing_entry: None,
            file_operations: 0,
            turkish_input_chars: 0,
            wallpaper,
            wallpaper_save_status: SaveStatus::Ready,
            wallpaper_save_pending: false,
        }
    }

    pub(super) fn export_persistent_files(&self, output: &mut [u8]) -> Option<usize> {
        self.ramfs.serialize(output)
    }

    pub(super) fn restore_persistent_files(&mut self, input: &[u8]) -> bool {
        if self.ramfs.deserialize(input) {
            self.current_directory = 0;
            self.selected_entry = None;
            self.file_preview = None;
            true
        } else {
            false
        }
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

    pub(super) fn clock_second(&self) -> Option<u8> {
        self.clock.map(|time| time.second)
    }

    pub(super) fn take_power_request(&mut self) -> Option<PowerAction> {
        self.power_request.take()
    }

    pub(super) fn take_wallpaper_save_request(&mut self) -> Option<Wallpaper> {
        if self.wallpaper_save_pending {
            self.wallpaper_save_pending = false;
            Some(self.wallpaper)
        } else {
            None
        }
    }

    pub(super) fn report_wallpaper_save(&mut self, succeeded: bool) {
        self.wallpaper_save_status = if succeeded {
            SaveStatus::Saved
        } else {
            SaveStatus::Failed
        };
    }

    pub(super) fn report_power_failure(&mut self, action: PowerAction) {
        self.power_confirmation = None;
        self.power_failure = Some(action);
    }

    pub(super) fn draw(&mut self, framebuffer: &mut Framebuffer) {
        framebuffer.clear_clip();
        self.draw_scene(framebuffer);
        self.show_cursor(framebuffer);
        framebuffer.present(0, 0, self.width, self.height);
    }

    fn dock_pointer(&self) -> Option<(usize, usize)> {
        (self.gesture.is_none() && !self.context_menu_open)
            .then_some((self.cursor_x, self.cursor_y))
    }

    pub(super) fn dock_animating(&self) -> bool {
        self.dock.animating(self.dock_pointer())
    }

    pub(super) fn dock_tick(&mut self, elapsed_ms: u64) {
        let pointer = self.dock_pointer();
        self.dock.step(pointer, elapsed_ms);
    }

    /// Recompose only the framebuffer regions affected by a state transition.
    /// Every damaged region is rebuilt from the wallpaper upwards so window
    /// stacking, rounded shadows and overlays remain visually consistent.
    pub(super) fn redraw_changes(
        &mut self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> RedrawReport {
        let no_visual_change = before == after
            || (!before.interaction_changed(after)
                && before.cursor == after.cursor
                && before.cursor_kind == after.cursor_kind);
        if no_visual_change {
            return RedrawReport::default();
        }

        // Compose on the clean back buffer; the screen keeps showing the old
        // pointer until the finished regions are copied in one pass.
        let mut present: [Option<DamageRect>; 24] = [None; 24];
        if let Some((x, y, width, height)) = framebuffer.restore_under() {
            Self::push_damage(
                &mut present,
                DamageRect {
                    x,
                    y,
                    width,
                    height,
                },
            );
        }

        if before.cursor_only_changed(after) {
            self.finish_frame(framebuffer, present);
            return RedrawReport {
                cursor_only_fast_path: true,
                ..RedrawReport::default()
            };
        }

        if let Some(moved) = self.redraw_window_move(framebuffer, before, after) {
            Self::push_damage(&mut present, moved);
            self.finish_frame(framebuffer, present);
            return RedrawReport {
                used_window_move_fast_path: true,
                full_taskbar_redraw: false,
                cursor_only_fast_path: false,
            };
        }
        let mut damage: [Option<DamageRect>; 24] = [None; 24];
        if before.dock != after.dock
            || before.taskbar_hover != after.taskbar_hover
            || before.start_pressed != after.start_pressed
        {
            let (x, y, width, height) = self.dock.band();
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
        if before.taskbar_hover != after.taskbar_hover
            && (before.taskbar_hover == Some(5) || after.taskbar_hover == Some(5))
        {
            let (x, y, width, height) = self.notification_button_bounds();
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
        if before.wallpaper != after.wallpaper {
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: 0,
                    y: 0,
                    width: self.width,
                    height: self.height,
                },
            );
        }
        let cursor_changed =
            before.cursor != after.cursor || before.cursor_kind != after.cursor_kind;
        let mut taskbar_changed = before.active_window != after.active_window
            || before.open_windows != after.open_windows
            || before.minimized_windows != after.minimized_windows
            || before.clock != after.clock
            || before.notification_unread != after.notification_unread
            || before.notification_len != after.notification_len;
        let search_changed = before.search_active != after.search_active
            || before.search_buffer != after.search_buffer
            || before.search_len != after.search_len;
        if cursor_changed {
            if before.window_control_hover != after.window_control_hover {
                for (index, _) in [before.window_control_hover, after.window_control_hover]
                    .into_iter()
                    .flatten()
                {
                    let window = if before.windows[index].visible() {
                        before.windows[index]
                    } else {
                        after.windows[index]
                    };
                    Self::push_damage(
                        &mut damage,
                        Self::window_damage(WindowSnapshot {
                            height: WINDOW_HEADER,
                            ..window
                        }),
                    );
                }
            }

            if before.menu_hover != after.menu_hover && self.menu_open {
                for target in [before.menu_hover, after.menu_hover].into_iter().flatten() {
                    if let Some(bounds) = self.start_menu_hover_damage(target) {
                        Self::push_damage(&mut damage, bounds);
                    }
                }
            }

            if before.context_hover != after.context_hover && self.context_menu_open {
                for row in [before.context_hover, after.context_hover]
                    .into_iter()
                    .flatten()
                {
                    Self::push_damage(
                        &mut damage,
                        DamageRect {
                            x: self.context_menu_x + 6,
                            y: self.context_menu_y + 34 + row * 28,
                            width: 192,
                            height: 26,
                        },
                    );
                }
            }

            if before.file_hover != after.file_hover {
                for (snapshot, hover) in [(before, before.file_hover), (after, after.file_hover)] {
                    if let Some((index, row)) = hover {
                        Self::push_damage(
                            &mut damage,
                            Self::file_hover_damage(snapshot.windows[index], row),
                        );
                    }
                }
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
        }
        let power_state_changed = before.power_confirmation != after.power_confirmation
            || before.power_failure != after.power_failure;
        if power_state_changed && self.menu_open {
            Self::push_damage(&mut damage, self.start_menu_power_bounds());
        } else if before.power_button_pressed != after.power_button_pressed
            && self.menu_open
            && let Some(target) = after.menu_hover.or(before.menu_hover)
            && target >= 4
            && let Some(bounds) = self.start_menu_hover_damage(target)
        {
            Self::push_damage(&mut damage, bounds);
        }
        if before.window_control_pressed != after.window_control_pressed
            && let Some((index, _)) = after.window_control_hover.or(before.window_control_hover)
        {
            let window = if after.windows[index].visible() {
                after.windows[index]
            } else {
                before.windows[index]
            };
            Self::push_damage(
                &mut damage,
                Self::window_damage(WindowSnapshot {
                    height: WINDOW_HEADER,
                    ..window
                }),
            );
        }
        if search_changed && self.menu_open {
            Self::push_damage(&mut damage, self.start_menu_search_bounds());
            Self::push_damage(&mut damage, self.start_menu_cards_damage());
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
            || before.terminal_commands != after.terminal_commands
            || before.terminal_output_len != after.terminal_output_len;
        let file_manager_changed = before.file_operations != after.file_operations
            || before.current_directory != after.current_directory
            || before.selected_entry != after.selected_entry
            || before.file_preview != after.file_preview
            || before.file_name_editing != after.file_name_editing
            || before.file_name_len != after.file_name_len;

        if (terminal_changed || file_manager_changed)
            && let Some(index) = self.active_window
            && self.windows[index].open
            && !self.windows[index].minimized
        {
            let window = self.windows[index];
            Self::push_damage(
                &mut damage,
                DamageRect {
                    x: window.x,
                    y: window.y,
                    width: window.width.saturating_add(7),
                    height: window.height.saturating_add(8),
                },
            );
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
            if !self.redraw_start_menu_damage(framebuffer, rect) {
                self.draw_scene(framebuffer);
            }
            Self::push_damage(&mut present, rect);
        }

        self.finish_frame(framebuffer, present);
        RedrawReport {
            used_window_move_fast_path: false,
            full_taskbar_redraw: taskbar_changed,
            cursor_only_fast_path: false,
        }
    }

    fn redraw_window_move(
        &mut self,
        framebuffer: &mut Framebuffer,
        before: DesktopSnapshot,
        after: DesktopSnapshot,
    ) -> Option<DamageRect> {
        if before.start_menu_open
            || after.start_menu_open
            || before.search_active != after.search_active
            || before.search_buffer != after.search_buffer
            || before.search_len != after.search_len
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
            || before.terminal_output_len != after.terminal_output_len
            || before.notification_len != after.notification_len
            || before.notification_unread != after.notification_unread
            || before.file_operations != after.file_operations
            || before.current_directory != after.current_directory
            || before.selected_entry != after.selected_entry
            || before.file_preview != after.file_preview
            || before.file_name_editing != after.file_name_editing
            || before.file_name_len != after.file_name_len
            || before.wallpaper != after.wallpaper
            || before.wallpaper_save_status != after.wallpaper_save_status
            || before.clock != after.clock
            || before.top_window_size != after.top_window_size
            || before.cursor.1 >= self.height.saturating_sub(TASKBAR_HEIGHT)
            || after.cursor.1 >= self.height.saturating_sub(TASKBAR_HEIGHT)
            || before.cursor_kind != after.cursor_kind
            || before.window_control_hover != after.window_control_hover
            || before.dock != after.dock
            || before.taskbar_hover != after.taskbar_hover
        {
            return None;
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
                return None;
            }
            moved_index = Some(index);
        }

        let index = moved_index?;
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
            return None;
        }

        let old_bounds = Self::window_damage(old_window);
        let new_bounds = Self::window_damage(new_window);

        // The title label is drawn above windows; recompose normally near it.
        if old_window.y < 36 || new_window.y < 36 {
            return None;
        }

        framebuffer.clear_clip();
        framebuffer.copy_rect(
            (old_window.x, old_window.y),
            (new_window.x, new_window.y),
            new_window.width,
            new_window.height,
        );
        self.redraw_window_edges(framebuffer, new_window);

        // Straight shadow edges to the right of and below the body.
        let strips = [
            DamageRect {
                x: new_window.x + new_window.width,
                y: new_window.y,
                width: 7,
                height: new_window.height + 8,
            },
            DamageRect {
                x: new_window.x,
                y: new_window.y + new_window.height,
                width: new_window.width + 7,
                height: 8,
            },
        ];
        for rect in strips.into_iter().chain(
            Self::subtract_damage(old_bounds, new_bounds)
                .into_iter()
                .flatten(),
        ) {
            framebuffer.set_clip(rect.x, rect.y, rect.width, rect.height);
            self.draw_scene(framebuffer);
        }
        framebuffer.clear_clip();
        Some(Self::damage_union(old_bounds, new_bounds))
    }

    fn redraw_window_edges(&mut self, framebuffer: &mut Framebuffer, window: WindowSnapshot) {
        const RADIUS: usize = 13;
        let body_right = window.x.saturating_add(window.width.saturating_sub(RADIUS));
        let body_bottom = window
            .y
            .saturating_add(window.height.saturating_sub(RADIUS));
        let shadow_x = window.x.saturating_add(7);
        let shadow_y = window.y.saturating_add(8);
        let shadow_right = shadow_x.saturating_add(window.width.saturating_sub(RADIUS));
        let shadow_bottom = shadow_y.saturating_add(window.height.saturating_sub(RADIUS));
        let patches = [
            DamageRect {
                x: window.x,
                y: window.y,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: body_right,
                y: window.y,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: window.x,
                y: body_bottom,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: body_right,
                y: body_bottom,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: shadow_x,
                y: shadow_y,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: shadow_right,
                y: shadow_y,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: shadow_x,
                y: shadow_bottom,
                width: RADIUS,
                height: RADIUS,
            },
            DamageRect {
                x: shadow_right,
                y: shadow_bottom,
                width: RADIUS,
                height: RADIUS,
            },
        ];

        for patch in patches {
            framebuffer.set_clip(patch.x, patch.y, patch.width, patch.height);
            self.draw_scene(framebuffer);
        }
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

    fn push_damage<const N: usize>(damage: &mut [Option<DamageRect>; N], mut rect: DamageRect) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }

        loop {
            // Merge overlapping/touching areas so each pixel is recomposited once.
            let mut merged = false;
            for slot in damage.iter_mut() {
                if let Some(existing) = *slot
                    && Self::damage_touches(rect, existing)
                {
                    rect = Self::damage_union(rect, existing);
                    *slot = None;
                    merged = true;
                    break;
                }
            }
            if merged {
                continue;
            }

            if let Some(slot) = damage.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(rect);
                return;
            }

            // The bounded list must never lose invalidated pixels. If it is
            // full, absorb the nearest region with the least extra repaint.
            let (index, _) = damage
                .iter()
                .enumerate()
                .filter_map(|(index, existing)| {
                    existing.map(|existing| {
                        let union = Self::damage_union(rect, existing);
                        let added_area =
                            Self::damage_area(union).saturating_sub(Self::damage_area(existing));
                        (index, added_area)
                    })
                })
                .min_by_key(|(_, added_area)| *added_area)
                .expect("full damage list contains at least one region");
            let existing = damage[index].take().unwrap();
            rect = Self::damage_union(rect, existing);
        }
    }

    fn damage_touches(first: DamageRect, second: DamageRect) -> bool {
        first.x <= second.x.saturating_add(second.width)
            && second.x <= first.x.saturating_add(first.width)
            && first.y <= second.y.saturating_add(second.height)
            && second.y <= first.y.saturating_add(first.height)
    }

    fn damage_union(first: DamageRect, second: DamageRect) -> DamageRect {
        let left = first.x.min(second.x);
        let top = first.y.min(second.y);
        let right = first
            .x
            .saturating_add(first.width)
            .max(second.x.saturating_add(second.width));
        let bottom = first
            .y
            .saturating_add(first.height)
            .max(second.y.saturating_add(second.height));
        DamageRect {
            x: left,
            y: top,
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        }
    }

    fn damage_area(rect: DamageRect) -> u128 {
        (rect.width as u128) * (rect.height as u128)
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

    fn start_menu_bounds(&self) -> (usize, usize, usize, usize) {
        let width = 440usize.min(self.width.saturating_sub(24));
        let height = 392usize.min(self.height.saturating_sub(TASKBAR_HEIGHT + 24));
        let x = self.width.saturating_sub(width) / 2;
        let y = self.height.saturating_sub(TASKBAR_HEIGHT + height + 12);
        (x, y, width, height)
    }

    fn start_menu_search_bounds(&self) -> DamageRect {
        let (x, y, width, _) = self.start_menu_bounds();
        DamageRect {
            x: x + 16,
            y: y + 61,
            width: width.saturating_sub(32),
            height: 34,
        }
    }

    fn start_menu_cards_damage(&self) -> DamageRect {
        let (left, top, card_width, card_height) = self.start_menu_card_bounds(0);
        let (right, _, _, _) = self.start_menu_card_bounds(1);
        DamageRect {
            x: left,
            y: top,
            width: right.saturating_add(card_width).saturating_sub(left),
            height: card_height.saturating_mul(2).saturating_add(8),
        }
    }

    fn start_menu_power_bounds(&self) -> DamageRect {
        let (x, y, width, height) = self.start_menu_bounds();
        DamageRect {
            x: x + 16,
            y: y + height.saturating_sub(96),
            width: width.saturating_sub(32),
            height: 96,
        }
    }

    fn redraw_start_menu_damage(&self, framebuffer: &mut Framebuffer, damage: DamageRect) -> bool {
        if !self.menu_open {
            return false;
        }

        if Self::damage_contains(self.start_menu_search_bounds(), damage) {
            self.draw_start_menu_search(framebuffer);
        } else if let Some(ordinal) = (0..4).find(|ordinal| {
            Self::damage_contains(
                {
                    let (x, y, width, height) = self.start_menu_card_bounds(*ordinal);
                    DamageRect {
                        x,
                        y,
                        width,
                        height,
                    }
                },
                damage,
            )
        }) {
            self.draw_start_menu_card(framebuffer, ordinal);
        } else if Self::damage_contains(self.start_menu_cards_damage(), damage) {
            self.draw_start_menu_cards(framebuffer);
        } else if Self::damage_contains(self.start_menu_power_bounds(), damage) {
            self.draw_start_menu_power_section(framebuffer);
        } else {
            return false;
        }

        if self.context_menu_open {
            self.draw_context_menu(framebuffer);
        }
        if self.notification_open {
            self.draw_notifications(framebuffer);
        }
        true
    }

    fn damage_contains(container: DamageRect, rect: DamageRect) -> bool {
        container.x <= rect.x
            && container.y <= rect.y
            && container.x.saturating_add(container.width) >= rect.x.saturating_add(rect.width)
            && container.y.saturating_add(container.height) >= rect.y.saturating_add(rect.height)
    }

    fn draw_start_menu_search(&self, framebuffer: &mut Framebuffer) {
        let (menu_x, menu_y, menu_width, _) = self.start_menu_bounds();
        framebuffer.fill_rect(
            menu_x + 16,
            menu_y + 61,
            menu_width - 32,
            34,
            theme::SURFACE,
        );
        framebuffer.fill_rounded_rect(
            menu_x + 16,
            menu_y + 61,
            menu_width - 32,
            34,
            10,
            theme::SURFACE_INSET,
        );
        let query = core::str::from_utf8(&self.search_buffer[..self.search_len]).unwrap_or("");
        framebuffer.draw_text(
            menu_x + 28,
            menu_y + 73,
            if query.is_empty() {
                "UYGULAMA ARA"
            } else {
                query
            },
            if query.is_empty() {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_PRIMARY
            },
            1,
        );
    }

    fn draw_start_menu_cards(&self, framebuffer: &mut Framebuffer) {
        let bounds = self.start_menu_cards_damage();
        framebuffer.fill_rect(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            theme::SURFACE,
        );
        for ordinal in 0..4 {
            self.draw_start_menu_card(framebuffer, ordinal);
        }

        if self.search_result_at(0).is_none() {
            let (menu_x, menu_y, _, _) = self.start_menu_bounds();
            framebuffer.draw_text(
                menu_x + 22,
                menu_y + 150,
                "SONUC BULUNAMADI",
                theme::TEXT_SECONDARY,
                1,
            );
        }
    }

    fn draw_start_menu_card(&self, framebuffer: &mut Framebuffer, ordinal: usize) {
        let (x, y, width, height) = self.start_menu_card_bounds(ordinal);
        if let Some(app) = self.search_result_at(ordinal) {
            self.draw_menu_item(framebuffer, x, y, width, height, app);
        } else {
            framebuffer.fill_rounded_rect(x, y, width, height, 10, theme::SURFACE);
        }
    }

    fn draw_start_menu_power_section(&self, framebuffer: &mut Framebuffer) {
        let (menu_x, menu_y, menu_width, menu_height) = self.start_menu_bounds();
        let bounds = self.start_menu_power_bounds();
        framebuffer.fill_rect(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            theme::SURFACE,
        );
        framebuffer.fill_rect(
            menu_x + 16,
            menu_y + menu_height - 62,
            menu_width - 32,
            1,
            theme::BORDER,
        );

        match (self.power_confirmation, self.power_failure) {
            (Some(action), _) => {
                framebuffer.draw_text(
                    menu_x + 20,
                    menu_y + menu_height - 88,
                    match action {
                        PowerAction::Shutdown => "Bilgisayarı kapatmak istiyor musunuz?",
                        PowerAction::Restart => "Bilgisayarı yeniden başlatmak istiyor musunuz?",
                    },
                    theme::TEXT_SECONDARY,
                    1,
                );
                self.draw_power_button(framebuffer, 0, "Vazgeç", None);
                self.draw_power_button(
                    framebuffer,
                    1,
                    match action {
                        PowerAction::Shutdown => "Kapat",
                        PowerAction::Restart => "Yeniden Başlat",
                    },
                    Some(action),
                );
            }
            (None, Some(action)) => {
                framebuffer.draw_text(
                    menu_x + 20,
                    menu_y + menu_height - 88,
                    "UEFI reset isteği tamamlanamadı",
                    theme::DANGER,
                    1,
                );
                self.draw_power_button(framebuffer, 0, "Tamam", None);
                self.draw_power_button(
                    framebuffer,
                    1,
                    match action {
                        PowerAction::Shutdown => "Tekrar Kapat",
                        PowerAction::Restart => "Tekrar Başlat",
                    },
                    Some(action),
                );
            }
            (None, None) => {
                self.draw_power_button(framebuffer, 0, "Kapat", Some(PowerAction::Shutdown));
                self.draw_power_button(
                    framebuffer,
                    1,
                    "Yeniden Başlat",
                    Some(PowerAction::Restart),
                );
            }
        }
    }

    fn start_menu_power_button_bounds(&self, ordinal: usize) -> (usize, usize, usize, usize) {
        let (menu_x, menu_y, menu_width, menu_height) = self.start_menu_bounds();
        let button_width = menu_width.saturating_sub(48) / 2;
        (
            menu_x + 16 + ordinal * (button_width + 8),
            menu_y + menu_height.saturating_sub(48),
            button_width,
            32,
        )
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

    fn finish_frame(
        &mut self,
        framebuffer: &mut Framebuffer,
        mut present: [Option<DamageRect>; 24],
    ) {
        framebuffer.clear_clip();
        let (x, y, width, height) = self.show_cursor(framebuffer);
        Self::push_damage(
            &mut present,
            DamageRect {
                x,
                y,
                width,
                height,
            },
        );
        for rect in present.into_iter().flatten() {
            framebuffer.present(rect.x, rect.y, rect.width, rect.height);
        }
    }

    fn draw_scene(&mut self, framebuffer: &mut Framebuffer) {
        let (width, height) = framebuffer.dimensions();
        draw_wallpaper(framebuffer, width, height, self.wallpaper);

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
                let window = &self.windows[index];
                let (left, top, right, bottom) = framebuffer.clip_bounds();
                if window.x < right
                    && left < window.x + window.width + 7
                    && window.y < bottom
                    && top < window.y + window.height + 8
                {
                    self.draw_window(framebuffer, window);
                }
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
    }

    fn draw_top_status(&self, framebuffer: &mut Framebuffer) {
        let label = "YVANO OS  -  MASAÜSTÜ";
        let x = self.width.saturating_sub(framebuffer.text_width(label, 2)) / 2;
        framebuffer.draw_text(x, 9, label, theme::TEXT_PRIMARY, 2);
    }

    fn draw_app_icon(
        &self,
        framebuffer: &mut Framebuffer,
        x: usize,
        y: usize,
        app: App,
        size: usize,
    ) {
        let bitmap = match app {
            App::Files => ICON_FILES,
            App::SystemInfo => ICON_SYSTEM,
            App::Settings => ICON_SETTINGS,
            App::Terminal => ICON_TERMINAL,
        };
        framebuffer.draw_bitmap(x, y, size, bitmap, ICON_SOURCE, 256);
    }

    fn draw_dock(&self, framebuffer: &mut Framebuffer) {
        let layout = self.dock.layout();
        let base = self.dock.base;
        let baseline = self.dock.baseline();
        let hovered = self
            .dock_pointer()
            .and_then(|(x, y)| self.dock.slot_at(x, y));

        // A faint glass shelf; the wallpaper stays visible through it.
        let left = layout.x[0].saturating_sub(10);
        let right = layout.x[dock::SLOTS - 1] + layout.size[dock::SLOTS - 1] + 10;
        let top = baseline - base - 7;
        let shelf = base + 14;
        framebuffer.blend_rounded_rect((left, top, right - left, shelf), 17, 0xc8d8ff, 24);
        framebuffer.blend_rounded_rect((left + 16, top, right - left - 32, 1), 0, 0xffffff, 46);

        let divider =
            layout.x[0] + layout.size[0] + (layout.x[1] - layout.x[0] - layout.size[0]) / 2;
        framebuffer.blend_rounded_rect((divider, top + 12, 1, shelf - 24), 0, 0xffffff, 60);

        let pressed = self.buttons & 1 != 0 && hovered == Some(0);
        let start = if self.menu_open {
            ICON_START_ACTIVE
        } else {
            ICON_START
        };
        let inset = if pressed { 2 } else { 0 };
        let light = if pressed {
            190
        } else if hovered == Some(0) {
            300
        } else {
            256
        };
        let size = layout.size[0] - inset * 2;
        framebuffer.draw_bitmap(
            layout.x[0] + inset,
            baseline - size - inset,
            size,
            start,
            ICON_SOURCE,
            light,
        );
        if self.menu_open {
            framebuffer.fill_rounded_rect(
                layout.x[0] + layout.size[0] / 2 - 6,
                baseline + 2,
                12,
                3,
                1,
                theme::ACCENT,
            );
        }

        for slot in 1..dock::SLOTS {
            let Some(app) = dock_app_for_slot(slot - 1) else {
                continue;
            };
            let (x, size) = (layout.x[slot], layout.size[slot]);
            self.draw_app_icon(framebuffer, x, baseline - size, app, size);
            if let Some(index) = self.window_index_for_app(app) {
                let window = &self.windows[index];
                let marker = if self.active_window == Some(index) && !window.minimized {
                    theme::ACCENT
                } else {
                    theme::TEXT_MUTED
                };
                framebuffer.fill_rounded_rect(x + size / 2 - 5, baseline + 2, 10, 3, 1, marker);
            }
        }
    }

    fn notification_button_bounds(&self) -> (usize, usize, usize, usize) {
        (
            self.width.saturating_sub(50),
            self.height.saturating_sub(54),
            38,
            38,
        )
    }

    fn draw_taskbar(&self, framebuffer: &mut Framebuffer) {
        if framebuffer.clip_bounds().3 <= self.height.saturating_sub(TASKBAR_HEIGHT) {
            return;
        }
        let dock_height = 52;
        let dock_y = self.height.saturating_sub(58);
        self.draw_dock(framebuffer);

        if self.width >= 720 {
            let tray_x = self.width.saturating_sub(206);
            framebuffer.blend_rounded_rect((tray_x, dock_y, 198, dock_height), 17, 0xc8d8ff, 24);
            framebuffer.fill_rect(tray_x + 10, dock_y + 12, 1, dock_height - 24, theme::BORDER);
            let (bell_x, bell_y, _, _) = self.notification_button_bounds();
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
                    day[0], day[1], b'.', month[0], month[1], b'.', year[0], year[1], year[2],
                    year[3],
                ];
                if let (Ok(clock_text), Ok(date_text)) = (
                    core::str::from_utf8(&clock_text),
                    core::str::from_utf8(&date_text),
                ) {
                    let clock_x = tray_x + 22;
                    framebuffer.draw_text(clock_x, dock_y + 12, clock_text, theme::TEXT_PRIMARY, 2);
                    framebuffer.draw_text(
                        clock_x,
                        dock_y + 33,
                        date_text,
                        theme::TEXT_SECONDARY,
                        1,
                    );
                }
            }
            self.draw_notification_button(framebuffer, bell_x, bell_y);
        } else {
            let (bell_x, bell_y, _, _) = self.notification_button_bounds();
            self.draw_notification_button(framebuffer, bell_x, bell_y);
        }
    }

    fn draw_notification_button(
        &self,
        framebuffer: &mut Framebuffer,
        bell_x: usize,
        bell_y: usize,
    ) {
        let (button_x, button_y, button_width, button_height) = self.notification_button_bounds();
        let bell_hover = (button_x..button_x + button_width).contains(&self.cursor_x)
            && (button_y..button_y + button_height).contains(&self.cursor_y);
        if bell_hover || self.notification_open {
            framebuffer.fill_rounded_rect(
                button_x,
                button_y,
                button_width,
                button_height,
                button_width / 3,
                theme::SURFACE_HOVER,
            );
        }
        let bell = [
            ((bell_x + 7) as isize, (bell_y + 22) as isize),
            ((bell_x + 9) as isize, (bell_y + 18) as isize),
            ((bell_x + 10) as isize, (bell_y + 11) as isize),
            ((bell_x + 13) as isize, (bell_y + 7) as isize),
            ((bell_x + 17) as isize, (bell_y + 7) as isize),
            ((bell_x + 20) as isize, (bell_y + 11) as isize),
            ((bell_x + 21) as isize, (bell_y + 18) as isize),
            ((bell_x + 24) as isize, (bell_y + 22) as isize),
            ((bell_x + 24) as isize, (bell_y + 24) as isize),
            ((bell_x + 7) as isize, (bell_y + 24) as isize),
        ];
        framebuffer.fill_polygon(&bell, theme::TEXT_SECONDARY, u8::MAX);
        framebuffer.fill_rounded_rect(bell_x + 12, bell_y + 26, 7, 3, 2, theme::TEXT_SECONDARY);
        if self.notifications.unread_count() > 0 {
            framebuffer.fill_rounded_rect(bell_x + 23, bell_y + 3, 7, 7, 3, theme::DANGER);
        }
    }

    fn draw_notifications(&self, framebuffer: &mut Framebuffer) {
        let panel_width = 308usize.min(self.width.saturating_sub(24));
        let panel_height = 252usize.min(self.height.saturating_sub(TASKBAR_HEIGHT + 20));
        let x = self.width.saturating_sub(panel_width + 16);
        let y = self
            .height
            .saturating_sub(TASKBAR_HEIGHT + panel_height + 12);

        framebuffer.fill_rounded_rect(x + 6, y + 7, panel_width, panel_height, 15, theme::BACKDROP);
        framebuffer.fill_rounded_rect(x, y, panel_width, panel_height, 15, theme::SURFACE);
        framebuffer.fill_rect(x + 16, y, panel_width.saturating_sub(32), 2, theme::ACCENT);
        framebuffer.draw_text(x + 18, y + 14, "BILDIRIMLER", theme::TEXT_PRIMARY, 2);
        framebuffer.draw_text(
            x + panel_width.saturating_sub(82),
            y + 18,
            "TEMIZLE",
            theme::ACCENT,
            1,
        );
        framebuffer.fill_rect(x + 14, y + 42, panel_width - 28, 1, theme::BORDER);

        if self.notifications.len() == 0 {
            framebuffer.draw_text(
                x + 18,
                y + 92,
                "Yeni bildirim yok",
                theme::TEXT_SECONDARY,
                1,
            );
        } else {
            for index in 0..self.notifications.len().min(5) {
                let row_y = y + 54 + index * 34;
                if let Some(notification) = self.notifications.get(index) {
                    if notification.unread {
                        framebuffer.fill_rect(x + 16, row_y + 2, 3, 22, theme::ACCENT);
                    }
                    framebuffer.draw_text(
                        x + 26,
                        row_y + 5,
                        notification.message,
                        theme::TEXT_PRIMARY,
                        1,
                    );
                    framebuffer.fill_rect(
                        x + 16,
                        row_y + 30,
                        panel_width - 32,
                        1,
                        theme::BORDER_SOFT,
                    );
                }
            }
        }

        framebuffer.fill_rect(
            x + 14,
            y + panel_height - 34,
            panel_width - 28,
            1,
            theme::BORDER,
        );
        framebuffer.draw_text(
            x + 18,
            y + panel_height - 25,
            "Tumunu temizle",
            theme::ACCENT,
            1,
        );
    }

    fn draw_file_manager(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let width = window.width;
        let height = window.height;

        framebuffer.fill_rounded_rect(
            x + 14,
            y + 52,
            width.saturating_sub(28),
            40,
            10,
            theme::SURFACE_RAISED,
        );
        let button_y = y + 57;
        framebuffer.fill_rounded_rect(x + 20, button_y, 116, 30, 8, theme::ACCENT_DARK);
        framebuffer.draw_text(x + 32, button_y + 10, "Yeni klasor", theme::TEXT_PRIMARY, 1);
        framebuffer.fill_rounded_rect(x + 144, button_y, 104, 30, 8, theme::ACCENT_DARK);
        framebuffer.draw_text(
            x + 155,
            button_y + 10,
            if self.file_preview.is_some() {
                if self.file_content_editing {
                    "Kaydet"
                } else {
                    "Duzenle"
                }
            } else {
                "Yeni dosya"
            },
            theme::TEXT_PRIMARY,
            1,
        );
        framebuffer.fill_rounded_rect(width + x - 108, button_y, 88, 30, 8, theme::SURFACE_HOVER);
        framebuffer.draw_text(
            width + x - 91,
            button_y + 10,
            "Yukari",
            theme::TEXT_SECONDARY,
            1,
        );

        if self.file_name_editing && !self.file_content_editing {
            framebuffer.fill_rounded_rect(
                x + 264,
                button_y,
                width.saturating_sub(390),
                30,
                8,
                theme::SURFACE_INSET,
            );
            let name =
                core::str::from_utf8(&self.file_name_buffer[..self.file_name_len]).unwrap_or("");
            framebuffer.draw_text(x + 274, button_y + 10, name, theme::TEXT_PRIMARY, 1);
            framebuffer.draw_text(
                x + width.saturating_sub(126),
                button_y + 10,
                "ENTER",
                theme::ACCENT,
                1,
            );
        } else if let Some(entry) = self.file_preview {
            framebuffer.draw_text(x + 22, y + 110, "DOSYA ICERIGI", theme::ACCENT, 1);
            framebuffer.fill_rounded_rect(
                x + 18,
                y + 132,
                width.saturating_sub(36),
                height.saturating_sub(154),
                10,
                theme::SURFACE_INSET,
            );
            if self.file_content_editing {
                framebuffer.draw_text(x + 22, y + 110, "METIN DUZENLEYICI", theme::ACCENT, 1);
                let content = core::str::from_utf8(&self.file_name_buffer[..self.file_name_len])
                    .unwrap_or("");
                for (line_number, line) in content.split('\n').take(10).enumerate() {
                    framebuffer.draw_text(
                        x + 30,
                        y + 148 + line_number * 18,
                        line,
                        theme::TEXT_PRIMARY,
                        1,
                    );
                }
                framebuffer.draw_text(
                    x + 22,
                    y + height.saturating_sub(38),
                    "Enter: yeni satir | Kaydet: ust dugme | Esc: iptal",
                    theme::TEXT_SECONDARY,
                    1,
                );
            } else {
                if let Some(content) = self.ramfs.content(entry) {
                    for (line_number, line) in content.split('\n').take(10).enumerate() {
                        framebuffer.draw_text(
                            x + 30,
                            y + 148 + line_number * 18,
                            line,
                            theme::TEXT_PRIMARY,
                            1,
                        );
                    }
                }
                framebuffer.draw_text(
                    x + 22,
                    y + height.saturating_sub(38),
                    "Duzenlemek icin Duzenle secin",
                    theme::TEXT_SECONDARY,
                    1,
                );
            }
        } else {
            framebuffer.draw_text(x + 264, button_y + 10, "Home  /", theme::TEXT_MUTED, 1);
            if self.current_directory != 0
                && let Some(name) = self.ramfs.name(self.current_directory)
            {
                framebuffer.draw_text(x + 316, button_y + 10, name, theme::TEXT_PRIMARY, 1);
            }
            let sidebar_height = height.saturating_sub(120);
            framebuffer.fill_rounded_rect(
                x + 18,
                y + 100,
                132,
                sidebar_height,
                10,
                theme::SURFACE_RAISED,
            );
            framebuffer.draw_text(x + 30, y + 108, "KONUM", theme::TEXT_MUTED, 1);
            let places = [
                ("H", "Home", 0usize),
                (
                    "B",
                    "Belgeler",
                    self.root_directory_named("Belgeler").unwrap_or(usize::MAX),
                ),
                (
                    "P",
                    "Projeler",
                    self.root_directory_named("Projeler").unwrap_or(usize::MAX),
                ),
                (
                    "C",
                    "Çöp Kutusu",
                    self.root_directory_named("copkutusu").unwrap_or(usize::MAX),
                ),
            ];
            for (row, (icon, label, entry)) in places.iter().enumerate() {
                let row_y = y + 126 + row * 36;
                let selected = if row == 0 {
                    self.current_directory == 0
                } else {
                    self.current_directory == *entry
                };
                if selected {
                    framebuffer.fill_rounded_rect(x + 24, row_y, 120, 30, 7, theme::SURFACE_ACTIVE);
                } else if self.cursor_x >= x + 24
                    && self.cursor_x < x + 144
                    && self.cursor_y >= row_y
                    && self.cursor_y < row_y + 30
                {
                    framebuffer.fill_rounded_rect(x + 24, row_y, 120, 30, 7, theme::SURFACE_HOVER);
                }
                if row == 3 {
                    framebuffer.draw_bitmap(x + 29, row_y + 3, 24, ICON_TRASH, ICON_SOURCE, 256);
                } else {
                    framebuffer.fill_rounded_rect(
                        x + 32,
                        row_y + 7,
                        16,
                        16,
                        5,
                        if row == 0 {
                            theme::ACCENT_DARK
                        } else {
                            theme::SURFACE_INSET
                        },
                    );
                    framebuffer.draw_text(x + 37, row_y + 11, icon, theme::ACCENT, 1);
                }
                framebuffer.draw_text(
                    x + 55,
                    row_y + 10,
                    label,
                    if selected {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    },
                    1,
                );
            }

            framebuffer.draw_text(x + 166, y + 108, "AD", theme::TEXT_MUTED, 1);
            framebuffer.draw_text(
                x + width.saturating_sub(150),
                y + 104,
                "TUR",
                theme::TEXT_MUTED,
                1,
            );
            framebuffer.fill_rect(
                x + 158,
                y + 122,
                width.saturating_sub(176),
                1,
                theme::BORDER,
            );

            let count = self.ramfs.child_count(self.current_directory);
            if count == 0 {
                framebuffer.draw_text(x + 170, y + 148, "Bu klasor bos", theme::TEXT_SECONDARY, 1);
            }

            for row in 0..count.min(12) {
                let Some(entry) = self.ramfs.child_at(self.current_directory, row) else {
                    continue;
                };
                let row_y = y + 130 + row * 30;
                if self.selected_entry == Some(entry) {
                    framebuffer.fill_rounded_rect(
                        x + 158,
                        row_y,
                        width.saturating_sub(176),
                        28,
                        6,
                        theme::SURFACE_ACTIVE,
                    );
                } else if self.cursor_x >= x + 158
                    && self.cursor_x < x + width.saturating_sub(18)
                    && self.cursor_y >= row_y
                    && self.cursor_y < row_y + 28
                {
                    framebuffer.fill_rounded_rect(
                        x + 158,
                        row_y,
                        width.saturating_sub(176),
                        28,
                        6,
                        theme::SURFACE_HOVER,
                    );
                }

                let is_directory = self.ramfs.kind(entry) == Some(EntryKind::Directory);
                let name = self.ramfs.name(entry).unwrap_or("");
                let icon = if is_directory {
                    if name == "copkutusu" {
                        ICON_TRASH
                    } else {
                        ICON_FOLDER
                    }
                } else if name.ends_with(".txt") || name.ends_with(".TXT") {
                    ICON_TEXT
                } else {
                    ICON_FILES
                };
                framebuffer.draw_bitmap(x + 166, row_y + 1, 26, icon, ICON_SOURCE, 256);
                framebuffer.draw_text(x + 198, row_y + 9, name, theme::TEXT_PRIMARY, 1);
                framebuffer.draw_text(
                    x + width.saturating_sub(150),
                    row_y + 9,
                    if is_directory { "Klasor" } else { "Dosya" },
                    theme::TEXT_SECONDARY,
                    1,
                );
            }
        }
    }

    fn draw_start_menu(&self, framebuffer: &mut Framebuffer) {
        let (menu_x, menu_y, menu_width, menu_height) = self.start_menu_bounds();
        framebuffer.fill_rounded_rect(
            menu_x + 6,
            menu_y + 7,
            menu_width,
            menu_height,
            16,
            theme::BACKDROP,
        );
        framebuffer.fill_rounded_rect(menu_x, menu_y, menu_width, menu_height, 16, theme::SURFACE);
        framebuffer.fill_rounded_rect(menu_x + 16, menu_y, menu_width - 32, 2, 1, theme::ACCENT);
        framebuffer.fill_rounded_rect(
            menu_x + 1,
            menu_y + 2,
            menu_width - 2,
            menu_height - 3,
            15,
            theme::SURFACE,
        );
        framebuffer.draw_bitmap(menu_x + 16, menu_y + 12, 40, ICON_START, ICON_SOURCE, 256);
        framebuffer.draw_text(
            menu_x + 68,
            menu_y + 15,
            "YVANO WORKSPACE",
            theme::TEXT_PRIMARY,
            2,
        );
        framebuffer.draw_text(
            menu_x + 68,
            menu_y + 39,
            "SISTEM UYGULAMALARI",
            theme::TEXT_MUTED,
            1,
        );
        self.draw_start_menu_search(framebuffer);
        framebuffer.fill_rect(menu_x + 16, menu_y + 103, menu_width - 32, 1, theme::BORDER);
        framebuffer.draw_text(menu_x + 20, menu_y + 111, "APPS", theme::TEXT_MUTED, 1);
        self.draw_start_menu_cards(framebuffer);
        self.draw_start_menu_power_section(framebuffer);
    }

    fn draw_power_button(
        &self,
        framebuffer: &mut Framebuffer,
        ordinal: usize,
        label: &str,
        action: Option<PowerAction>,
    ) {
        let (x, y, width, height) = self.start_menu_power_button_bounds(ordinal);
        let hovered =
            (x..x + width).contains(&self.cursor_x) && (y..y + height).contains(&self.cursor_y);
        framebuffer.fill_rect(x, y, width, height, theme::SURFACE);
        framebuffer.fill_rounded_rect(
            x,
            y,
            width,
            height,
            8,
            if hovered && self.buttons & 1 != 0 {
                theme::SURFACE_ACTIVE
            } else if hovered {
                theme::SURFACE_HOVER
            } else {
                theme::SURFACE_RAISED
            },
        );
        match action {
            Some(PowerAction::Shutdown) => {
                self.draw_power_icon(framebuffer, x + 10, y + 9, theme::DANGER);
            }
            Some(PowerAction::Restart) => {
                self.draw_restart_icon(framebuffer, x + 9, y + 8, theme::ACCENT);
            }
            None => {
                framebuffer.fill_rect(x + 10, y + 10, 12, 2, theme::TEXT_SECONDARY);
                framebuffer.fill_rect(x + 10, y + 10, 2, 12, theme::TEXT_SECONDARY);
                framebuffer.fill_rect(x + 20, y + 10, 2, 12, theme::TEXT_SECONDARY);
                framebuffer.fill_rect(x + 10, y + 20, 12, 2, theme::TEXT_SECONDARY);
            }
        }
        framebuffer.draw_text(
            x + 31,
            y + 11,
            label,
            if action == Some(PowerAction::Shutdown) {
                theme::DANGER
            } else {
                theme::TEXT_PRIMARY
            },
            1,
        );
    }

    fn draw_power_icon(&self, framebuffer: &mut Framebuffer, x: usize, y: usize, color: u32) {
        framebuffer.fill_rect(x + 7, y, 2, 8, color);
        framebuffer.fill_rect(x + 3, y + 3, 2, 2, color);
        framebuffer.fill_rect(x + 11, y + 3, 2, 2, color);
        framebuffer.fill_rect(x + 2, y + 5, 2, 4, color);
        framebuffer.fill_rect(x + 12, y + 5, 2, 4, color);
        framebuffer.fill_rect(x + 4, y + 9, 2, 2, color);
        framebuffer.fill_rect(x + 10, y + 9, 2, 2, color);
        framebuffer.fill_rect(x + 6, y + 11, 4, 2, color);
    }

    fn draw_restart_icon(&self, framebuffer: &mut Framebuffer, x: usize, y: usize, color: u32) {
        framebuffer.fill_rect(x + 5, y, 6, 2, color);
        framebuffer.fill_rect(x + 3, y + 2, 2, 2, color);
        framebuffer.fill_rect(x + 2, y + 4, 2, 6, color);
        framebuffer.fill_rect(x + 4, y + 10, 2, 2, color);
        framebuffer.fill_rect(x + 6, y + 12, 6, 2, color);
        framebuffer.fill_rect(x + 12, y + 10, 2, 2, color);
        framebuffer.fill_rect(x + 13, y + 8, 2, 2, color);
        framebuffer.fill_polygon(
            &[
                ((x + 14) as isize, (y + 3) as isize),
                ((x + 19) as isize, (y + 6) as isize),
                ((x + 14) as isize, (y + 9) as isize),
            ],
            color,
            u8::MAX,
        );
    }

    fn draw_context_menu(&self, framebuffer: &mut Framebuffer) {
        let x = self.context_menu_x;
        let y = self.context_menu_y;
        let height = if self.context_menu_kind == 2 || self.context_menu_kind == 3 {
            160
        } else {
            132
        };
        framebuffer.fill_rounded_rect(x + 4, y + 5, 204, height, 12, theme::BACKDROP);
        framebuffer.fill_rounded_rect(x, y, 204, height, 12, theme::SURFACE);
        framebuffer.fill_rect(x + 12, y, 180, 2, theme::ACCENT);
        let heading = match self.context_menu_kind {
            1 => "ALT PANEL",
            2 => "PENCERE",
            3 => "DOSYA",
            _ => "MASAÜSTÜ",
        };
        framebuffer.draw_text(x + 14, y + 11, heading, theme::ACCENT, 1);
        framebuffer.fill_rect(x + 10, y + 30, 184, 1, theme::BORDER);
        let (labels, icons, item_count) = match self.context_menu_kind {
            1 => (["Aç", "Küçült", "Kapat", ""], ["A", "-", "X", ""], 3),
            2 => (
                ["Öne getir", "Küçült", "Büyüt / geri yükle", "Kapat"],
                ["Ö", "-", "B", "X"],
                4,
            ),
            3 if self
                .context_menu_file
                .is_some_and(|entry| self.entry_is_in_trash(entry)) =>
            {
                (
                    ["Aç", "Geri yükle", "Yeniden adlandır", "Kalıcı sil"],
                    ["A", "G", "R", "X"],
                    4,
                )
            }
            3 => (
                ["Aç", "Kopyala", "Yeniden adlandır", "Çöp kutusuna taşı"],
                ["A", "K", "R", "Ç"],
                4,
            ),
            _ => (
                ["Yenile", "Sistem Bilgisi", "Ayarlar", ""],
                ["Y", "S", "A", ""],
                3,
            ),
        };
        for row in 0..item_count {
            let row_y = y + 34 + row * 28;
            if (x + 6..x + 198).contains(&self.cursor_x)
                && (row_y..row_y + 26).contains(&self.cursor_y)
            {
                framebuffer.fill_rounded_rect(x + 6, row_y, 192, 26, 7, theme::SURFACE_ACTIVE);
            }
            if row == 2 && item_count == 4 {
                framebuffer.fill_rect(x + 14, row_y, 176, 1, theme::BORDER_SOFT);
            }
            framebuffer.fill_rounded_rect(x + 14, row_y + 5, 18, 18, 5, theme::SURFACE_RAISED);
            framebuffer.draw_text(x + 19, row_y + 9, icons[row], theme::ACCENT, 1);
            framebuffer.draw_text(
                x + 42,
                row_y + 7,
                labels[row],
                if (self.context_menu_kind == 3 && row == 3)
                    || (self.context_menu_kind == 1 && row == 2)
                    || (self.context_menu_kind == 2 && row == 3)
                {
                    theme::DANGER
                } else {
                    theme::TEXT_PRIMARY
                },
                if row == 2 && self.context_menu_kind == 2 {
                    1
                } else {
                    2
                },
            );
        }
    }

    fn start_menu_hover_damage(&self, target: u8) -> Option<DamageRect> {
        let (x, y, width, height) = if target < 4 {
            self.start_menu_card_bounds(usize::from(target))
        } else if target <= 9 {
            self.start_menu_power_button_bounds(usize::from(target & 1))
        } else {
            return None;
        };
        Some(DamageRect {
            x,
            y,
            width,
            height,
        })
    }

    fn start_menu_card_bounds(&self, ordinal: usize) -> (usize, usize, usize, usize) {
        let (menu_x, menu_y, menu_width, menu_height) = self.start_menu_bounds();
        let card_width = menu_width.saturating_sub(40) / 2;
        let card_height = menu_height
            .saturating_sub(182)
            .saturating_sub(8)
            .div_ceil(2)
            .min(70);
        (
            menu_x + 14 + (ordinal % 2) * (card_width + 8),
            menu_y + 126 + (ordinal / 2) * (card_height + 8),
            card_width,
            card_height,
        )
    }

    fn draw_menu_item(
        &self,
        framebuffer: &mut Framebuffer,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        app: App,
    ) {
        let hovered =
            (x..x + width).contains(&self.cursor_x) && (y..y + height).contains(&self.cursor_y);
        framebuffer.fill_rounded_rect(
            x,
            y,
            width,
            height,
            10,
            if hovered {
                theme::SURFACE_HOVER
            } else {
                theme::SURFACE
            },
        );
        let icon_size = height.min(42);
        self.draw_app_icon(
            framebuffer,
            x + 10,
            y + (height.saturating_sub(icon_size)) / 2,
            app,
            icon_size,
        );
        framebuffer.draw_text(
            x + 58,
            y + height / 4,
            menu_item_title(app),
            theme::TEXT_PRIMARY,
            1,
        );
        framebuffer.draw_text(
            x + 58,
            y + height / 2 + 2,
            app_card_subtitle(app),
            theme::TEXT_SECONDARY,
            1,
        );
    }

    fn draw_window(&self, framebuffer: &mut Framebuffer, window: &Window) {
        let x = window.x;
        let y = window.y;
        let w = window.width;
        let h = window.height;
        let active = self.active_window.is_some_and(|index| {
            self.windows[index].open
                && !self.windows[index].minimized
                && self.windows[index].app == window.app
        });
        let title_color = if active {
            theme::TEXT_PRIMARY
        } else {
            theme::DISABLED
        };
        framebuffer.fill_rounded_rect(x + 7, y + 8, w, h, 13, theme::BACKDROP);
        framebuffer.fill_rounded_rect(x, y, w, h, 13, theme::SURFACE);
        framebuffer.fill_rounded_rect(
            x + 1,
            y + 1,
            w - 2,
            WINDOW_HEADER,
            12,
            if active {
                theme::SURFACE_RAISED
            } else {
                theme::SURFACE
            },
        );
        framebuffer.fill_rounded_rect(x + 14, y, w - 28, 2, 1, theme::ACCENT);
        let control_y = y + 12;
        let close_x = x + 18;
        let minimize_x = x + 42;
        let maximize_x = x + 66;
        let close_hover = (close_x..close_x + 18).contains(&self.cursor_x)
            && (control_y..control_y + 18).contains(&self.cursor_y);
        let minimize_hover = (minimize_x..minimize_x + 18).contains(&self.cursor_x)
            && (control_y..control_y + 18).contains(&self.cursor_y);
        let maximize_hover = (maximize_x..maximize_x + 18).contains(&self.cursor_x)
            && (control_y..control_y + 18).contains(&self.cursor_y);
        let pressed = self.buttons & 1 != 0;
        let close_color = if close_hover && pressed {
            0xb93d47
        } else if close_hover {
            0xf06a72
        } else {
            theme::DANGER
        };
        let minimize_color = if minimize_hover && pressed {
            0xc59336
        } else if minimize_hover {
            0xf2c45a
        } else {
            theme::TRAFFIC_YELLOW
        };
        let maximize_color = if maximize_hover && pressed {
            0x42885e
        } else if maximize_hover {
            0x79d598
        } else {
            theme::TRAFFIC_GREEN
        };
        framebuffer.fill_rounded_rect(close_x, control_y, 18, 18, 9, close_color);
        framebuffer.fill_rounded_rect(minimize_x, control_y, 18, 18, 9, minimize_color);
        framebuffer.fill_rounded_rect(maximize_x, control_y, 18, 18, 9, maximize_color);
        let glyph = if close_hover || minimize_hover || maximize_hover {
            theme::TEXT_PRIMARY
        } else {
            theme::SURFACE_INSET
        };
        let close_a = [
            ((close_x + 5) as isize, (control_y + 6) as isize),
            ((close_x + 6) as isize, (control_y + 5) as isize),
            ((close_x + 13) as isize, (control_y + 12) as isize),
            ((close_x + 12) as isize, (control_y + 13) as isize),
        ];
        let close_b = [
            ((close_x + 12) as isize, (control_y + 5) as isize),
            ((close_x + 13) as isize, (control_y + 6) as isize),
            ((close_x + 6) as isize, (control_y + 13) as isize),
            ((close_x + 5) as isize, (control_y + 12) as isize),
        ];
        framebuffer.fill_polygon(&close_a, glyph, u8::MAX);
        framebuffer.fill_polygon(&close_b, glyph, u8::MAX);
        framebuffer.fill_rounded_rect(minimize_x + 5, control_y + 9, 8, 2, 1, glyph);
        if window.maximized {
            framebuffer.fill_rect(maximize_x + 5, control_y + 5, 8, 1, glyph);
            framebuffer.fill_rect(maximize_x + 5, control_y + 5, 1, 7, glyph);
            framebuffer.fill_rect(maximize_x + 5, control_y + 12, 7, 1, glyph);
            framebuffer.fill_rect(maximize_x + 12, control_y + 6, 1, 7, glyph);
            framebuffer.fill_rect(maximize_x + 7, control_y + 7, 7, 1, glyph);
            framebuffer.fill_rect(maximize_x + 13, control_y + 7, 1, 6, glyph);
        } else {
            framebuffer.fill_rect(maximize_x + 5, control_y + 5, 8, 1, glyph);
            framebuffer.fill_rect(maximize_x + 5, control_y + 5, 1, 8, glyph);
            framebuffer.fill_rect(maximize_x + 12, control_y + 5, 1, 8, glyph);
            framebuffer.fill_rect(maximize_x + 5, control_y + 12, 8, 1, glyph);
        }
        framebuffer.draw_text(x + 104, y + 16, window_title(window.app), title_color, 2);

        match window.app {
            App::SystemInfo => {
                framebuffer.draw_text(x + 22, y + 64, "YVANO OS 0.3.6", theme::TEXT_PRIMARY, 2);
                if h >= 340 {
                    framebuffer.draw_text(x + 22, y + 108, "ÇEKİRDEK", theme::TEXT_MUTED, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 130,
                        "RUST NO-STD X86-64 UEFI",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    framebuffer.draw_text(x + 22, y + 172, "EKRAN", theme::TEXT_MUTED, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 194,
                        "UEFI GOP GÖRÜNTÜ BELLEĞİ",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    framebuffer.draw_text(x + 22, y + 236, "GİRDİ", theme::TEXT_MUTED, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 258,
                        "PS2 KLAVYE / FARE",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    framebuffer.draw_text(x + 22, y + 300, "DEPOLAMA", theme::TEXT_MUTED, 2);
                    framebuffer.draw_text(
                        x + 22,
                        y + 322,
                        "ÇEKİRDEK DİSK SÜRÜCÜSÜ YOK",
                        theme::WARNING,
                        2,
                    );
                    if h >= 390 {
                        framebuffer.draw_bitmap(x + 22, y + 348, 20, ICON_WIFI, ICON_SOURCE, 256);
                        framebuffer.draw_text(
                            x + 50,
                            y + 354,
                            "WI-FI: SURUCU YOK",
                            theme::WARNING,
                            1,
                        );
                        framebuffer.draw_bitmap(
                            x + 230,
                            y + 348,
                            20,
                            ICON_BATTERY,
                            ICON_SOURCE,
                            256,
                        );
                        framebuffer.draw_text(
                            x + 256,
                            y + 354,
                            "PIL: SENSOR YOK",
                            theme::WARNING,
                            1,
                        );
                        framebuffer.draw_bitmap(
                            x + 22,
                            y + 376,
                            20,
                            ICON_NETWORK,
                            ICON_SOURCE,
                            256,
                        );
                        framebuffer.draw_text(
                            x + 50,
                            y + 382,
                            "ETHERNET: E1000 SURUCU YOLU",
                            theme::TEXT_SECONDARY,
                            1,
                        );
                    }
                } else {
                    framebuffer.draw_text(
                        x + 22,
                        y + 100,
                        "ÇEKİRDEK: RUST NO_STD",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    framebuffer.draw_text(
                        x + 22,
                        y + 124,
                        "EKRAN: UEFI GOP",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    framebuffer.draw_text(
                        x + 22,
                        y + 148,
                        "GİRDİ: PS2 POLLING",
                        theme::TEXT_PRIMARY,
                        2,
                    );
                    if h >= 210 {
                        framebuffer.draw_text(
                            x + 22,
                            y + 172,
                            "DEPOLAMA: SÜRÜCÜ YOK",
                            theme::WARNING,
                            2,
                        );
                    }
                }
            }
            App::Settings => {
                framebuffer.draw_text(
                    x + 22,
                    y + 70,
                    "MASAÜSTÜ DUVAR KÂĞIDI",
                    theme::TEXT_PRIMARY,
                    2,
                );
                let columns = if w >= 420 { 2 } else { 1 };
                let rows = Wallpaper::ALL.len().div_ceil(columns);
                let grid_bottom = 112 + rows * 54;
                if h >= grid_bottom + 36 {
                    for wallpaper in Wallpaper::ALL {
                        let bounds = Self::settings_wallpaper_bounds(
                            WindowSnapshot {
                                app: window.app,
                                x,
                                y,
                                width: w,
                                height: h,
                                z: window.z,
                                open: window.open,
                                minimized: window.minimized,
                                maximized: window.maximized,
                            },
                            wallpaper,
                        );
                        let (swatch, swatch_dark) = wallpaper.swatch();
                        let selected = self.wallpaper == wallpaper;
                        framebuffer.fill_rounded_rect(
                            bounds.x,
                            bounds.y,
                            bounds.width,
                            bounds.height,
                            8,
                            if selected {
                                theme::ACCENT
                            } else {
                                theme::BORDER_SOFT
                            },
                        );
                        framebuffer.fill_rounded_rect(
                            bounds.x + 2,
                            bounds.y + 2,
                            bounds.width.saturating_sub(4),
                            bounds.height.saturating_sub(4),
                            7,
                            if selected {
                                theme::SURFACE_ACTIVE
                            } else {
                                theme::SURFACE_RAISED
                            },
                        );
                        framebuffer.fill_rounded_rect(
                            bounds.x + 8,
                            bounds.y + 8,
                            34,
                            30,
                            5,
                            swatch,
                        );
                        framebuffer.fill_rect(bounds.x + 9, bounds.y + 27, 32, 10, swatch_dark);
                        framebuffer.draw_text(
                            bounds.x + 52,
                            bounds.y + 15,
                            wallpaper.label(),
                            theme::TEXT_PRIMARY,
                            2,
                        );
                    }
                    let (status, color) = match self.wallpaper_save_status {
                        SaveStatus::Ready => ("SECIM UEFI NVRAM'E KAYDEDILIR", theme::TEXT_MUTED),
                        SaveStatus::Saved => ("SECIM UEFI NVRAM'E KAYDEDILDI", theme::ACCENT),
                        SaveStatus::Failed => ("KAYIT BASARISIZ - TEKRAR DENEYIN", theme::WARNING),
                    };
                    framebuffer.draw_text(x + 22, y + grid_bottom + 8, status, color, 2);
                } else {
                    framebuffer.draw_text(
                        x + 22,
                        y + 104,
                        "PENCEREYI BUYUTEREK SECENEKLERI GORUN",
                        theme::TEXT_MUTED,
                        2,
                    );
                }
            }
            App::Files => self.draw_file_manager(framebuffer, window),
            App::Terminal => {
                framebuffer.draw_text(x + 22, y + 64, "ÇEKİRDEK KONSOLU", theme::TEXT_MUTED, 2);
                framebuffer.fill_rounded_rect(
                    x + 18,
                    y + 86,
                    w.saturating_sub(36),
                    h.saturating_sub(104),
                    10,
                    theme::SURFACE_INSET,
                );
                let output =
                    core::str::from_utf8(&self.terminal_output[..self.terminal_output_len])
                        .unwrap_or("");
                let prompt_y = y + h.saturating_sub(54);
                let line_height = font::line_height(1);
                let output_lines = prompt_y.saturating_sub(y + 104) / line_height;
                for (row, line) in output.lines().take(output_lines).enumerate() {
                    framebuffer.draw_monospace_text(
                        x + 28,
                        y + 100 + row * line_height,
                        line,
                        theme::TEXT_SECONDARY,
                    );
                }
                let directory = self.ramfs.name(self.terminal_directory).unwrap_or("Home");
                let prompt_prefix = if self.terminal_directory == 0 {
                    "yvano@yvano:~$ "
                } else {
                    "yvano@yvano:/"
                };
                framebuffer.draw_monospace_text(x + 28, prompt_y, prompt_prefix, theme::ACCENT);
                if self.terminal_directory != 0 {
                    framebuffer.draw_monospace_text(
                        x + 28 + prompt_prefix.len() * 10,
                        prompt_y,
                        directory,
                        theme::ACCENT,
                    );
                    framebuffer.draw_monospace_text(
                        x + 28 + (prompt_prefix.len() + directory.chars().count()) * 10,
                        prompt_y,
                        "$ ",
                        theme::ACCENT,
                    );
                }
                let text =
                    core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
                let prompt_chars = prompt_prefix.len()
                    + if self.terminal_directory == 0 {
                        0
                    } else {
                        directory.chars().count() + 2
                    };
                let input_x = x + 28 + prompt_chars * 10;
                framebuffer.draw_monospace_text(input_x, prompt_y, text, theme::TEXT_PRIMARY);
                if self.terminal_is_active() {
                    framebuffer.fill_rounded_rect(
                        input_x + text.chars().count().saturating_mul(10),
                        prompt_y,
                        2,
                        17,
                        1,
                        theme::TEXT_PRIMARY,
                    );
                }
                if h >= 230 {
                    framebuffer.draw_text(
                        x + 22,
                        y + h - 26,
                        "YERLESIK KABUK  /  RAMFS GECICIDIR",
                        theme::TEXT_MUTED,
                        1,
                    );
                }
            }
        }

        framebuffer.fill_rounded_rect(
            x + w.saturating_sub(18),
            y + h.saturating_sub(18),
            12,
            12,
            4,
            theme::ACCENT,
        );
    }

    /// Draw the pointer on the back buffer, keeping what it covers.
    fn show_cursor(&mut self, framebuffer: &mut Framebuffer) -> (usize, usize, usize, usize) {
        framebuffer.clear_clip();
        let kind = self.cursor_kind();
        let rect = cursor::bounds(self.cursor_x, self.cursor_y, kind, self.width, self.height);
        framebuffer.save_under(rect.0, rect.1, rect.2, rect.3);
        cursor::draw(framebuffer, self.cursor_x, self.cursor_y, kind);
        rect
    }

    fn cursor_over_resize_handle(&self) -> bool {
        self.windows
            .iter()
            .filter(|window| {
                window.open
                    && !window.minimized
                    && self.cursor_x >= window.x
                    && self.cursor_x < window.x + window.width
                    && self.cursor_y >= window.y
                    && self.cursor_y < window.y + window.height
            })
            .max_by_key(|window| window.z)
            .is_some_and(|window| {
                self.cursor_x >= window.x + window.width.saturating_sub(22)
                    && self.cursor_y >= window.y + window.height.saturating_sub(22)
            })
    }

    fn cursor_kind(&self) -> CursorKind {
        if let Some(gesture) = self.gesture {
            match gesture {
                WindowGesture::Move { .. } => CursorKind::Arrow,
                WindowGesture::Resize { .. } => CursorKind::ResizeDiagonal,
            }
        } else if self.cursor_over_resize_handle() {
            CursorKind::ResizeDiagonal
        } else if self.cursor_over_text_field() {
            CursorKind::IBeam
        } else if self.cursor_over_click_target() {
            CursorKind::Hand
        } else {
            CursorKind::Arrow
        }
    }

    fn cursor_over_click_target(&self) -> bool {
        if self.dock.slot_at(self.cursor_x, self.cursor_y).is_some() {
            return true;
        }
        let (bell_x, bell_y, bell_width, bell_height) = self.notification_button_bounds();
        if (bell_x..bell_x + bell_width).contains(&self.cursor_x)
            && (bell_y..bell_y + bell_height).contains(&self.cursor_y)
        {
            return true;
        }

        if self.menu_open {
            let (menu_x, menu_y, menu_width, _) = self.start_menu_bounds();
            if self.menu_hover_target().is_some()
                || ((menu_x + 16..menu_x + menu_width - 16).contains(&self.cursor_x)
                    && (menu_y + 61..menu_y + 95).contains(&self.cursor_y))
            {
                return true;
            }
        }
        if self.context_menu_open {
            let bounds = self.context_menu_bounds(
                (self.context_menu_x, self.context_menu_y),
                self.context_menu_kind,
            );
            if (bounds.x..bounds.x + bounds.width).contains(&self.cursor_x)
                && (bounds.y..bounds.y + bounds.height).contains(&self.cursor_y)
            {
                return true;
            }
        }

        if self.settings_wallpaper_target().is_some() {
            return true;
        }

        self.windows
            .iter()
            .filter(|window| {
                window.open
                    && !window.minimized
                    && self.cursor_x >= window.x
                    && self.cursor_x < window.x + window.width
                    && self.cursor_y >= window.y
                    && self.cursor_y < window.y + WINDOW_HEADER
            })
            .max_by_key(|window| window.z)
            .is_some_and(|window| {
                let local_x = self.cursor_x.saturating_sub(window.x);
                (18..88).contains(&local_x)
            })
            || self
                .windows
                .iter()
                .filter(|window| {
                    window.open
                        && !window.minimized
                        && window.app == App::Files
                        && self.cursor_x >= window.x
                        && self.cursor_x < window.x + window.width
                        && self.cursor_y >= window.y
                        && self.cursor_y < window.y + window.height
                })
                .max_by_key(|window| window.z)
                .is_some_and(|window| {
                    let local_x = self.cursor_x.saturating_sub(window.x);
                    let local_y = self.cursor_y.saturating_sub(window.y);
                    (57..88).contains(&local_y)
                        || ((24..144).contains(&local_x) && (126..234).contains(&local_y))
                        || (local_x >= 158 && local_y >= 130)
                })
    }

    fn settings_wallpaper_target(&self) -> Option<(usize, Wallpaper)> {
        let (index, window) = self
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
            .max_by_key(|(_, window)| window.z)?;
        if window.app != App::Settings {
            return None;
        }
        let columns = if window.width >= 420 { 2 } else { 1 };
        let rows = Wallpaper::ALL.len().div_ceil(columns);
        if window.height < 112 + rows * 54 + 36 {
            return None;
        }
        let snapshot = WindowSnapshot {
            app: window.app,
            x: window.x,
            y: window.y,
            width: window.width,
            height: window.height,
            z: window.z,
            open: window.open,
            minimized: window.minimized,
            maximized: window.maximized,
        };
        Wallpaper::ALL.into_iter().find_map(|wallpaper| {
            let bounds = Self::settings_wallpaper_bounds(snapshot, wallpaper);
            (self.cursor_x >= bounds.x
                && self.cursor_x < bounds.x + bounds.width
                && self.cursor_y >= bounds.y
                && self.cursor_y < bounds.y + bounds.height)
                .then_some((index, wallpaper))
        })
    }

    fn settings_wallpaper_bounds(window: WindowSnapshot, wallpaper: Wallpaper) -> DamageRect {
        let columns = if window.width >= 420 { 2 } else { 1 };
        let index = Wallpaper::ALL
            .iter()
            .position(|candidate| *candidate == wallpaper)
            .unwrap_or(0);
        let tile_width = window.width.saturating_sub(44 + (columns - 1) * 8) / columns;
        DamageRect {
            x: window.x + 22 + (index % columns) * (tile_width + 8),
            y: window.y + 112 + (index / columns) * 54,
            width: tile_width,
            height: 46,
        }
    }

    fn taskbar_hover_target(&self) -> Option<u8> {
        if let Some(slot) = self.dock.slot_at(self.cursor_x, self.cursor_y) {
            return Some(slot as u8);
        }
        let (x, y, width, height) = self.notification_button_bounds();
        ((x..x + width).contains(&self.cursor_x) && (y..y + height).contains(&self.cursor_y))
            .then_some(5)
    }

    fn menu_hover_target(&self) -> Option<u8> {
        if !self.menu_open {
            return None;
        }
        for ordinal in 0..4 {
            let (x, y, width, height) = self.start_menu_card_bounds(ordinal);
            if (x..x + width).contains(&self.cursor_x)
                && (y..y + height).contains(&self.cursor_y)
                && self.search_result_at(ordinal).is_some()
            {
                return Some(ordinal as u8);
            }
        }
        for ordinal in 0..2 {
            let (x, y, width, height) = self.start_menu_power_button_bounds(ordinal);
            if (x..x + width).contains(&self.cursor_x) && (y..y + height).contains(&self.cursor_y) {
                return Some(
                    match (self.power_confirmation, self.power_failure, ordinal) {
                        (Some(_), _, 0) => 6,
                        (Some(_), _, _) => 7,
                        (_, Some(_), 0) => 8,
                        (_, Some(_), _) => 9,
                        _ if ordinal == 0 => 4,
                        _ => 5,
                    },
                );
            }
        }
        None
    }

    fn context_hover_target(&self) -> Option<usize> {
        if !self.context_menu_open {
            return None;
        }
        let x = self.context_menu_x;
        let y = self.context_menu_y;
        let item_count = if self.context_menu_kind == 2 || self.context_menu_kind == 3 {
            4
        } else {
            3
        };
        (0..item_count).find(|row| {
            let row_y = y + 34 + row * 28;
            (x + 6..x + 198).contains(&self.cursor_x)
                && (row_y..row_y + 26).contains(&self.cursor_y)
        })
    }

    fn file_hover_target(&self) -> Option<(usize, usize)> {
        if self.file_name_editing || self.file_preview.is_some() {
            return None;
        }
        let (index, window) = self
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
            .max_by_key(|(_, window)| window.z)?;
        if window.app != App::Files {
            return None;
        }
        let local_x = self.cursor_x.saturating_sub(window.x);
        let local_y = self.cursor_y.saturating_sub(window.y);
        if (24..144).contains(&local_x) && (126..234).contains(&local_y) {
            let row = local_y.saturating_sub(126) / 36;
            let selected = match row {
                0 => self.current_directory == 0,
                1 => {
                    self.current_directory
                        == self.root_directory_named("Belgeler").unwrap_or(usize::MAX)
                }
                2 => {
                    self.current_directory
                        == self.root_directory_named("Projeler").unwrap_or(usize::MAX)
                }
                _ => false,
            };
            return (!selected).then_some((index, row));
        }
        if local_x >= 158 && local_x < window.width.saturating_sub(18) && local_y >= 130 {
            let row = local_y.saturating_sub(130) / 30;
            if row < self.ramfs.child_count(self.current_directory).min(12)
                && let Some(entry) = self.ramfs.child_at(self.current_directory, row)
                && self.selected_entry != Some(entry)
            {
                return Some((index, row + 3));
            }
        }
        None
    }

    fn file_hover_damage(window: WindowSnapshot, region: usize) -> DamageRect {
        if region < 3 {
            DamageRect {
                x: window.x + 24,
                y: window.y + 126 + region * 36,
                width: 120,
                height: 30,
            }
        } else {
            DamageRect {
                x: window.x + 158,
                y: window.y + 130 + (region - 3) * 30,
                width: window.width.saturating_sub(176),
                height: 28,
            }
        }
    }

    fn window_control_hover_target(&self) -> Option<(usize, u8)> {
        let (index, window) = self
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
            .max_by_key(|(_, window)| window.z)?;
        if self.cursor_y >= window.y + WINDOW_HEADER {
            return None;
        }
        let local_x = self.cursor_x.saturating_sub(window.x);
        let button = if (18..36).contains(&local_x) {
            0
        } else if (42..60).contains(&local_x) {
            1
        } else if (66..84).contains(&local_x) {
            2
        } else {
            return None;
        };
        Some((index, button))
    }

    fn cursor_over_text_field(&self) -> bool {
        if self.search_active && self.menu_open {
            let (menu_x, menu_y, menu_width, _) = self.start_menu_bounds();
            if (menu_x + 16..menu_x + menu_width - 16).contains(&self.cursor_x)
                && (menu_y + 61..menu_y + 95).contains(&self.cursor_y)
            {
                return true;
            }
        }

        let Some(index) = self.active_window else {
            return false;
        };
        let window = self.windows[index];
        if !window.open
            || window.minimized
            || self.cursor_x < window.x + 18
            || self.cursor_x >= window.x + window.width.saturating_sub(18)
        {
            return false;
        }
        let local_y = self.cursor_y.saturating_sub(window.y);
        match window.app {
            App::Terminal => (window.height.saturating_sub(62)..window.height.saturating_sub(31))
                .contains(&local_y),
            App::Files if self.file_name_editing => {
                (57..88).contains(&local_y)
                    && self.cursor_x >= window.x + 264
                    && self.cursor_x < window.x + window.width.saturating_sub(126)
            }
            _ => false,
        }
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
        let menu_hover = self.menu_hover_target();
        let window_control_hover = self.window_control_hover_target();

        DesktopSnapshot {
            start_menu_open: self.menu_open,
            power_confirmation: self.power_confirmation,
            power_failure: self.power_failure,
            search_active: self.search_active,
            search_buffer: self.search_buffer,
            search_len: self.search_len,
            search_launches: self.search_launches,
            context_menu_open: self.context_menu_open,
            context_menu_position: (self.context_menu_x, self.context_menu_y),
            context_menu_kind: self.context_menu_kind,
            context_hover: self.context_hover_target(),
            active_window: self.active_window,
            cursor_on_taskbar: self.cursor_y >= self.height.saturating_sub(TASKBAR_HEIGHT),
            taskbar_hover: self.taskbar_hover_target(),
            menu_hover,
            power_button_pressed: self.buttons & 1 != 0
                && menu_hover.is_some_and(|target| target >= 4),
            window_control_hover,
            window_control_pressed: self.buttons & 1 != 0 && window_control_hover.is_some(),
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
            terminal_output_len: self.terminal_output_len,
            cursor: (self.cursor_x, self.cursor_y),
            cursor_kind: self.cursor_kind(),
            dock: self.dock.layout(),
            start_pressed: self.buttons & 1 != 0
                && self.dock.slot_at(self.cursor_x, self.cursor_y) == Some(0),
            top_window_position: top.map(|window| (window.x, window.y)),
            top_window_size: top.map(|window| (window.width, window.height)),
            top_window_maximized: top.map(|window| window.maximized),
            notification_open: self.notification_open,
            notification_len: self.notifications.len(),
            notification_unread: self.notifications.unread_count(),
            file_operations: self.file_operations,
            current_directory: self.current_directory,
            file_hover: self.file_hover_target(),
            selected_entry: self.selected_entry,
            file_preview: self.file_preview,
            file_name_editing: self.file_name_editing,
            file_name_len: self.file_name_len,
            // Only visible clock fields participate in redraw comparisons.
            clock: self
                .clock
                .map(|time| (time.hour, time.minute, time.day, time.month, time.year)),
            turkish_input_chars: self.turkish_input_chars,
            wallpaper: self.wallpaper,
            wallpaper_save_status: self.wallpaper_save_status,
        }
    }

    pub(super) fn handle_event(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::MouseMove { dx, dy } => {
                let old_x = self.cursor_x;
                let old_y = self.cursor_y;
                self.cursor_x = clamp_add(self.cursor_x, dx, self.width.saturating_sub(1));
                self.cursor_y = clamp_add(self.cursor_y, -dy, self.height.saturating_sub(1));
                self.dock.follow(self.cursor_x, self.cursor_y);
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
                    self.power_confirmation = None;
                    self.power_failure = None;
                    self.search_active = false;
                    self.search_buffer.fill(0);
                    self.search_len = 0;
                    self.context_menu_open = false;
                    if self.file_name_editing {
                        self.file_name_editing = false;
                        self.file_content_editing = false;
                        self.editing_entry = None;
                        self.file_name_buffer.fill(0);
                        self.file_name_len = 0;
                    }
                    return true;
                }
                if self.search_active && self.menu_open {
                    if !extended && scancode == 0x0E {
                        if self.search_len > 0 {
                            self.search_len -= 1;
                            while self.search_len > 0
                                && self.search_buffer[self.search_len] & 0xC0 == 0x80
                            {
                                self.search_len -= 1;
                            }
                            self.search_buffer[self.search_len..].fill(0);
                        }
                        return true;
                    }
                    if !extended && scancode == 0x1C {
                        if self.search_len > 0
                            && let Some(app) = self.search_result_at(0)
                        {
                            self.open_app(app);
                            self.search_launches = self.search_launches.saturating_add(1);
                            self.menu_open = false;
                            self.search_active = false;
                            self.search_buffer.fill(0);
                            self.search_len = 0;
                        }
                        return true;
                    }
                    if let Some(character) = character
                        && !character.is_control()
                    {
                        let mut encoded = [0u8; 4];
                        let bytes = character.encode_utf8(&mut encoded).as_bytes();
                        let end = self.search_len + bytes.len();
                        if end <= self.search_buffer.len() {
                            self.search_buffer[self.search_len..end].copy_from_slice(bytes);
                            self.search_len = end;
                        }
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
                        if self.file_content_editing {
                            if self.file_name_len < self.file_name_buffer.len() {
                                self.file_name_buffer[self.file_name_len] = b'\x0a';
                                self.file_name_len += 1;
                            }
                        } else {
                            self.commit_file_rename();
                        }
                        return true;
                    }
                    if let Some(character) = character
                        && !character.is_control()
                    {
                        let mut encoded = [0u8; 4];
                        let bytes = character.encode_utf8(&mut encoded).as_bytes();
                        let end = self.file_name_len + bytes.len();
                        let capacity = if self.file_content_editing {
                            self.file_name_buffer.len()
                        } else {
                            32
                        };
                        if end <= capacity {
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
        self.search_active = false;
        self.gesture = None;
        self.context_menu_window = None;
        self.context_menu_app = None;
        self.context_menu_file = None;

        let taskbar_y = self.height.saturating_sub(TASKBAR_HEIGHT);
        if self.cursor_y >= taskbar_y {
            self.context_menu_app = self
                .dock
                .slot_at(self.cursor_x, self.cursor_y)
                .and_then(|slot| slot.checked_sub(1))
                .and_then(dock_app_for_slot);
            self.context_menu_kind = if self.context_menu_app.is_some() {
                1
            } else {
                0
            };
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
                let local_x = self.cursor_x.saturating_sub(window.x);
                let local_y = self.cursor_y.saturating_sub(window.y);
                if window.app == App::Files
                    && local_x >= 158
                    && local_y >= 130
                    && self.file_preview.is_none()
                {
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

        let (bell_x, bell_y, bell_width, bell_height) = self.notification_button_bounds();
        if (bell_x..bell_x + bell_width).contains(&x) && (bell_y..bell_y + bell_height).contains(&y)
        {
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
                                    if self.entry_is_in_trash(entry)
                                        && let Some(trash) = self.root_directory_named("copkutusu")
                                        && self.ramfs.restore_from_trash(entry, trash)
                                    {
                                        self.selected_entry = Some(entry);
                                        self.file_operations =
                                            self.file_operations.saturating_add(1);
                                    } else if let Some(copy) = self.ramfs.copy_entry(entry) {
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
                                    let changed = if self.entry_is_in_trash(entry) {
                                        self.ramfs.delete(entry)
                                    } else if let Some(trash) =
                                        self.root_directory_named("copkutusu")
                                    {
                                        self.ramfs.move_to_trash(entry, trash)
                                    } else {
                                        false
                                    };
                                    if changed {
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
            match self.dock.slot_at(x, y) {
                Some(0) => {
                    self.menu_open = !self.menu_open;
                    self.power_confirmation = None;
                    self.power_failure = None;
                    self.search_active = false;
                    return;
                }
                Some(slot) => {
                    if let Some(app) = dock_app_for_slot(slot - 1) {
                        if let Some(index) = self.window_index_for_app(app) {
                            self.windows[index].minimized = false;
                            self.raise_window(index);
                        } else {
                            self.open_app(app);
                        }
                        self.menu_open = false;
                        self.search_active = false;
                        return;
                    }
                }
                None => {}
            }

            return;
        }

        if self.menu_open {
            let (menu_x, menu_y, menu_width, _) = self.start_menu_bounds();
            if (menu_x..menu_x + menu_width).contains(&x) {
                if (menu_y + 61..menu_y + 95).contains(&y) {
                    self.search_active = true;
                    return;
                }
                for ordinal in 0..2 {
                    let (button_x, button_y, button_width, button_height) =
                        self.start_menu_power_button_bounds(ordinal);
                    if !(button_x..button_x + button_width).contains(&x)
                        || !(button_y..button_y + button_height).contains(&y)
                    {
                        continue;
                    }
                    match (self.power_confirmation, self.power_failure, ordinal) {
                        (Some(_), _, 0) => self.power_confirmation = None,
                        (Some(action), _, _) => {
                            self.power_request = Some(action);
                            self.power_confirmation = None;
                        }
                        (None, Some(_), 0) => self.power_failure = None,
                        (None, Some(action), _) => self.power_request = Some(action),
                        (None, None, 0) => self.power_confirmation = Some(PowerAction::Shutdown),
                        (None, None, _) => self.power_confirmation = Some(PowerAction::Restart),
                    }
                    return;
                }
                for ordinal in 0..4 {
                    let (card_x, card_y, card_width, card_height) =
                        self.start_menu_card_bounds(ordinal);
                    if (card_x..card_x + card_width).contains(&x)
                        && (card_y..card_y + card_height).contains(&y)
                    {
                        if let Some(app) = self.search_result_at(ordinal) {
                            self.open_app(app);
                        }
                        self.menu_open = false;
                        self.search_active = false;
                        return;
                    }
                }
                self.menu_open = false;
                self.power_confirmation = None;
                self.power_failure = None;
                self.search_active = false;
                return;
            }
            self.menu_open = false;
            self.power_confirmation = None;
            self.power_failure = None;
            self.search_active = false;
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
            if local_y < WINDOW_HEADER && (18..36).contains(&local_x) {
                self.windows[index].open = false;
                self.windows[index].minimized = false;
                self.gesture = None;
                self.refresh_active_window();
                return;
            }
            if local_y < WINDOW_HEADER && (42..60).contains(&local_x) {
                self.windows[index].minimized = true;
                self.gesture = None;
                self.refresh_active_window();
                return;
            }
            if local_y < WINDOW_HEADER && (66..84).contains(&local_x) {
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
            if window.app == App::Settings && local_y >= WINDOW_HEADER {
                if let Some((settings_index, wallpaper)) = self.settings_wallpaper_target()
                    && settings_index == index
                    && self.wallpaper != wallpaper
                {
                    self.wallpaper = wallpaper;
                    self.wallpaper_save_pending = true;
                }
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

    fn search_result_at(&self, ordinal: usize) -> Option<App> {
        let query = core::str::from_utf8(&self.search_buffer[..self.search_len]).unwrap_or("");
        let mut matched = 0usize;
        for slot in 0..MAX_WINDOWS {
            let app = app_for_slot(slot)?;
            if !app_matches_query(app, query) {
                continue;
            }
            if matched == ordinal {
                return Some(app);
            }
            matched += 1;
        }
        None
    }

    fn handle_file_manager_click(&mut self, local_x: usize, local_y: usize, window_width: usize) {
        if self.file_name_editing {
            if self.file_content_editing {
                if (144..248).contains(&local_x) && (57..88).contains(&local_y) {
                    self.commit_file_content();
                } else if (window_width.saturating_sub(108)..window_width.saturating_sub(20))
                    .contains(&local_x)
                    && (57..88).contains(&local_y)
                {
                    self.file_name_editing = false;
                    self.file_content_editing = false;
                    self.editing_entry = None;
                    self.file_name_buffer.fill(0);
                    self.file_name_len = 0;
                }
            } else if (window_width.saturating_sub(126)..window_width.saturating_sub(20))
                .contains(&local_x)
                && (57..88).contains(&local_y)
            {
                self.commit_file_rename();
            }
            return;
        }

        if let Some(entry) = self.file_preview {
            if (144..248).contains(&local_x) && (57..88).contains(&local_y) {
                if let Some(content) = self.ramfs.content(entry) {
                    self.file_name_buffer.fill(0);
                    self.file_name_len = content.len().min(self.file_name_buffer.len());
                    self.file_name_buffer[..self.file_name_len]
                        .copy_from_slice(&content.as_bytes()[..self.file_name_len]);
                    self.editing_entry = Some(entry);
                    self.file_name_editing = true;
                    self.file_content_editing = true;
                }
                return;
            }
            if (window_width.saturating_sub(108)..window_width.saturating_sub(20))
                .contains(&local_x)
                && (57..88).contains(&local_y)
            {
                self.file_preview = None;
                self.file_content_editing = false;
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

        if (24..144).contains(&local_x) && (126..270).contains(&local_y) {
            let place = local_y.saturating_sub(126) / 36;
            self.current_directory = match place {
                0 => 0,
                1 => self.root_directory_named("Belgeler").unwrap_or(0),
                2 => self.root_directory_named("Projeler").unwrap_or(0),
                3 => self.root_directory_named("copkutusu").unwrap_or(0),
                _ => self.current_directory,
            };
            self.file_preview = None;
            self.file_content_editing = false;
            self.selected_entry = None;
            return;
        }

        if local_x >= 158 && local_y >= 130 {
            let row = local_y.saturating_sub(130) / 30;
            if let Some(entry) = self.ramfs.child_at(self.current_directory, row) {
                self.selected_entry = Some(entry);
                if self.ramfs.is_directory(entry) {
                    self.current_directory = entry;
                    self.selected_entry = None;
                } else {
                    self.file_preview = Some(entry);
                    self.file_content_editing = false;
                }
            }
        }
    }

    fn root_directory_named(&self, name: &str) -> Option<usize> {
        self.ramfs.find_child(0, name).or_else(|| {
            (0..self.ramfs.child_count(0))
                .filter_map(|row| self.ramfs.child_at(0, row))
                .find(|entry| self.ramfs.name(*entry) == Some(name))
        })
    }

    fn entry_is_in_trash(&self, entry: usize) -> bool {
        self.root_directory_named("copkutusu")
            .is_some_and(|trash| self.ramfs.parent(entry) == Some(trash))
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
        self.file_content_editing = false;
        self.editing_entry = None;
        self.file_name_buffer.fill(0);
        self.file_name_len = 0;
    }

    fn commit_file_content(&mut self) {
        if let Some(entry) = self.editing_entry
            && let Ok(content) = core::str::from_utf8(&self.file_name_buffer[..self.file_name_len])
            && self.ramfs.write_file(entry, content)
        {
            self.selected_entry = Some(entry);
            self.file_operations = self.file_operations.saturating_add(1);
        }
        self.file_name_editing = false;
        self.file_content_editing = false;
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
        let command =
            core::str::from_utf8(&self.terminal_buffer[..self.terminal_len]).unwrap_or("");
        let mut output = [0; 256];
        let mut output_len = 0usize;
        let mut mutated_filesystem = false;
        let mut words = command.split_ascii_whitespace();

        if let Some(operation) = words.next() {
            let operation = match operation {
                value
                    if value.eq_ignore_ascii_case("help")
                        || value.eq_ignore_ascii_case("yardim") =>
                {
                    "help"
                }
                value
                    if value.eq_ignore_ascii_case("clear")
                        || value.eq_ignore_ascii_case("temizle") =>
                {
                    "clear"
                }
                value
                    if value.eq_ignore_ascii_case("about")
                        || value.eq_ignore_ascii_case("hakkinda") =>
                {
                    "about"
                }
                value
                    if value.eq_ignore_ascii_case("status")
                        || value.eq_ignore_ascii_case("durum") =>
                {
                    "status"
                }
                value if value.eq_ignore_ascii_case("ls") || value.eq_ignore_ascii_case("dir") => {
                    "ls"
                }
                value if value.eq_ignore_ascii_case("pwd") => "pwd",
                value if value.eq_ignore_ascii_case("cd") => "cd",
                value
                    if value.eq_ignore_ascii_case("cat") || value.eq_ignore_ascii_case("read") =>
                {
                    "cat"
                }
                value if value.eq_ignore_ascii_case("mkdir") => "mkdir",
                value if value.eq_ignore_ascii_case("touch") => "touch",
                value if value.eq_ignore_ascii_case("write") => "write",
                value if value.eq_ignore_ascii_case("cp") => "cp",
                value
                    if value.eq_ignore_ascii_case("mv") || value.eq_ignore_ascii_case("rename") =>
                {
                    "mv"
                }
                value if value.eq_ignore_ascii_case("rm") => "rm",
                value if value.eq_ignore_ascii_case("trash") => "trash",
                value if value.eq_ignore_ascii_case("restore") => "restore",
                value if value.eq_ignore_ascii_case("empty-trash") => "empty-trash",
                value => value,
            };
            match operation {
                "help" => {
                    append_terminal_line(&mut output, &mut output_len, "help  ls  pwd  cd  cat");
                    append_terminal_line(
                        &mut output,
                        &mut output_len,
                        "mkdir  touch  write  cp  mv  rm",
                    );
                    append_terminal_line(
                        &mut output,
                        &mut output_len,
                        "trash  restore  empty-trash",
                    );
                    append_terminal_line(&mut output, &mut output_len, "clear  about  status");
                    append_terminal_line(
                        &mut output,
                        &mut output_len,
                        "Only built-ins run; storage is volatile RAMFS.",
                    );
                }
                "clear" => {}
                "about" => append_terminal_line(
                    &mut output,
                    &mut output_len,
                    "YVANO OS 0.3.6 | Rust x86_64 UEFI kernel",
                ),
                "status" => append_terminal_line(
                    &mut output,
                    &mut output_len,
                    "UEFI GOP + PS/2 | volatile RAMFS + reversible trash | no process execution",
                ),
                "pwd" => {
                    if self.terminal_directory == 0 {
                        append_terminal_line(&mut output, &mut output_len, "/Home");
                    } else {
                        let mut ancestors = [0usize; 32];
                        let mut count = 0usize;
                        let mut current = self.terminal_directory;
                        while current != 0 && count < ancestors.len() {
                            ancestors[count] = current;
                            count += 1;
                            let Some(parent) = self.ramfs.parent(current) else {
                                break;
                            };
                            current = parent;
                        }
                        append_terminal_text(&mut output, &mut output_len, "/Home");
                        for index in ancestors[..count].iter().rev() {
                            append_terminal_text(&mut output, &mut output_len, "/");
                            if let Some(name) = self.ramfs.name(*index) {
                                append_terminal_text(&mut output, &mut output_len, name);
                            }
                        }
                        append_terminal_text(&mut output, &mut output_len, "\n");
                    }
                }
                "ls" => {
                    let directory = match words.next() {
                        Some(path) => self
                            .resolve_terminal_path(path)
                            .filter(|index| self.ramfs.is_directory(*index)),
                        None => Some(self.terminal_directory),
                    };
                    if let Some(directory) = directory {
                        let count = self.ramfs.child_count(directory);
                        if count == 0 {
                            append_terminal_line(&mut output, &mut output_len, "(empty)");
                        }
                        for ordinal in 0..count {
                            if let Some(index) = self.ramfs.child_at(directory, ordinal)
                                && let Some(name) = self.ramfs.name(index)
                            {
                                append_terminal_text(&mut output, &mut output_len, name);
                                append_terminal_line(
                                    &mut output,
                                    &mut output_len,
                                    if self.ramfs.is_directory(index) {
                                        "/"
                                    } else {
                                        ""
                                    },
                                );
                            }
                        }
                    } else {
                        append_terminal_line(&mut output, &mut output_len, "Not a directory.");
                    }
                }
                "cd" => {
                    if let Some(path) = words.next()
                        && let Some(directory) = self
                            .resolve_terminal_path(path)
                            .filter(|index| self.ramfs.is_directory(*index))
                    {
                        self.terminal_directory = directory;
                    } else {
                        append_terminal_line(&mut output, &mut output_len, "Directory not found.");
                    }
                }
                "cat" => {
                    if let Some(path) = words.next()
                        && let Some(index) = self.resolve_terminal_path(path)
                        && let Some(content) = self.ramfs.content(index)
                    {
                        append_terminal_line(&mut output, &mut output_len, content);
                    } else {
                        append_terminal_line(&mut output, &mut output_len, "File not found.");
                    }
                }
                "mkdir" => {
                    if let Some(path) = words.next()
                        && let Some((parent, name)) = self.terminal_parent_and_name(path)
                        && self.ramfs.create_directory(parent, name).is_some()
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "Directory created.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "mkdir: invalid path or name.",
                        );
                    }
                }
                "touch" => {
                    if let Some(path) = words.next()
                        && let Some((parent, name)) = self.terminal_parent_and_name(path)
                    {
                        match self.ramfs.find_child(parent, name) {
                            Some(index) if !self.ramfs.is_directory(index) => {
                                append_terminal_line(
                                    &mut output,
                                    &mut output_len,
                                    "File already exists.",
                                );
                            }
                            Some(_) => append_terminal_line(
                                &mut output,
                                &mut output_len,
                                "A directory has that name.",
                            ),
                            None if self.ramfs.create_file(parent, name, "").is_some() => {
                                mutated_filesystem = true;
                                append_terminal_line(&mut output, &mut output_len, "File created.");
                            }
                            None => append_terminal_line(
                                &mut output,
                                &mut output_len,
                                "Filesystem is full.",
                            ),
                        }
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "touch: invalid path or name.",
                        );
                    }
                }
                "write" => {
                    let arguments = command
                        .split_once(' ')
                        .map(|(_, remainder)| remainder.trim_start());
                    if let Some((path, content)) = arguments.and_then(|value| value.split_once(' '))
                        && let Some(index) = self.resolve_terminal_path(path)
                        && self.ramfs.write_file(index, content)
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "File written.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "Usage: write <file> <text...> (max 256 bytes).",
                        );
                    }
                }
                "cp" => {
                    if let Some(path) = words.next()
                        && let Some(index) = self.resolve_terminal_path(path)
                        && self.ramfs.copy_entry(index).is_some()
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "Copy created.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "cp: source unavailable.",
                        );
                    }
                }
                "mv" => {
                    if let (Some(path), Some(name)) = (words.next(), words.next())
                        && let Some(index) = self.resolve_terminal_path(path)
                        && self.ramfs.rename(index, name)
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "Entry renamed.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "Usage: mv <path> <new-name>.",
                        );
                    }
                }
                "rm" => {
                    if let Some(path) = words.next()
                        && let Some(index) = self.resolve_terminal_path(path)
                        && let Some(trash) = self.root_directory_named("copkutusu")
                        && self.ramfs.move_to_trash(index, trash)
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "Moved to trash.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "rm: entry unavailable or name already exists in trash.",
                        );
                    }
                }
                "trash" => {
                    if let Some(trash) = self.root_directory_named("copkutusu") {
                        let count = self.ramfs.child_count(trash);
                        if count == 0 {
                            append_terminal_line(&mut output, &mut output_len, "Trash is empty.");
                        }
                        for ordinal in 0..count {
                            if let Some(entry) = self.ramfs.child_at(trash, ordinal)
                                && let Some(name) = self.ramfs.name(entry)
                            {
                                append_terminal_line(&mut output, &mut output_len, name);
                            }
                        }
                    }
                }
                "restore" => {
                    if let Some(path) = words.next()
                        && let Some(index) = self.resolve_terminal_path(path)
                        && let Some(trash) = self.root_directory_named("copkutusu")
                        && self.ramfs.restore_from_trash(index, trash)
                    {
                        mutated_filesystem = true;
                        append_terminal_line(&mut output, &mut output_len, "Entry restored.");
                    } else {
                        append_terminal_line(
                            &mut output,
                            &mut output_len,
                            "Usage: restore <trash-path>.",
                        );
                    }
                }
                "empty-trash" => {
                    if let Some(trash) = self.root_directory_named("copkutusu") {
                        let removed = self.ramfs.empty_trash(trash);
                        mutated_filesystem = removed > 0;
                        append_terminal_line(&mut output, &mut output_len, "Trash emptied.");
                    }
                }
                _ => append_terminal_line(
                    &mut output,
                    &mut output_len,
                    "Unknown command. Type help.",
                ),
            }
        }

        self.terminal_output = output;
        self.terminal_output_len = output_len;
        self.terminal_len = 0;
        self.terminal_buffer.fill(0);
        self.terminal_commands = self.terminal_commands.saturating_add(1);
        if mutated_filesystem {
            self.file_operations = self.file_operations.saturating_add(1);
        }
    }

    fn resolve_terminal_path(&self, path: &str) -> Option<usize> {
        if path == "/" || path == "~" || path == "/Home" {
            return Some(0);
        }
        let mut current = if path.starts_with('/') {
            0
        } else {
            self.terminal_directory
        };
        for component in path.split('/') {
            match component {
                "" | "." => {}
                ".." => current = self.ramfs.parent(current).unwrap_or(0),
                "Home" if current == 0 => {}
                name => {
                    if !self.ramfs.is_directory(current) {
                        return None;
                    }
                    current = self.ramfs.find_child(current, name)?;
                }
            }
        }
        Some(current)
    }

    fn terminal_parent_and_name<'a>(&self, path: &'a str) -> Option<(usize, &'a str)> {
        let path = path.trim_end_matches('/');
        let (parent_path, name) = path.rsplit_once('/').unwrap_or(("", path));
        if name.is_empty() {
            return None;
        }
        let parent = if parent_path.is_empty() {
            if path.starts_with('/') {
                0
            } else {
                self.terminal_directory
            }
        } else {
            self.resolve_terminal_path(parent_path)?
        };
        self.ramfs.is_directory(parent).then_some((parent, name))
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

fn draw_wallpaper(
    framebuffer: &mut Framebuffer,
    width: usize,
    height: usize,
    wallpaper: Wallpaper,
) {
    // Reproduce the original 3.1 graphite-blue gradient and layered ridge
    // silhouette, scaled from normalized screen coordinates.
    let (clip_left, clip_top, clip_right, clip_bottom) = framebuffer.clip_bounds();

    if clip_left >= clip_right || clip_top >= clip_bottom {
        return;
    }

    for y in clip_top..clip_bottom {
        let progress = y.saturating_mul(100) / height.max(1);
        let glow_distance = progress.abs_diff(48);
        let glow = 12usize.saturating_sub(glow_distance / 2);
        let (red, green, blue) = wallpaper.gradient_rgb(progress, glow);
        let color =
            ((red.min(255) as u32) << 16) | ((green.min(255) as u32) << 8) | blue.min(255) as u32;
        framebuffer.fill_rect(clip_left, y, clip_right - clip_left, 1, color);
    }

    let h = height;
    let ridge_colors = wallpaper.ridge_colors();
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
        ridge_colors[0],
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
        ridge_colors[1],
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
        ridge_colors[2],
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
        ridge_colors[3],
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

    let (clip_left, _, clip_right, clip_bottom) = framebuffer.clip_bounds();

    let start_x = clip_left.min(width);
    let end_x = clip_right.min(width);

    if start_x >= end_x {
        return;
    }

    for x in start_x..end_x {
        let scaled = x.saturating_mul(5);
        let segment = (scaled / width).min(4);
        let remainder = scaled.saturating_sub(segment * width);
        let start = points[segment] as i64;
        let end = points[segment + 1] as i64;
        let denominator = width as i64;
        let numerator = start * denominator + (end - start) * remainder as i64;
        let y = numerator.div_euclid(denominator) as usize;
        let fraction = numerator.rem_euclid(denominator) as usize;
        let edge_y = y.min(height.saturating_sub(1));
        if edge_y >= clip_bottom {
            continue;
        }
        let coverage = ((width.saturating_sub(fraction) * usize::from(u8::MAX)) / width)
            .min(usize::from(u8::MAX));
        framebuffer.draw_pixel_alpha(x, edge_y, color, coverage as u8);
        framebuffer.fill_rect(
            x,
            edge_y.saturating_add(1),
            1,
            height.saturating_sub(edge_y.saturating_add(1)),
            color,
        );
    }
}

fn append_terminal_text(output: &mut [u8; 256], length: &mut usize, text: &str) {
    let remaining = output.len().saturating_sub(*length);
    let mut copied = text.len().min(remaining);
    while !text.is_char_boundary(copied) {
        copied -= 1;
    }
    output[*length..*length + copied].copy_from_slice(&text.as_bytes()[..copied]);
    *length += copied;
}

fn append_terminal_line(output: &mut [u8; 256], length: &mut usize, text: &str) {
    append_terminal_text(output, length, text);
    append_terminal_text(output, length, "\n");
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
        1 => Some(App::SystemInfo),
        2 => Some(App::Settings),
        3 => Some(App::Terminal),
        _ => None,
    }
}

fn app_card_subtitle(app: App) -> &'static str {
    match app {
        App::Files => "Dosyalar ve klasörler",
        App::SystemInfo => "Çekirdek ve aygıt durumu",
        App::Settings => "Salt okunur sistem durumu",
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

fn app_matches_query(app: App, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let aliases = match app {
        App::Files => "files file manager dosyalar dosya",
        App::SystemInfo => "system info system information sistem bilgi",
        App::Settings => "settings ayarlar",
        App::Terminal => "terminal console",
    };
    aliases
        .as_bytes()
        .windows(query.len())
        .any(|candidate| candidate.eq_ignore_ascii_case(query.as_bytes()))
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

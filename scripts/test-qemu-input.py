#!/usr/bin/env python3
"""Exercise the guest's PS/2 path through QEMU's emulated input devices.

This is an emulator integration test. It does not represent a physical USB,
touchpad, or laptop keyboard test.
"""

from __future__ import annotations

import json
import re
import socket
import struct
import sys
import time
import zlib
from pathlib import Path
from typing import Any


class QmpClient:
    def __init__(self, socket_path: Path) -> None:
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(4.0)
        deadline = time.monotonic() + 12.0
        while True:
            try:
                self.sock.connect(str(socket_path))
                break
            except (FileNotFoundError, ConnectionRefusedError):
                if time.monotonic() >= deadline:
                    raise TimeoutError(f"QMP socket did not appear: {socket_path}")
                time.sleep(0.05)

        greeting = self._read_message()
        if "QMP" not in greeting:
            raise RuntimeError(f"Unexpected QMP greeting: {greeting}")
        self._next_id = 1
        self.command("qmp_capabilities")

    def close(self) -> None:
        self.sock.close()

    def _read_message(self) -> dict[str, Any]:
        buffer = getattr(self, "_buffer", b"")
        while b"\n" not in buffer:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("QMP socket closed")
            buffer += chunk
        line, buffer = buffer.split(b"\n", 1)
        self._buffer = buffer
        return json.loads(line.decode("utf-8"))

    def command(self, name: str, arguments: dict[str, Any] | None = None) -> None:
        command_id = self._next_id
        self._next_id += 1
        payload: dict[str, Any] = {"execute": name, "id": command_id}
        if arguments is not None:
            payload["arguments"] = arguments
        self.sock.sendall(json.dumps(payload).encode("utf-8") + b"\r\n")

        while True:
            response = self._read_message()
            if response.get("id") != command_id:
                continue
            if "error" in response:
                raise RuntimeError(f"QMP {name} failed: {response['error']}")
            return

    def input_events(self, events: list[dict[str, Any]]) -> None:
        self.command("input-send-event", {"events": events})

    def screendump(self, destination: Path) -> tuple[int, int, bytes]:
        destination.parent.mkdir(parents=True, exist_ok=True)
        ppm_path = destination.with_suffix(".ppm")
        self.command("screendump", {"filename": str(ppm_path.resolve())})
        time.sleep(0.2)
        frame = ppm_to_png(ppm_path, destination)
        ppm_path.unlink(missing_ok=True)
        return frame


def ppm_to_png(source: Path, destination: Path) -> tuple[int, int, bytes]:
    """Convert QEMU's raw PPM screendump to a standards-compliant PNG."""
    data = source.read_bytes()
    cursor = 0

    def read_token() -> bytes:
        nonlocal cursor
        while cursor < len(data):
            if data[cursor] in b" \t\r\n":
                cursor += 1
            elif data[cursor] == ord("#"):
                newline = data.find(b"\n", cursor)
                cursor = len(data) if newline < 0 else newline + 1
            else:
                break
        start = cursor
        while cursor < len(data) and data[cursor] not in b" \t\r\n#":
            cursor += 1
        if start == cursor:
            raise ValueError("Invalid PPM header")
        return data[start:cursor]

    if read_token() != b"P6":
        raise ValueError("QEMU screendump is not a binary PPM (P6)")
    width = int(read_token())
    height = int(read_token())
    max_value = int(read_token())
    if width <= 0 or height <= 0 or max_value != 255:
        raise ValueError(f"Unsupported PPM dimensions or depth: {width}x{height}, {max_value}")

    if data[cursor:cursor + 2] == b"\r\n":
        cursor += 2
    elif cursor < len(data) and data[cursor] in b" \t\r\n":
        cursor += 1
    pixels = data[cursor:]
    expected_size = width * height * 3
    if len(pixels) != expected_size:
        raise ValueError(f"Invalid PPM pixel payload: expected {expected_size}, got {len(pixels)}")

    scanlines = bytearray()
    stride = width * 3
    for row in range(height):
        scanlines.append(0)
        start = row * stride
        scanlines.extend(pixels[start:start + stride])

    def chunk(kind: bytes, payload: bytes) -> bytes:
        block = kind + payload
        return (
            struct.pack(">I", len(payload))
            + block
            + struct.pack(">I", zlib.crc32(block) & 0xFFFFFFFF)
        )

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(bytes(scanlines), level=6))
    png += chunk(b"IEND", b"")
    destination.write_bytes(png)
    return width, height, pixels


def wait_for_log(log_path: Path, marker: str, timeout: float = 6.0) -> str:
    deadline = time.monotonic() + timeout
    latest = ""
    while time.monotonic() < deadline:
        try:
            latest = log_path.read_text(encoding="utf-8", errors="replace")
        except FileNotFoundError:
            pass
        if marker in latest:
            return latest
        time.sleep(0.05)
    raise TimeoutError(f"Timed out waiting for serial marker: {marker}\n{latest[-3000:]}")


def wait_for_log_count(
    log_path: Path, marker: str, expected_count: int, timeout: float = 6.0
) -> str:
    deadline = time.monotonic() + timeout
    latest = ""
    while time.monotonic() < deadline:
        try:
            latest = log_path.read_text(encoding="utf-8", errors="replace")
        except FileNotFoundError:
            pass
        if latest.count(marker) >= expected_count:
            return latest
        time.sleep(0.05)
    raise TimeoutError(
        f"Timed out waiting for {expected_count} occurrences of {marker}:\n{latest[-3000:]}"
    )


def wait_for_window_drag_position(
    log_path: Path, expected_count: int
) -> tuple[int, int, int, int]:
    log = wait_for_log_count(
        log_path, "Desktop window drag position: ", expected_count, timeout=8.0
    )
    positions = re.findall(
        r"Desktop window drag position: (\d+),(\d+); cursor: (\d+),(\d+)", log
    )
    if len(positions) < expected_count:
        raise RuntimeError(f"Missing window drag coordinates in serial log:\n{log[-2000:]}")
    window_x, window_y, cursor_x, cursor_y = positions[-1]
    return int(window_x), int(window_y), int(cursor_x), int(cursor_y)


def dock_geometry(width: int, height: int) -> tuple[int, int, int, int, list[int]]:
    """Mirror of kernel/src/dock.rs rest layout."""
    base = max(28, min(38, min(width, height) // 19))
    gap = base * 6 // 19
    left = (width - (5 * base + 4 * gap + 8 + 24)) // 2
    centers = [left + 12 + s * (base + gap) + (8 if s else 0) + base // 2 for s in range(5)]
    return centers[0], height - 13 - base // 2, height - 58, 52, centers[1:]


def start_menu_geometry(width: int, height: int) -> tuple[int, int, int, int]:
    menu_width = min(440, width - 24)
    menu_height = min(392, height - (68 + 24))
    menu_x = (width - menu_width) // 2
    menu_y = height - (68 + menu_height + 12)
    card_width = (menu_width - 40) // 2
    card_height = min(70, (menu_height - 182 - 8 + 1) // 2)
    return menu_x, menu_y, card_width, card_height


CURSOR_DIR = Path(__file__).resolve().parent.parent / "kernel/assets/cursors/w11-light"


def load_cursor(name: str) -> tuple[int, int, list[tuple[int, int, bytes]]]:
    """Hotspot and fully opaque RGB pixels of a 32x32, 32-bit .cur file."""
    data = (CURSOR_DIR / f"{name}.cur").read_bytes()
    hot_x, hot_y = struct.unpack_from("<HH", data, 10)
    offset = struct.unpack_from("<I", data, 18)[0]
    xor = offset + struct.unpack_from("<I", data, offset)[0]
    opaque = []
    for y in range(32):
        for x in range(32):
            blue, green, red, alpha = data[xor + (31 - y) * 128 + x * 4 :][:4]
            if alpha == 255:
                opaque.append((x, y, bytes((red, green, blue))))
    return hot_x, hot_y, opaque


CURSORS = {name: load_cursor(name) for name in ("arrow", "hand", "ibeam", "sizenwse")}


def assert_cursor_visible(
    frame: tuple[int, int, bytes], x: int, y: int, label: str
) -> None:
    width, height, pixels = frame
    for name, (hot_x, hot_y, opaque) in CURSORS.items():
        left, top = max(0, x - hot_x), max(0, y - hot_y)
        visible = [(dx, dy, c) for dx, dy, c in opaque if left + dx < width and top + dy < height]
        if visible and all(
            pixels[((top + dy) * width + left + dx) * 3 :][:3] == c for dx, dy, c in visible
        ):
            print(f"Cursor pixels exact: PASS ({label}, {name})")
            return
    raise RuntimeError(f"Cursor missing or damaged: {label} at {x},{y}")


def assert_same_visual_frame(
    first: tuple[int, int, bytes],
    second: tuple[int, int, bytes],
    width: int,
    height: int,
    label: str,
) -> None:
    if first[:2] != (width, height) or second[:2] != (width, height):
        raise RuntimeError(f"Unexpected framebuffer dimensions during {label}")

    _, _, first_pixels = first
    _, _, second_pixels = second
    stride = width * 3
    # The taskbar clock is refreshed independently from the desktop and can
    # cross the screenshot interval. Ignore only the clock-side taskbar strip.
    clock_left = max(0, width - 190)
    clock_right = width
    clock_top = max(0, height - 68)
    clock_bottom = height
    for y in range(height):
        start = y * stride
        if clock_top <= y < clock_bottom:
            left_end = start + clock_left * 3
            right_start = start + clock_right * 3
            if (
                first_pixels[start:left_end] != second_pixels[start:left_end]
                or first_pixels[right_start:start + stride]
                != second_pixels[right_start:start + stride]
            ):
                raise RuntimeError(f"Framebuffer changed outside clock area ({label}, row {y})")
        else:
            if first_pixels[start:start + stride] != second_pixels[start:start + stride]:
                raise RuntimeError(f"Framebuffer changed outside clock area ({label}, row {y})")


def assert_region_changed(
    first: tuple[int, int, bytes],
    second: tuple[int, int, bytes],
    bounds: tuple[int, int, int, int],
    label: str,
) -> None:
    if first[:2] != second[:2]:
        raise RuntimeError(f"Framebuffer dimensions changed during {label}")
    width, _, first_pixels = first
    _, _, second_pixels = second
    x, y, region_width, region_height = bounds
    stride = width * 3
    for row in range(y, y + region_height):
        start = row * stride + x * 3
        end = start + region_width * 3
        if first_pixels[start:end] != second_pixels[start:end]:
            return
    raise RuntimeError(f"Pressed/released control did not redraw: {label}")


def assert_stable_frame(
    qmp: QmpClient, screenshot_dir: Path, width: int, height: int, label: str
) -> None:
    time.sleep(0.35)
    first = qmp.screendump(screenshot_dir / f"stable-{label}-before.png")
    time.sleep(1.1)
    second = qmp.screendump(screenshot_dir / f"stable-{label}-after.png")
    assert_same_visual_frame(first, second, width, height, label)
    print(f"Framebuffer stationary-frame comparison: PASS ({label})")


def start_menu_card_center(width: int, height: int, ordinal: int) -> tuple[int, int]:
    menu_x, menu_y, card_width, card_height = start_menu_geometry(width, height)
    x = menu_x + 14 + (ordinal % 2) * (card_width + 8) + card_width // 2
    y = menu_y + 126 + (ordinal // 2) * (card_height + 8) + card_height // 2
    return x, y


def start_menu_power_button_bounds(
    width: int, height: int, ordinal: int
) -> tuple[int, int, int, int]:
    menu_width = min(440, width - 24)
    menu_height = min(392, height - (68 + 24))
    menu_x = (width - menu_width) // 2
    menu_y = height - (68 + menu_height + 12)
    button_width = (menu_width - 48) // 2
    return (
        menu_x + 16 + ordinal * (button_width + 8),
        menu_y + menu_height - 48,
        button_width,
        32,
    )


def start_menu_power_button_center(width: int, height: int, ordinal: int) -> tuple[int, int]:
    x, y, button_width, button_height = start_menu_power_button_bounds(width, height, ordinal)
    return x + button_width // 2, y + button_height // 2


def mouse_move(qmp: QmpClient, dx: int, dy: int) -> None:
    # QEMU's relative input Y axis is passed through the PS/2 path as-is.
    while dx or dy:
        step_x = max(-80, min(80, dx))
        step_y = max(-80, min(80, dy))
        events: list[dict[str, Any]] = []
        if step_x:
            events.append({"type": "rel", "data": {"axis": "x", "value": step_x}})
        if step_y:
            events.append({"type": "rel", "data": {"axis": "y", "value": step_y}})
        qmp.input_events(events)
        dx -= step_x
        dy -= step_y
        time.sleep(0.08)




def mouse_move_fast(qmp: QmpClient, dx: int, dy: int) -> None:
    """Send a burst of bounded PS/2-relative motion packets without frame delays."""
    while dx or dy:
        step_x = max(-48, min(48, dx))
        step_y = max(-48, min(48, dy))
        events: list[dict[str, Any]] = []
        if step_x:
            events.append({"type": "rel", "data": {"axis": "x", "value": step_x}})
        if step_y:
            events.append({"type": "rel", "data": {"axis": "y", "value": step_y}})
        qmp.input_events(events)
        dx -= step_x
        dy -= step_y
        time.sleep(0.02)


def left_click(qmp: QmpClient) -> None:
    qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
    time.sleep(0.12)
    qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
    time.sleep(0.18)


def press_key(qmp: QmpClient, key: str) -> None:
    event = {"type": "key", "data": {"down": True, "key": {"type": "qcode", "data": key}}}
    release = {"type": "key", "data": {"down": False, "key": {"type": "qcode", "data": key}}}
    qmp.input_events([event])
    time.sleep(0.04)
    qmp.input_events([release])
    time.sleep(0.16)


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: test-qemu-input.py QMP_SOCKET SERIAL_LOG SCREENSHOT_DIR")

    socket_path = Path(sys.argv[1])
    log_path = Path(sys.argv[2])
    screenshot_dir = Path(sys.argv[3])
    serial = wait_for_log(log_path, "Interactive framebuffer desktop initialized.", 18.0)
    if "YVANO cursor set: READY" not in serial:
        raise RuntimeError("The original YVANO cursor renderer was not initialized")
    match = re.search(r"Framebuffer resolution: (\d+)x(\d+)", serial)
    if not match:
        raise RuntimeError("Framebuffer resolution was not reported by the kernel")
    width, height = (int(match.group(1)), int(match.group(2)))
    if width < 400 or height < 360:
        raise RuntimeError(f"Resolution too small for desktop interaction test: {width}x{height}")

    qmp = QmpClient(socket_path)
    cursor_x, cursor_y = width // 2, height // 2

    def move_to(target_x: int, target_y: int) -> None:
        nonlocal cursor_x, cursor_y
        target_x = max(0, min(width - 1, target_x))
        target_y = max(0, min(height - 1, target_y))
        mouse_move(qmp, target_x - cursor_x, target_y - cursor_y)
        cursor_x, cursor_y = target_x, target_y

    def move_to_fast(target_x: int, target_y: int) -> None:
        nonlocal cursor_x, cursor_y
        target_x = max(0, min(width - 1, target_x))
        target_y = max(0, min(height - 1, target_y))
        mouse_move_fast(qmp, target_x - cursor_x, target_y - cursor_y)
        cursor_x, cursor_y = target_x, target_y
        time.sleep(0.12)

    def move_with_cursor_checks(target_x: int, target_y: int, label: str) -> None:
        nonlocal cursor_x, cursor_y
        target_x = max(0, min(width - 1, target_x))
        target_y = max(0, min(height - 1, target_y))
        step_index = 0
        while cursor_x != target_x or cursor_y != target_y:
            dx = max(-12, min(12, target_x - cursor_x))
            dy = max(-12, min(12, target_y - cursor_y))
            mouse_move_fast(qmp, dx, dy)
            cursor_x += dx
            cursor_y += dy
            step_index += 1
            time.sleep(0.05)
            motion_frame = qmp.screendump(
                screenshot_dir / f"cursor-motion-{label}-{step_index:02d}.png"
            )
            assert_cursor_visible(
                motion_frame, cursor_x, cursor_y, f"{label}-{step_index}"
            )

    try:
        # Capture the actual GOP desktop frame before interacting with it.
        baseline_frame = qmp.screendump(screenshot_dir / "01-desktop.png")
        assert_cursor_visible(baseline_frame, cursor_x, cursor_y, "initial")
        assert_stable_frame(qmp, screenshot_dir, width, height, "stationary-desktop")

        # Check the pointer at each intermediate position during ordinary motion.
        motion_points = [
            (width // 2 + 72, height // 2 - 64),
            (width // 2 + 112, height // 2 - 12),
            (width // 2 + 40, height // 2 + 28),
            (width // 2, height // 2),
        ]
        for index, (target_x, target_y) in enumerate(motion_points):
            move_with_cursor_checks(target_x, target_y, f"leg-{index + 1}")

        start_x, dock_click_y, _, _, app_centers = dock_geometry(width, height)
        move_to(start_x, dock_click_y)
        wait_for_log(log_path, "Dock hover localized damage: PASS")
        assert_cursor_visible(
            qmp.screendump(screenshot_dir / "cursor-dock-hover.png"),
            cursor_x, cursor_y, "dock-hover"
        )
        assert_stable_frame(qmp, screenshot_dir, width, height, "dock-hover")
        for _ in range(3):
            move_to(width // 2, height // 2)
            move_to(start_x, dock_click_y)
        assert_stable_frame(qmp, screenshot_dir, width, height, "repeated-dock-hover")
        # Sweep across the whole dock and check the pointer in every frame.
        dock_centers = [start_x, *app_centers]
        for slot, center in enumerate(dock_centers):
            move_to(center, dock_click_y)
            time.sleep(0.6)
            frame = qmp.screendump(screenshot_dir / f"dock-slot-{slot}.png")
            assert_cursor_visible(frame, cursor_x, cursor_y, f"dock-slot-{slot}")
        move_with_cursor_checks(dock_centers[0], dock_click_y - 3, "dock-slow-sweep")
        move_to_fast(dock_centers[4] + 40, dock_click_y)
        move_to_fast(dock_centers[0] - 40, dock_click_y)
        move_to_fast(dock_centers[2] + 13, dock_click_y)
        assert_cursor_visible(
            qmp.screendump(screenshot_dir / "dock-fast-sweep.png"),
            cursor_x, cursor_y, "dock-fast-sweep",
        )
        time.sleep(0.6)
        assert_stable_frame(qmp, screenshot_dir, width, height, "dock-magnified")

        move_to(start_x, dock_click_y)
        time.sleep(0.6)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        time.sleep(0.4)
        pressed = qmp.screendump(screenshot_dir / "start-pressed.png")
        assert_cursor_visible(pressed, cursor_x, cursor_y, "start-pressed")
        # Release, then click once more to close the menu again.
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.4)
        qmp.screendump(screenshot_dir / "start-active.png")
        press_key(qmp, "esc")

        move_to(width // 2, height // 2)
        time.sleep(0.8)
        assert_stable_frame(qmp, screenshot_dir, width, height, "dock-exit")
        dock_exit_frame = qmp.screendump(screenshot_dir / "after-dock-exit.png")
        assert_same_visual_frame(
            baseline_frame, dock_exit_frame, width, height, "dock hover restoration"
        )

        # Open the real notification center from the tray bell.
        move_to(width - 30, height - 37)
        left_click(qmp)
        wait_for_log(log_path, "Desktop notification panel open: PASS")
        qmp.screendump(screenshot_dir / "07-notifications.png")
        move_to(width - 360, 160)
        left_click(qmp)
        wait_for_log(log_path, "Desktop notification panel close: PASS")

        # Verify the right-click desktop context menu.
        move_to(width - 150, 168)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "right"}}])
        time.sleep(0.12)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "right"}}])
        time.sleep(0.2)
        qmp.screendump(screenshot_dir / "06-desktop-context-menu.png")
        wait_for_log(log_path, "Desktop context menu open: PASS")
        move_to(width // 2, height // 2)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop context menu close: PASS", 1)

        move_to(width - 150, 168)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "right"}}])
        time.sleep(0.12)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "right"}}])
        time.sleep(0.2)
        # Keep moving between rows, leave, re-enter: menu and pointer stay whole.
        menu_left, menu_top = width - 204, 168
        for step, (dx, dy) in enumerate(
            ((60, 46), (90, 74), (120, 102), (60, 74), (-60, 74), (60, 46), (60, 102))
        ):
            move_to(menu_left + dx, menu_top + dy)
            time.sleep(0.25)
            frame = qmp.screendump(screenshot_dir / f"context-hover-{step}.png")
            assert_cursor_visible(frame, cursor_x, cursor_y, f"context-hover-{step}")
            # The heading rule spans the menu and must survive row repaints.
            rule = ((menu_top + 30) * width + menu_left + 100) * 3
            if frame[2][rule : rule + 3] != bytes((0x34, 0x42, 0x56)):
                raise RuntimeError(f"Context menu content lost at hover step {step}")
        press_key(qmp, "esc")
        wait_for_log_count(log_path, "Desktop context menu close: PASS", 2)

        # Capture a clean Start menu before any application windows are open.
        move_to(start_x, dock_click_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop Start menu click: PASS")
        wait_for_log(log_path, "Start menu power controls visible: PASS")
        qmp.screendump(screenshot_dir / "04-start-menu.png")
        assert_stable_frame(qmp, screenshot_dir, width, height, "start-menu")

        # Move repeatedly inside one app card. Pointer-only motion must not
        # recompose the open Start menu or any other desktop scene.
        card_x, card_y = start_menu_card_center(width, height, 0)
        for index, (offset_x, offset_y) in enumerate(
            ((-5, -4), (5, -4), (5, 4), (-5, 4), (0, 0))
        ):
            move_with_cursor_checks(
                card_x + offset_x,
                card_y + offset_y,
                f"start-menu-card-{index + 1}",
            )
        wait_for_log(log_path, "Start menu cursor-only motion fast path: PASS")
        menu_motion_frame = qmp.screendump(screenshot_dir / "cursor-start-menu-motion.png")
        assert_cursor_visible(menu_motion_frame, cursor_x, cursor_y, "start-menu-card-motion")

        move_to(*start_menu_power_button_center(width, height, 0))
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        wait_for_log(log_path, "Desktop shutdown confirmation opened: PASS")
        pressed_confirmation = qmp.screendump(screenshot_dir / "power-shutdown-pressed.png")
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.18)
        released_confirmation = qmp.screendump(
            screenshot_dir / "power-shutdown-confirmation.png"
        )
        assert_region_changed(
            pressed_confirmation,
            released_confirmation,
            start_menu_power_button_bounds(width, height, 0),
            "shutdown confirmation button release",
        )
        move_to(*start_menu_power_button_center(width, height, 0))
        left_click(qmp)
        wait_for_log(log_path, "Desktop power confirmation cancelled: PASS")
        move_to(*start_menu_power_button_center(width, height, 1))
        left_click(qmp)
        wait_for_log(log_path, "Desktop restart confirmation opened: PASS")
        qmp.screendump(screenshot_dir / "power-restart-confirmation.png")
        move_to(*start_menu_power_button_center(width, height, 0))
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop power confirmation cancelled: PASS", 2)
        press_key(qmp, "esc")

        # Open File Manager and exercise the RAM filesystem.
        files_x = app_centers[0]
        settings_x = app_centers[2]
        move_to(files_x, dock_click_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 1)
        file_x, file_y = (width - 820) // 2, (height - 560 - 68) // 2

        move_to(file_x + 27, file_y + 21)
        assert_stable_frame(qmp, screenshot_dir, width, height, "window-control-hover")
        move_to(file_x + 64, file_y + 174)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager directory navigation: PASS", 1)
        move_to(file_x + 220, file_y + 140)
        assert_stable_frame(qmp, screenshot_dir, width, height, "file-manager-hover")
        move_to(file_x + 64, file_y + 141)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager directory navigation: PASS", 2)

        move_to(file_x + 78, file_y + 72)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 1)
        move_to(file_x + 190, file_y + 72)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 2)
        move_to(file_x + 500, file_y + 130 + 7 * 30 + 14)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        move_to(file_x + 220, file_y + 130 + 14)
        move_to(file_x + 500, file_y + 130 + 5 * 30 + 14)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        assert_stable_frame(qmp, screenshot_dir, width, height, "file-list-drag-release")
        qmp.screendump(screenshot_dir / "08-file-manager.png")

        def right_click_at(target_x: int, target_y: int) -> None:
            move_to(target_x, target_y)
            qmp.input_events([{"type": "btn", "data": {"down": True, "button": "right"}}])
            time.sleep(0.12)
            qmp.input_events([{"type": "btn", "data": {"down": False, "button": "right"}}])
            time.sleep(0.2)

        # Copy a directory first, then delete that copied directory.
        folder_row_y = file_y + 130 + 14
        right_click_at(file_x + 220, folder_row_y)
        move_to(file_x + 300, folder_row_y + 76)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 3)
        copied_folder_row_y = file_y + 130 + 5 * 30 + 14
        right_click_at(file_x + 220, copied_folder_row_y)
        move_to(file_x + 300, copied_folder_row_y + 132)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 4)

        # Rename the newly created file from its right-click menu.
        file_row_y = file_y + 130 + 4 * 30 + 14
        right_click_at(file_x + 220, file_row_y)
        qmp.screendump(screenshot_dir / "09-file-context-menu.png")
        move_to(file_x + 300, file_row_y + 104)
        left_click(qmp)
        for key in ("r", "a", "p", "o", "r", "semicolon", "i", "2"):
            press_key(qmp, key)
        wait_for_log(log_path, "Turkish Q keyboard mapping: PASS")
        press_key(qmp, "ret")
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 5)

        # Copy the renamed file, then delete the new copy.
        right_click_at(file_x + 220, file_row_y)
        move_to(file_x + 300, file_row_y + 76)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 6)
        copy_row_y = file_y + 130 + 5 * 30 + 14
        right_click_at(file_x + 220, copy_row_y)
        move_to(file_x + 300, copy_row_y + 132)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 7)

        # Open the renamed TXT file, edit multiple lines, and save it.
        right_click_at(file_x + 220, file_row_y)
        move_to(file_x + 300, file_row_y + 48)
        left_click(qmp)
        qmp.screendump(screenshot_dir / "10-file-preview.png")
        move_to(file_x + 190, file_y + 72)
        left_click(qmp)
        press_key(qmp, "x")
        press_key(qmp, "ret")
        press_key(qmp, "y")
        move_to(file_x + 190, file_y + 72)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 8)
        qmp.screendump(screenshot_dir / "15-file-editor-saved.png")

        # Move to the trash, then restore the same entry to its original folder.
        move_to(file_x + 760, file_y + 72)
        left_click(qmp)
        move_to(file_x + 64, file_y + 249)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager directory navigation: PASS", 3)
        trash_row_y = file_y + 130 + 14
        right_click_at(file_x + 220, trash_row_y)
        move_to(file_x + 300, trash_row_y + 76)
        left_click(qmp)
        wait_for_log_count(log_path, "RAM filesystem mutation: PASS", 9)
        qmp.screendump(screenshot_dir / "16-trash-restore.png")

        # Close File Manager before capturing the standalone system windows.
        move_to(file_x + 27, file_y + 21)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window close action: PASS")

        # System Information is also pinned in the centered dock.
        move_to(app_centers[1], dock_click_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 2)
        qmp.screendump(screenshot_dir / "02-system-information.png")

        move_to(settings_x, dock_click_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 3)
        qmp.screendump(screenshot_dir / "03-two-windows.png")

        # Open Start again and select Terminal using the menu's real bounds.
        move_to(start_x, dock_click_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 2)
        move_to(*start_menu_card_center(width, height, 3))
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 4)

        window_width = min(820, max(120, width - 80), max(120, width - 16))
        window_height = min(560, max(120, height - 68 - 80), max(120, height - 68 - 8))
        # File Manager was closed before opening these windows, so Terminal
        # occupies the third slot (two prior windows), not the fourth.
        offset = 2 * 56
        window_x = min((width - window_width) // 2 + offset, width - window_width)
        window_y = min((height - window_height - 68) // 2 + offset, height - window_height - 68)

        # Drag the Terminal title bar down and right.
        drag_start = (window_x + 130, window_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        time.sleep(0.12)
        move_to(drag_start[0] + 10, drag_start[1] - 30)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.2)
        wait_for_log(log_path, "Desktop window drag action: PASS")

        moved_x, moved_y, cursor_x, cursor_y = wait_for_window_drag_position(log_path, 1)

        # Slow multi-step drag: verify intermediate dirty-region composition,
        # then return to the original placement before keyboard/resize checks.
        drag_start = (moved_x + 130, moved_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        move_to(drag_start[0] + 30, drag_start[1] + 12)
        move_to(drag_start[0] + 60, drag_start[1] + 24)
        move_to(drag_start[0] + 90, drag_start[1] + 36)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.15)
        moved_x, moved_y, cursor_x, cursor_y = wait_for_window_drag_position(log_path, 2)

        # Fast left/right burst across the desktop with a distinct final
        # offset; every intermediate movement uses the paint-first fast path.
        drag_start = (moved_x + 130, moved_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        move_to_fast(drag_start[0] + 100, drag_start[1] + 18)
        move_to_fast(drag_start[0] - 120, drag_start[1] - 8)
        move_to_fast(drag_start[0] + 30, drag_start[1] + 10)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        moved_x, moved_y, cursor_x, cursor_y = wait_for_window_drag_position(log_path, 3)
        qmp.screendump(screenshot_dir / "11-window-drag-fast.png")
        assert_stable_frame(qmp, screenshot_dir, width, height, "window-drag-release")
        wait_for_log(log_path, "Window drag exposed-region redraw: PASS")

        # Focus Terminal's text field and send real emulated key transitions.
        field_x = moved_x + 60
        field_y = moved_y + window_height - 54
        move_to(field_x, field_y)
        left_click(qmp)
        for key in ("h", "e", "l", "p"):
            press_key(qmp, key)
        wait_for_log(log_path, "Terminal keyboard text input: PASS")
        press_key(qmp, "ret")
        wait_for_log(log_path, "Terminal command execution: PASS")
        qmp.screendump(screenshot_dir / "05-terminal-command.png")

        def run_terminal_command(text: str) -> None:
            for character in text:
                key = {
                    " ": "spc",
                    ".": "dot",
                    "/": "slash",
                    "-": "minus",
                }.get(character, character)
                press_key(qmp, key)
            press_key(qmp, "ret")

        terminal_commands = [
            "mkdir testdir",
            "cd testdir",
            "touch note",
            "write note hello from yvano",
            "cat note",
            "ls",
            "pwd",
            "cd ..",
            "rm testdir",
            "trash",
            "restore copkutusu/testdir",
            "empty-trash",
        ]
        for command in terminal_commands[:5]:
            run_terminal_command(command)
        wait_for_log_count(log_path, "Terminal command execution: PASS", 6)
        wait_for_log_count(log_path, "Terminal command output: PASS", 5)
        time.sleep(0.1)
        qmp.screendump(screenshot_dir / "14-terminal-ramfs.png")
        for command in terminal_commands[5:]:
            run_terminal_command(command)
        wait_for_log_count(log_path, "Terminal command execution: PASS", 13)

        # Resize from the bottom-right grip using a real emulated mouse drag.
        resize_start = (moved_x + window_width - 10, moved_y + window_height - 10)
        move_to(*resize_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        time.sleep(0.12)
        move_to(resize_start[0] + 60, resize_start[1] + 30)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.2)
        wait_for_log(log_path, "Desktop window resize action: PASS")
        window_width += 50
        window_height += 20

        # Maximize and restore using the title-bar center control.
        maximize_x = moved_x + 75
        maximize_y = moved_y + 21
        move_to(maximize_x, maximize_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window maximize action: PASS")
        move_to(16 + 75, 44 + 21)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window restore-size action: PASS")

        # Minimize and restore from the Terminal dock icon.
        minimize_x = moved_x + 51
        minimize_y = moved_y + 21
        move_to(minimize_x, minimize_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window minimize action: PASS")

        terminal_dock_x = app_centers[3]
        move_to(terminal_dock_x, dock_click_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window restore action: PASS")

        # Switch between two already-open applications, then click the
        # already-active Terminal dock item again. The last click must be a
        # no-op: no z-order churn and no framebuffer repaint.
        move_to(settings_x, dock_click_y)
        left_click(qmp)
        move_to(terminal_dock_x, dock_click_y)
        left_click(qmp)
        wait_for_log(log_path, "Focused window click avoided redraw: PASS")
        wait_for_log_count(log_path, "Taskbar window switch: PASS", 4)

        # Close the window using its title-bar close control.
        close_x = moved_x + 27
        close_y = moved_y + 21
        move_to(close_x, close_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window close action: PASS", 2)

        # Search rejects empty results, supports backspace, and opens a real app.
        move_to(start_x, dock_click_y)
        left_click(qmp)
        menu_x, menu_y, _, _ = start_menu_geometry(width, height)
        move_to(menu_x + 100, menu_y + 77)
        left_click(qmp)
        for key in ("x", "y", "z"):
            press_key(qmp, key)
        qmp.screendump(screenshot_dir / "12-search-no-results.png")
        press_key(qmp, "ret")
        for _ in range(3):
            press_key(qmp, "backspace")
        for key in ("d", "o", "s", "y", "a", "l", "a", "r"):
            press_key(qmp, key)
        qmp.screendump(screenshot_dir / "13-search-results.png")
        press_key(qmp, "ret")
        wait_for_log(log_path, "Desktop search result launch: PASS")

        wait_for_log(log_path, "Interaction dirty-region redraw: PASS")
        wait_for_log(
            log_path,
            "Invisible RTC second change skipped framebuffer redraw: PASS",
            timeout=90.0,
        )
        move_to(start_x, dock_click_y)
        left_click(qmp)
        action_index = 0 if width == 1280 else 1
        move_to(*start_menu_power_button_center(width, height, action_index))
        left_click(qmp)
        if action_index == 0:
            wait_for_log_count(log_path, "Desktop shutdown confirmation opened: PASS", 2)
            action_marker = "UEFI ResetSystem request: SHUTDOWN"
        else:
            wait_for_log_count(log_path, "Desktop restart confirmation opened: PASS", 2)
            action_marker = "UEFI ResetSystem request: COLD"
        qmp.screendump(screenshot_dir / "power-confirmed-before-request.png")
        move_to(*start_menu_power_button_center(width, height, 1))
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        wait_for_log(log_path, action_marker)
        log = log_path.read_text(encoding="utf-8", errors="replace")
        if "UEFI SHUTDOWN reset returned after ExitBootServices" in log or (
            "UEFI COLD reset returned after ExitBootServices" in log
        ):
            wait_for_log(log_path, "Desktop UEFI reset failure state: PASS")
            print("UEFI reset unavailable fallback: PASS")
        print(f"UEFI reset request path reached under QEMU: PASS ({action_marker.rsplit(' ', 1)[-1]})")
        print(f"QEMU PS/2 desktop input integration: PASS ({width}x{height})")
        return 0
    finally:
        qmp.close()


if __name__ == "__main__":
    raise SystemExit(main())

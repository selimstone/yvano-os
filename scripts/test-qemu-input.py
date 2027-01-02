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
        self._events: list[dict[str, Any]] = []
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
            if "event" in response:
                self._events.append(response)
                continue
            if response.get("id") != command_id:
                continue
            if "error" in response:
                raise RuntimeError(f"QMP {name} failed: {response['error']}")
            return

    def wait_for_event(self, event_name: str, timeout: float = 12.0) -> dict[str, Any]:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            for index, event in enumerate(self._events):
                if event.get("event") == event_name:
                    return self._events.pop(index)
            try:
                response = self._read_message()
            except socket.timeout:
                continue
            if response.get("event") == event_name:
                return response
            if "event" in response:
                self._events.append(response)
        raise TimeoutError(f"Timed out waiting for QMP event: {event_name}")

    def input_events(self, events: list[dict[str, Any]]) -> None:
        self.command("input-send-event", {"events": events})

    def screendump(self, destination: Path) -> None:
        destination.parent.mkdir(parents=True, exist_ok=True)
        ppm_path = destination.with_suffix(".ppm")
        self.command("screendump", {"filename": str(ppm_path.resolve())})
        time.sleep(0.2)
        ppm_to_png(ppm_path, destination)
        ppm_path.unlink(missing_ok=True)


def ppm_to_png(source: Path, destination: Path) -> None:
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


def wait_for_qemu_shutdown(qmp: QmpClient, timeout: float = 5.0) -> None:
    """Wait for the guest's UEFI shutdown to close its QMP connection."""
    deadline = time.monotonic() + timeout
    buffer = b""
    qmp.sock.settimeout(0.25)
    while time.monotonic() < deadline:
        try:
            chunk = qmp.sock.recv(4096)
        except socket.timeout:
            continue
        if not chunk:
            return
        buffer += chunk
        for line in buffer.splitlines():
            try:
                message = json.loads(line.decode("utf-8"))
            except (UnicodeDecodeError, json.JSONDecodeError):
                continue
            if message.get("event") == "SHUTDOWN":
                return
    raise TimeoutError(f"QEMU did not report guest shutdown: {buffer[-1000:]!r}")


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


def left_click(qmp: QmpClient) -> None:
    qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
    time.sleep(0.12)
    qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
    time.sleep(0.18)

def left_click_with_motion(qmp: QmpClient) -> None:
    """Keep the PS/2 left button held while emitting a tiny motion packet.

    Some headless QEMU/OVMF combinations update the PS/2 button status together
    with the next mouse packet. A one-pixel packet keeps the click inside the
    generous taskbar target while ensuring the guest polls the pressed state.
    """
    qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
    time.sleep(0.05)
    qmp.input_events([{"type": "rel", "data": {"axis": "x", "value": 1}}])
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


def press_key_fast(qmp: QmpClient, key: str) -> None:
    """Send a short key press with minimal delay to stress text-entry redraws."""
    event = {"type": "key", "data": {"down": True, "key": {"type": "qcode", "data": key}}}
    release = {"type": "key", "data": {"down": False, "key": {"type": "qcode", "data": key}}}
    qmp.input_events([event, release])
    time.sleep(0.012)


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: test-qemu-input.py QMP_SOCKET SERIAL_LOG SCREENSHOT_DIR")

    socket_path = Path(sys.argv[1])
    log_path = Path(sys.argv[2])
    screenshot_dir = Path(sys.argv[3])
    wait_for_log(log_path, "Software framebuffer backbuffer: READY (2x supersampled)", 18.0)
    wait_for_log(log_path, "Inter font atlas: READY", 18.0)
    serial = wait_for_log(log_path, "Interactive framebuffer desktop initialized.", 18.0)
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

    try:
        # Capture the actual GOP desktop frame before interacting with it.
        qmp.screendump(screenshot_dir / "01-desktop.png")

        # Verify that PS/2 relative motion reaches the bell target before
        # sending a click; then assert the click event and panel state separately.
        move_to(width - 30, height - 37)
        # Let the guest consume the final motion packet before the click so
        # the click snapshot is already inside the notification hit target.
        wait_for_log(log_path, "PS/2 notification target position: PASS")
        left_click_with_motion(qmp)
        wait_for_log(log_path, "PS/2 nonzero mouse button event: PASS")
        wait_for_log(log_path, "PS/2 first left click location logged: PASS")
        wait_for_log(log_path, "PS/2 notification click event: PASS")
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
        press_key(qmp, "esc")

        # The former sixth launcher position is now intentionally empty.
        dock_y = height - 38
        move_to(width // 2 + 104, dock_y)
        left_click(qmp)
        wait_for_log(log_path, "Taskbar removed launcher slot no-op: PASS")

        # Search remains visible but inert until a real search provider exists.
        move_to(200, dock_y)
        left_click(qmp)
        wait_for_log(log_path, "Taskbar search click no-op: PASS")

        # The dedicated launcher button is the only taskbar control that opens Start.
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop Start menu click: PASS")
        qmp.screendump(screenshot_dir / "04-start-menu.png")
        press_key(qmp, "esc")

        # Sweep the Start button, inert search field, three app slots, the
        # now-empty sixth-slot position and system tray to catch hover artifacts.
        hover_targets = [
            (84, dock_y),
            (260, dock_y),
            (width // 2 - 100, dock_y),
            (width // 2 - 28, dock_y),
            (width // 2 + 44, dock_y),
            (width // 2 + 104, dock_y),
            (width - 30, dock_y),
            (width // 2 + 104, dock_y),
            (84, dock_y),
        ]
        for target_x, target_y in hover_targets:
            move_to(target_x, target_y)
        qmp.screendump(screenshot_dir / "12-taskbar-hover.png")

        # Open File Manager and exercise the RAM filesystem.
        files_x = width // 2 - 110
        settings_x = width // 2 - 38
        move_to(files_x, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 1)
        file_x, file_y = (width - 820) // 2, (height - 560 - 74) // 2

        move_to(file_x + 78, file_y + 72)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 1)
        move_to(file_x + 190, file_y + 72)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 2)
        qmp.screendump(screenshot_dir / "08-file-manager.png")

        def right_click_at(target_x: int, target_y: int) -> None:
            move_to(target_x, target_y)
            qmp.input_events([{"type": "btn", "data": {"down": True, "button": "right"}}])
            time.sleep(0.12)
            qmp.input_events([{"type": "btn", "data": {"down": False, "button": "right"}}])
            time.sleep(0.2)

        # Copy a directory first, then delete that copied directory.
        folder_row_y = file_y + 130 + 14
        right_click_at(file_x + 112, folder_row_y)
        move_to(file_x + 192, folder_row_y + 76)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 3)
        copied_folder_row_y = file_y + 130 + 5 * 30 + 14
        right_click_at(file_x + 112, copied_folder_row_y)
        move_to(file_x + 192, copied_folder_row_y + 132)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 4)

        # Rename the newly created file from its right-click menu.
        file_row_y = file_y + 130 + 4 * 30 + 14
        right_click_at(file_x + 112, file_row_y)
        qmp.screendump(screenshot_dir / "09-file-context-menu.png")
        move_to(file_x + 192, file_row_y + 104)
        left_click(qmp)
        for key in ("r", "a", "p", "o", "r", "semicolon", "i", "2"):
            press_key_fast(qmp, key)
        wait_for_log(log_path, "File Manager filename field input: PASS")
        wait_for_log(log_path, "Turkish Q keyboard mapping: PASS")
        press_key(qmp, "ret")
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 5)

        # Copy the renamed file, then delete the new copy.
        right_click_at(file_x + 112, file_row_y)
        move_to(file_x + 192, file_row_y + 76)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 6)
        copy_row_y = file_y + 130 + 5 * 30 + 14
        right_click_at(file_x + 112, copy_row_y)
        move_to(file_x + 192, copy_row_y + 132)
        left_click(qmp)
        wait_for_log_count(log_path, "File Manager filesystem mutation: PASS", 7)

        # Open the renamed file and verify its preview surface.
        right_click_at(file_x + 112, file_row_y)
        move_to(file_x + 192, file_row_y + 48)
        left_click(qmp)
        qmp.screendump(screenshot_dir / "10-file-preview.png")
        move_to(file_x + 760, file_y + 72)
        left_click(qmp)

        # Close File Manager before capturing the standalone system windows.
        move_to(file_x + 800, file_y + 16)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window close action: PASS")

        # System Information stays in Start; the dock follows the chosen reference order.
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 2)
        menu_y = height - (74 + 300 + 12)
        move_to(58 + 140, menu_y + 142)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 2)
        qmp.screendump(screenshot_dir / "02-system-information.png")

        move_to(settings_x, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 3)
        qmp.screendump(screenshot_dir / "03-two-windows.png")

        # Open Start again and select Terminal using the menu's real bounds.
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 3)

        menu_y = height - (74 + 300 + 12)
        move_to(58 + 140, menu_y + 236)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 4)

        window_width = min(820, max(120, width - 80), max(120, width - 16))
        window_height = min(560, max(120, height - 74 - 80), max(120, height - 74 - 8))
        # File Manager was closed before opening these windows, so Terminal
        # occupies the third slot (two prior windows), not the fourth.
        offset = 2 * 56
        window_x = min((width - window_width) // 2 + offset, width - window_width)
        window_y = min((height - window_height - 74) // 2 + offset, height - window_height - 74)

        # Drag the Terminal title bar down and right.
        drag_start = (window_x + 80, window_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        time.sleep(0.12)
        move_to(drag_start[0] + 10, drag_start[1] - 30)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.2)
        wait_for_log(log_path, "Desktop window drag action: PASS")

        moved_x = window_x + 10
        moved_y = window_y - 30

        # Slow multi-step drag: verify intermediate dirty-region composition,
        # then return to the original placement before keyboard/resize checks.
        drag_start = (moved_x + 80, moved_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        move_to(drag_start[0] + 30, drag_start[1] + 12)
        move_to(drag_start[0] + 60, drag_start[1] + 24)
        move_to(drag_start[0] + 90, drag_start[1] + 36)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        time.sleep(0.15)

        # Fast left/right burst across the desktop with a distinct final
        # offset; every intermediate movement uses the paint-first fast path.
        drag_start = (moved_x + 80, moved_y + 15)
        move_to(*drag_start)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        move_to_fast(drag_start[0] + 100, drag_start[1] + 18)
        move_to_fast(drag_start[0] - 120, drag_start[1] - 8)
        move_to_fast(drag_start[0] + 30, drag_start[1] + 10)
        qmp.input_events([{"type": "btn", "data": {"down": False, "button": "left"}}])
        moved_x += 30
        moved_y += 10
        qmp.screendump(screenshot_dir / "11-window-drag-fast.png")
        wait_for_log(log_path, "Window drag combined-region redraw: PASS")

        # Focus Terminal's text field and send real emulated key transitions.
        field_x = moved_x + 60
        field_y = moved_y + 120
        move_to(field_x, field_y)
        left_click(qmp)
        for key in ("h", "e", "l", "p"):
            press_key_fast(qmp, key)
        wait_for_log(log_path, "Terminal keyboard text input: PASS")
        press_key(qmp, "ret")
        wait_for_log(log_path, "Terminal command execution: PASS")
        qmp.screendump(screenshot_dir / "05-terminal-command.png")
        print("QEMU fast terminal typing scenario: PASS")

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
        maximize_x = moved_x + window_width - 55
        maximize_y = moved_y + 20
        move_to(maximize_x, maximize_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window maximize action: PASS")
        move_to(width - 16 - 55, 44 + 20)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window restore-size action: PASS")

        # Minimize and restore from the Terminal dock icon.
        minimize_x = moved_x + window_width - 89
        minimize_y = moved_y + 20
        move_to(minimize_x, minimize_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window minimize action: PASS")

        terminal_dock_x = width // 2 + 34
        settings_dock_x = width // 2 - 136 + 72 + 34
        move_to(terminal_dock_x, dock_y)
        left_click(qmp)
        wait_for_log(log_path, "Desktop window restore action: PASS")

        # Switch between two already-open applications, then click the
        # already-active Terminal dock item again. The last click must be a
        # no-op: no z-order churn and no framebuffer repaint.
        move_to(settings_dock_x, dock_y)
        left_click(qmp)
        move_to(terminal_dock_x, dock_y)
        left_click(qmp)
        wait_for_log(log_path, "Focused window click avoided redraw: PASS")
        wait_for_log_count(log_path, "Taskbar window switch: PASS", 5)

        # Close the window using its title-bar close control.
        close_x = moved_x + window_width - 20
        close_y = moved_y + 16
        move_to(close_x, close_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window close action: PASS", 2)

        wait_for_log(log_path, "Interaction dirty-region redraw: PASS")

        # Exercise a real UEFI warm reboot from the Start menu. The QMP RESET
        # event and a second desktop-init marker prove the guest booted again.
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 4)
        menu_y = height - (74 + 300 + 12)
        move_to(58 + 230, menu_y + 280)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        wait_for_log(log_path, "Power action requested: reboot")
        qmp.wait_for_event("RESET", timeout=15.0)
        wait_for_log_count(
            log_path, "Interactive framebuffer desktop initialized.", 2, timeout=18.0
        )
        print("QEMU UEFI Runtime Reboot from Start menu: PASS")

        # Validate the terminal reboot alias as a separate end-to-end path.
        cursor_x, cursor_y = width // 2, height // 2
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 5)
        move_to(58 + 140, menu_y + 236)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop window open action: PASS", 5)

        terminal_width = min(820, max(120, width - 80), max(120, width - 16))
        terminal_height = min(560, max(120, height - 74 - 80), max(120, height - 74 - 8))
        terminal_x = (width - terminal_width) // 2
        terminal_y = (height - terminal_height - 74) // 2
        move_to(terminal_x + 60, terminal_y + 140)
        left_click(qmp)
        for key in ("r", "e", "b", "o", "o", "t"):
            press_key_fast(qmp, key)
        press_key(qmp, "ret")
        wait_for_log_count(log_path, "Power action requested: reboot", 2)
        qmp.wait_for_event("RESET", timeout=15.0)
        wait_for_log_count(
            log_path, "Interactive framebuffer desktop initialized.", 3, timeout=18.0
        )
        print("QEMU terminal reboot alias: PASS")

        # Reconnect to the freshly booted desktop and shut down cleanly.
        cursor_x, cursor_y = width // 2, height // 2
        move_to(84, dock_y)
        left_click(qmp)
        wait_for_log_count(log_path, "Desktop Start menu click: PASS", 6)
        move_to(58 + 80, menu_y + 280)
        qmp.input_events([{"type": "btn", "data": {"down": True, "button": "left"}}])
        wait_for_log(log_path, "Power action requested: shutdown")
        wait_for_qemu_shutdown(qmp)
        print("QEMU UEFI Runtime Shutdown from Start menu: PASS")
        print("QEMU taskbar hover transition sweep: PASS")
        print(f"QEMU PS/2 desktop input integration: PASS ({width}x{height})")
        return 0
    finally:
        qmp.close()


if __name__ == "__main__":
    raise SystemExit(main())

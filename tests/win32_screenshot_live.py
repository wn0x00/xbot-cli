"""Exercise screenshot against a disposable WPF window only, never business windows."""
import base64
import ctypes
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "target/debug/xbot-cli.exe"


def main():
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    user32.GetForegroundWindow.restype = ctypes.c_void_p
    user32.ShowWindow.argtypes = [ctypes.c_void_p, ctypes.c_int]
    user32.IsIconic.argtypes = [ctypes.c_void_p]
    with tempfile.TemporaryDirectory(prefix="xbot-screenshot-") as temporary:
        directory = Path(temporary)
        receipt = directory / "fixture.json"
        title = "xbot-cli-screenshot-" + str(uuid.uuid4())
        fixture = subprocess.Popen([
            "powershell.exe", "-NoProfile", "-STA", "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass", "-File", str(ROOT / "tests/fixtures/win32-actions.ps1"),
            "-Title", title, "-Receipt", str(receipt)], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        env = {**os.environ, "XBOT_UIA_PYTHON": str(directory / "missing-python.exe")}

        def cli(*args, error=None):
            result = subprocess.run([str(EXE), "win32", *args, "--json"],
                                    capture_output=True, timeout=20, env=env, creationflags=subprocess.CREATE_NO_WINDOW)
            if error:
                assert result.returncode != 0, result.stdout
                value = json.loads(result.stderr)
                assert value["error"]["code"] == error, value
                return value
            assert result.returncode == 0, result.stderr.decode("utf-8", "replace")
            return json.loads(result.stdout)["data"]

        try:
            deadline = time.monotonic() + 12
            while not receipt.exists():
                assert time.monotonic() < deadline, "fixture did not start"
                time.sleep(0.1)
            window = cli("list", "--title", title, "--exact")["windows"][0]
            hwnd, pid = window["hwnd"], window["pid"]
            args = ["screenshot", "--hwnd", str(hwnd), "--pid", str(pid)]
            foreground = user32.GetForegroundWindow()
            data = cli(*args)
            image = base64.b64decode(data["image_base64"], validate=True)
            assert image.startswith(b"\x89PNG\r\n\x1a\n")
            assert struct.unpack(">II", image[16:24]) == (data["width"], data["height"])
            assert data["width"] >= 600 and data["height"] >= 600, data
            assert data["bytes"] == len(image)
            assert "nodes" not in data and "snapshot_id" not in data
            assert user32.GetForegroundWindow() == foreground, "capture changed foreground"
            print("PASS PNG dimensions, base64, no UIA dependency, no activation or snapshot")
            artifact = ROOT / "dist/win32-screenshot-live.png"
            artifact.parent.mkdir(exist_ok=True)
            artifact.write_bytes(image)
            output = directory / "window.png"
            data = cli(*args, "--output", str(output))
            assert output.read_bytes().startswith(b"\x89PNG")
            assert "image_base64" not in data
            original = output.read_bytes()
            cli(*args, "--output", str(output), error="BAD_INPUT")
            assert output.read_bytes() == original
            print("PASS file save, no duplicate base64, existing file preserved")
            data = cli(*args, "--image-format", "jpeg", "--quality", "75")
            assert base64.b64decode(data["image_base64"]).startswith(b"\xff\xd8\xff")
            cli(*args, "--quality", "50", error="BAD_INPUT")
            print("PASS JPEG and quality validation")
            cli("screenshot", "--hwnd", str(hwnd), "--pid", str(os.getpid()), error="WIN32_TARGET_MISMATCH")
            cli("screenshot", "--hwnd", "1", "--pid", str(pid), error="WIN32_TARGET_MISMATCH")
            print("PASS wrong PID and invalid HWND rejected")
            user32.ShowWindow(hwnd, 6)
            assert user32.IsIconic(hwnd)
            cli(*args, error="WIN32_WINDOW_NOT_VISIBLE")
            assert user32.IsIconic(hwnd), "capture restored the minimized window"
            user32.ShowWindow(hwnd, 9)
            user32.ShowWindow(hwnd, 0)
            cli(*args, error="WIN32_WINDOW_NOT_VISIBLE")
            print("PASS minimized/hidden windows rejected without restoring")
            print("Artifact:", artifact)
        finally:
            fixture.terminate()
            try:
                fixture.wait(timeout=5)
            except subprocess.TimeoutExpired:
                fixture.kill()
                fixture.wait(timeout=5)


if __name__ == "__main__":
    main()

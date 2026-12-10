"""Native launch/reconnect regression with an owned mock browser; no user browser is closed."""
import base64
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import uuid
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[1]
EXE = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/debug/xbot-cli.exe"


def main():
    checks = []
    with tempfile.TemporaryDirectory(prefix="xbot-web-startup-") as temporary:
        directory = Path(temporary)
        browser = directory / "fixture-browser.exe"
        source = ROOT / "tests/fixtures/web-startup-bridge.cs"
        quote = lambda path: "'" + str(path).replace("'", "''") + "'"
        subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                        "Add-Type -Path " + quote(source) + " -OutputAssembly " + quote(browser)
                        + " -OutputType ConsoleApplication -ReferencedAssemblies System.Web.Extensions"],
                       check=True, capture_output=True, timeout=30)
        product = "fixture-" + uuid.uuid4().hex
        prefix = str(uuid.uuid4())
        suffix = base64.b64encode(os.environ.get("USERNAME", os.environ.get("USER", "")).encode()).decode()
        pipe = prefix + "-" + suffix + "-fixture"
        config = directory / "ShadowBot/ChromiumBrowser.config"
        config.parent.mkdir()
        config.write_text("<ArrayOfChromiumBrowserInfo><ChromiumBrowserInfo>"
                          + "<ProductName>" + product + "</ProductName><ExePath>" + escape(str(browser))
                          + "</ExePath><PipeName>" + prefix + "</PipeName>"
                          + "</ChromiumBrowserInfo></ArrayOfChromiumBrowserInfo>", encoding="utf-8")
        for background in (False, True):
            log, stop = directory / (str(background) + ".jsonl"), directory / (str(background) + ".stop")
            env = {**os.environ, "LOCALAPPDATA": str(directory), "XBOT_WEB_SESSION": product,
                   "XBOT_TEST_WEB_PIPE": pipe, "XBOT_TEST_WEB_LOG": str(log), "XBOT_TEST_WEB_STOP": str(stop)}
            for key in ("XBOT_WEB_PIPE", "XBOT_WEB_TAB_ID", "XBOT_CLI_WEB_BINDING"):
                env.pop(key, None)
            idle = None
            try:
                if background:
                    idle = subprocess.Popen([str(browser), "--background"], env=env,
                                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                    deadline = time.monotonic() + 10
                    while not log.exists():
                        assert time.monotonic() < deadline, "background fixture did not start"
                        time.sleep(0.05)
                for repeat in range(2):
                    result = subprocess.run([str(EXE), "web", "open", "https://example.com/",
                                             "--browser", product, "--json"], env=env, capture_output=True, timeout=30)
                    assert result.returncode == 0 and not result.stderr, result.stderr
                    data = json.loads(result.stdout)["data"]
                    assert data["applied"] and data["title"] == "Observed fixture page", data
                    assert "snapshot" not in data and "warning" not in data, data
                    assert data["url"] == "https://example.com/", data
                    assert data["browser_context"]["browser_id"] == product
                    records = [json.loads(line) for line in log.read_text(encoding="utf-8-sig").splitlines()]
                    assert sum("started" in record for record in records) == (2 if background else 1), records
                    opens = [record for record in records if record.get("method") == "chrome.executeJavaScriptInBackground"]
                    assert len(opens) == repeat + 1, records
                    assert all("chrome.windows.create" in record["params"]["code"] for record in opens)
                    assert sum(record.get("method") == "browser.getInfo" for record in records) == repeat + 1, records
                    assert not any(record.get("method") == "debugger.sendCommand" for record in records)
                checks.append(("background process wakeup" if background else "cold executable launch")
                              + "; repeated open reuses the connection without relaunch")
            finally:
                stop.touch()
                if idle:
                    idle.wait(timeout=10)
                # Only wait for PIDs written by this owned fixture; never terminate user browsers.
                if log.exists():
                    kernel = ctypes.windll.kernel32
                    kernel.OpenProcess.restype = ctypes.c_void_p
                    kernel.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
                    kernel.CloseHandle.argtypes = [ctypes.c_void_p]
                    for record in map(json.loads, log.read_text(encoding="utf-8-sig").splitlines()):
                        if "started" not in record:
                            continue
                        handle = kernel.OpenProcess(0x00100000, False, record["started"])
                        if handle:
                            try:
                                assert kernel.WaitForSingleObject(handle, 10000) == 0, "fixture did not exit"
                            finally:
                                kernel.CloseHandle(handle)
        print(json.dumps({"ok": True, "checks": checks, "user_browsers_touched": False}, indent=2))


if __name__ == "__main__":
    main()

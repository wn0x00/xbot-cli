"""Real owned Windows pipes: busy discovery, bounded retry and pinned connections."""
import base64
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[1]
EXE = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / 'target/debug/xbot-cli.exe'
kernel = ctypes.WinDLL('kernel32', use_last_error=True)
kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
                              wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p]
kernel.CreateFileW.restype = wintypes.HANDLE
kernel.CloseHandle.argtypes = [wintypes.HANDLE]
kernel.WaitNamedPipeW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD]


def main():
    checks = []
    with tempfile.TemporaryDirectory(prefix='xbot-pipe-test-') as temporary:
        directory = Path(temporary)
        binary = directory / 'fixture.exe'
        quote = lambda value: "'" + str(value).replace("'", "''") + "'"
        subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command',
                        'Add-Type -Path ' + quote(ROOT / 'tests/fixtures/web-startup-bridge.cs')
                        + ' -OutputAssembly ' + quote(binary)
                        + ' -OutputType ConsoleApplication -ReferencedAssemblies System.Web.Extensions'],
                       check=True, capture_output=True, timeout=30)
        product, prefix = 'pipe-fixture-' + uuid.uuid4().hex, str(uuid.uuid4())
        suffix = base64.b64encode(os.environ.get('USERNAME', os.environ.get('USER', '')).encode()).decode()
        names = [prefix + '-' + suffix + '-profile-long', prefix + '-' + suffix]
        config = directory / 'ShadowBot/ChromiumBrowser.config'
        config.parent.mkdir()
        config.write_text('<ArrayOfChromiumBrowserInfo><ChromiumBrowserInfo><ProductName>' + product
                          + '</ProductName><ExePath>' + escape(str(binary)) + '</ExePath><PipeName>' + prefix
                          + '</PipeName></ChromiumBrowserInfo></ArrayOfChromiumBrowserInfo>', encoding='utf8')
        env = {**os.environ, 'LOCALAPPDATA': str(directory), 'XBOT_WEB_SESSION': product}
        for key in ('XBOT_WEB_PIPE', 'XBOT_WEB_TAB_ID', 'XBOT_CLI_WEB_BINDING'):
            env.pop(key, None)
        workers, handles = [], []
        def start(index, fail=None):
            log, stop = directory / (str(index) + '.jsonl'), directory / (str(index) + '.stop')
            stop.unlink(missing_ok=True)
            child_env = {**env, 'XBOT_TEST_WEB_PIPE': names[index], 'XBOT_TEST_WEB_LOG': str(log),
                         'XBOT_TEST_WEB_STOP': str(stop), 'XBOT_TEST_WEB_FAIL_METHOD': fail or ''}
            process = subprocess.Popen([str(binary)], env=child_env, stdout=subprocess.DEVNULL,
                                       stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
            workers.append((process, stop))
            deadline = time.monotonic() + 10
            while not kernel.WaitNamedPipeW('\\\\.\\pipe\\' + names[index], 1):
                assert process.poll() is None and time.monotonic() < deadline, 'Fixture did not listen'
                time.sleep(.02)
            return process, stop, log
        def occupy(index):
            handle = kernel.CreateFileW('\\\\.\\pipe\\' + names[index], 0xC0000000, 0, None, 3, 0, None)
            assert handle != wintypes.HANDLE(-1).value, ctypes.get_last_error()
            handles.append(handle)
            return handle
        def release(handle):
            kernel.CloseHandle(handle)
            handles.remove(handle)
        def invoke(command='active', extra_env=None):
            start_time = time.monotonic()
            tool = {'active':'web_get_active', 'open':'web_create'}.get(command, 'web_evaluate_playwright')
            payload = json.dumps(dict(browser=product, code='document.title', url='https://example.com/'))
            output = subprocess.run([str(EXE), 'tool', 'browser', 'call', tool, payload, '--timeout', '1', '--json'],
                                    env={**env, **(extra_env or {})}, capture_output=True, timeout=10)
            data = json.loads(output.stdout or output.stderr)
            return data, time.monotonic() - start_time
        try:
            preferred = start(0)
            alternate = start(1)
            busy = occupy(0)
            result, elapsed = invoke()
            assert result['ok'] and result['data']['browser_context']['pipe'].endswith(names[1]), result
            assert elapsed < 1.5, elapsed
            checks.append(dict(case='busy preferred uses same-browser alternate', seconds=round(elapsed,3)))
            # Bindings and explicitly selected pipes never switch to another endpoint.
            result, _ = invoke('title', {'XBOT_WEB_PIPE': '\\\\.\\pipe\\' + names[0]})
            assert result['error']['code'] == 'WEB_BRIDGE_BUSY' and result['data']['applied'] is False, result
            checks.append(dict(case='explicit busy pipe remains pinned'))
            # The previous active result is bound to alternate; occupying it must not change its target.
            alt_busy = occupy(1)
            release(busy)
            result, _ = invoke('title')
            assert result['error']['code'] == 'WEB_BRIDGE_BUSY', result
            checks.append(dict(case='bound tab remains pinned'))
            release(alt_busy)
            # Remove alternate from discovery so a delayed release exercises retry of preferred.
            alternate[1].touch()
            alternate[0].wait(timeout=10)
            busy = occupy(0)
            timer = threading.Timer(.25, release, [busy])
            timer.start()
            result, elapsed = invoke()
            timer.join()
            assert result['ok'] and elapsed < 1.5, result
            checks.append(dict(case='transient busy clears within deadline', seconds=round(elapsed,3)))
            busy = occupy(0)
            result, elapsed = invoke()
            assert result['error']['code'] == 'WEB_BRIDGE_BUSY' and result['data']['applied'] is False, result
            assert result['error']['retryable'] is True and elapsed < 1.7, (result, elapsed)
            assert result['data']['connection_attempts'] == [dict(pipe='\\\\.\\pipe\\' + names[0], code='WEB_BRIDGE_BUSY', win32_error=231)], result
            assert 900 <= result['data']['waited_ms'] < 1700, result
            assert '不代表有流程正在运行' in result['error']['hint'], result
            checks.append(dict(case='all busy returns bounded BUSY', seconds=round(elapsed,3)))
            result, _ = invoke('open')
            assert result['error']['code'] == 'WEB_BRIDGE_BUSY', result
            records = [json.loads(line) for line in preferred[2].read_text(encoding='utf-8-sig').splitlines()]
            assert sum('started' in record for record in records) == 1, records
            assert not any(record.get('method') == 'chrome.executeJavaScriptInBackground' for record in records), records
            checks.append(dict(case='busy open never launches or replays navigation'))
            release(busy)
            # A connected endpoint's handshake failure is never replayed on another endpoint.
            preferred[1].touch()
            preferred[0].wait(timeout=10)
            preferred = start(0, 'KeepAlive')
            alternate = start(1)
            before = alternate[2].read_bytes()
            result, _ = invoke()
            assert result['error']['code'] == 'WEB_BRIDGE_FAILED', result
            assert alternate[2].read_bytes() == before, 'Handshake was replayed'
            checks.append(dict(case='connected failure does not replay on another endpoint'))
            missing = '\\\\.\\pipe\\' + prefix + '-missing'
            result, _ = invoke(extra_env={'XBOT_WEB_PIPE': missing})
            assert result['error']['code'] == 'WEB_BRIDGE_UNAVAILABLE', result
            checks.append(dict(case='missing pipe classified separately'))
        finally:
            for handle in handles:
                kernel.CloseHandle(handle)
            for process, stop in workers:
                stop.touch()
                process.wait(timeout=10)
    print(json.dumps(dict(ok=True, checks=checks, user_browser_connections=False), indent=2))


if __name__ == '__main__':
    main()

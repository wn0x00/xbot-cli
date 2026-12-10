"""Owned Windows-pipe regression for sharing a busy native browser connection."""
import base64
import ctypes
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import uuid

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
    with tempfile.TemporaryDirectory(prefix='xbot-shared-test-') as temporary:
        directory = Path(temporary)
        binary = directory / 'fixture.exe'
        quote = lambda value: "'" + str(value).replace("'", "''") + "'"
        subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command',
                        'Add-Type -Path ' + quote(ROOT / 'tests/fixtures/web-startup-bridge.cs')
                        + ' -OutputAssembly ' + quote(binary)
                        + ' -OutputType ConsoleApplication -ReferencedAssemblies System.Web.Extensions'],
                       check=True, capture_output=True, timeout=30)
        username = 'shared-' + uuid.uuid4().hex
        suffix = base64.b64encode(username.encode()).decode()
        main_pipe = '9F5EDA99-AA91-4278-A19C-3F0227CD119B-' + suffix + '-profile'
        alias_pipe = '9F5EDA99-AA91-4278-A19C-3F0227CD119B-' + suffix
        uia_pipe = str(uuid.uuid4())
        state = directory / 'state.json'
        env = {**os.environ, 'LOCALAPPDATA':str(directory), 'USERNAME':username,
               'XBOT_WEB_SESSION':'owned-shared'}
        for key in ('XBOT_WEB_PIPE', 'XBOT_WEB_TAB_ID', 'XBOT_CLI_WEB_BINDING'):
            env.pop(key, None)
        discoveries = []
        class Discovery(BaseHTTPRequestHandler):
            def do_GET(self):
                discoveries.append(self.path)
                assert self.path == '/api/v1/uia/pipename'
                body = json.dumps(dict(Code=0, Data=dict(PipeName=uia_pipe))).encode()
                self.send_response(200)
                self.end_headers()
                self.wfile.write(body)
            def log_message(self, *args):
                pass
        server = ThreadingHTTPServer(('127.0.0.1', 0), Discovery)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        env['XBOT_MCP_ENDPOINT'] = 'http://127.0.0.1:%s/api/v1/mcp?ignored=true' % server.server_port
        workers, handles = [], []
        def start(name):
            index = len(workers)
            log, stop = directory / (str(index)+'.jsonl'), directory / (str(index)+'.stop')
            child_env = {**env, 'XBOT_TEST_WEB_PIPE':name, 'XBOT_TEST_WEB_LOG':str(log),
                         'XBOT_TEST_WEB_STOP':str(stop), 'XBOT_TEST_UIA_STATE':str(state)}
            process = subprocess.Popen([str(binary)], env=child_env, stdout=subprocess.DEVNULL,
                                       stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
            workers.append((process, stop))
            deadline = time.monotonic() + 10
            while not kernel.WaitNamedPipeW('\\\\.\\pipe\\' + name, 1):
                assert process.poll() is None and time.monotonic() < deadline, 'Fixture did not listen'
                time.sleep(.02)
            return log
        def occupy(name):
            handle = kernel.CreateFileW('\\\\.\\pipe\\' + name, 0xC0000000, 0, None, 3, 0, None)
            assert handle != wintypes.HANDLE(-1).value, ctypes.get_last_error()
            handles.append(handle)
        def invoke(tool='web_get_active', extra_env=None):
            started = time.monotonic()
            output = subprocess.run([str(EXE), 'tool','browser','call',tool,
                                     json.dumps(dict(browser='chrome',url='https://example.com/',format='png')),
                                     '--timeout','2','--json'], env={**env, **(extra_env or {})},
                                    capture_output=True, timeout=8)
            return json.loads(output.stdout or output.stderr), time.monotonic()-started
        def records(log):
            return [json.loads(line) for line in log.read_text(encoding='utf-8-sig').splitlines()]
        def forwarded(log):
            return [record for record in records(log) if 'forwarded' in record]
        try:
            start(main_pipe)
            occupy(main_pipe)
            alias_log = start(alias_pipe)
            uia_log = start(uia_pipe)
            result, elapsed = invoke()
            assert result['ok'] and elapsed < 1.5, (result, elapsed)
            context = result['data']['browser_context']
            assert context['transport'] == 'uia-shared' and context['pipe'].endswith(main_pipe), context
            assert not any('method' in r for r in records(alias_log)), 'Legacy alias was connected first'
            checks.append('persistent busy uses shared UIA before legacy alias handshake')
            assert all(r['params']['productName'] == 'Google Chrome' for r in records(uia_log) if 'method' in r)
            assert any(r['forwarded']['method'] == 'chrome.getExtensionVersion' for r in forwarded(uia_log))
            checks.append('native callback envelope preserves extension handshake and browser product')
            # Changing active tab must not redirect a command using the original binding.
            state.write_text(json.dumps(dict(active=73)), encoding='utf8')
            before = len(forwarded(uia_log))
            result, _ = invoke('web_screenshot')
            assert result['ok'] and result['data']['browser_context']['tab_id'] == 41, result
            requests = forwarded(uia_log)[before:]
            assert requests and all(r['scope_tab'] == 41 for r in requests), requests
            assert any(r['forwarded']['method'] == 'browser.captureVisibleArea'
                       and r['forwarded']['params']['tabId'] == 41 for r in requests), requests
            checks.append('bound tab stays 41 after active tab changes to 73')
            state.write_text(json.dumps(dict(active=73,tabs=[73])), encoding='utf8')
            before = len(forwarded(uia_log))
            result, _ = invoke('web_screenshot')
            assert result['error']['code'] == 'WEB_CONTEXT_CHANGED' and result['data']['applied'] is False, result
            assert len(forwarded(uia_log)) == before, 'Missing bound tab caused a forwarded command'
            checks.append('missing bound tab fails before forwarding')
            # Fresh active ignores a previously closed binding.
            result, _ = invoke()
            assert result['ok'] and result['data']['browser_context']['tab_id'] == 73, result
            checks.append('fresh active can rebind after the old tab closes')
            state.write_text(json.dumps(dict(fail='chrome.getExtensionVersion')), encoding='utf8')
            before = len(forwarded(uia_log))
            result, _ = invoke()
            assert result['error']['code'] == 'WEB_BRIDGE_FAILED', result
            assert len(forwarded(uia_log)) == before+1, 'Shared handshake failure was replayed'
            assert not any('method' in r for r in records(alias_log)), 'Failed shared request fell back to alias'
            checks.append('connected shared failure never replays through the direct alias')
            state.write_text(json.dumps(dict(fail='chrome.executeJavaScriptInBackground')), encoding='utf8')
            before = len(forwarded(uia_log))
            result, _ = invoke('web_create')
            assert result['error']['code'] == 'WEB_BRIDGE_FAILED', result
            opens = [r for r in forwarded(uia_log)[before:] if r['forwarded']['method']=='chrome.executeJavaScriptInBackground']
            assert len(opens) == 1, opens
            checks.append('shared open failure never repeats navigation')
            state.write_text(json.dumps(dict(active=41)), encoding='utf8')
            before = len(forwarded(uia_log))
            result, _ = invoke(extra_env={'XBOT_WEB_TAB_ID':'73'})
            assert result['ok'] and result['data']['browser_context']['tab_id']==73, result
            assert all(r['scope_tab']==73 for r in forwarded(uia_log)[before:]), result
            result, _ = invoke(extra_env={'XBOT_WEB_TAB_ID':'invalid'})
            assert result['error']['code']=='BAD_INPUT', result
            checks.append('explicit tab is validated and initializes its own native scope')
            before = len(discoveries)
            result, _ = invoke(extra_env={'XBOT_WEB_PIPE':'\\\\.\\pipe\\'+main_pipe})
            assert result['error']['code'] == 'WEB_BRIDGE_BUSY' and len(discoveries) == before, result
            checks.append('explicit pipe never changes transport')
            second = main_pipe + '-second'
            start(second)
            occupy(second)
            result, _ = invoke()
            assert result['error']['code'] == 'WEB_UIA_PROFILE_AMBIGUOUS', result
            assert len(discoveries) == before, 'Ambiguous profiles used the shared active tab'
            checks.append('multiple profiles refuse an ambiguous shared browser')
            cef_pipe = 'b99c93f4-6881-4d74-af43-2f3463fe1cc5-' + suffix
            start(cef_pipe)
            occupy(cef_pipe)
            output = subprocess.run([str(EXE),'tool','browser','call','web_get_active','{"browser":"cef"}',
                                     '--timeout','1','--json'],env=env,capture_output=True,timeout=5)
            result = json.loads(output.stdout or output.stderr)
            assert result['error']['code']=='WEB_BRIDGE_BUSY' and len(discoveries)==before, result
            checks.append('CEF retains the original protocol')
        finally:
            for handle in handles:
                kernel.CloseHandle(handle)
            for process, stop in workers:
                stop.touch()
                process.wait(timeout=10)
            server.shutdown()
    print(json.dumps(dict(ok=True, checks=checks, user_browser_connections=False), indent=2))


if __name__ == '__main__':
    main()

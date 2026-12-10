// Owned browser startup fixture: no browser profile, account, window or network is accessed.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Collections.Generic;
using System.Text.RegularExpressions;

public class WebStartupBridge {
    static readonly JavaScriptSerializer Json = new JavaScriptSerializer();
    static string LogPath { get { return Environment.GetEnvironmentVariable("XBOT_TEST_WEB_LOG"); } }
    static bool Stopped { get { return File.Exists(Environment.GetEnvironmentVariable("XBOT_TEST_WEB_STOP")); } }
    static void Log(object item) { File.AppendAllText(LogPath, Json.Serialize(item) + "\n"); }
    static byte[] ReadExact(Stream stream, int count) {
        var buffer = new byte[count];
        for (var offset = 0; offset < count;) {
            var read = stream.Read(buffer, offset, count - offset);
            if (read == 0) throw new EndOfStreamException();
            offset += read;
        }
        return buffer;
    }
    public static int Main(string[] args) {
        Log(new { started = Process.GetCurrentProcess().Id });
        if (args.Length > 0 && args[0] == "--background") {
            while (!Stopped) Thread.Sleep(50);
            return 0;
        }
        while (!Stopped) {
            using (var pipe = new NamedPipeServerStream(Environment.GetEnvironmentVariable("XBOT_TEST_WEB_PIPE"),
                    PipeDirection.InOut, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous)) {
                Log(new { listening = true });
                var pending = pipe.BeginWaitForConnection(null, null);
                while (!pending.AsyncWaitHandle.WaitOne(50)) if (Stopped) return 0;
                pipe.EndWaitForConnection(pending);
                try {
                    while (!Stopped) {
                        var length = BitConverter.ToInt32(ReadExact(pipe, 4), 0);
                        var request = Json.DeserializeObject(Encoding.UTF8.GetString(ReadExact(pipe, length))) as System.Collections.Generic.Dictionary<string, object>;
                        Log(request);
                        var method = (string)request["method"];
                        var shared = method == "CUA.BrowserExecuteCode";
                        var statePath = Environment.GetEnvironmentVariable("XBOT_TEST_UIA_STATE");
                        var state = !String.IsNullOrEmpty(statePath) && File.Exists(statePath)
                            ? Json.DeserializeObject(File.ReadAllText(statePath)) as Dictionary<string, object>
                            : new Dictionary<string, object>();
                        if (shared) {
                            var parameters = request["params"] as Dictionary<string, object>;
                            var match = Regex.Match((string)parameters["code"], @"invoke\((\{.*\}),resolve\)");
                            if (!match.Success) throw new InvalidDataException("No callback dispatcher request");
                            request = Json.DeserializeObject(match.Groups[1].Value) as Dictionary<string, object>;
                            method = (string)request["method"];
                            Log(new { forwarded = request, scope_tab = parameters["browserId"] });
                        }
                        object content = new object();
                        if (method == "Chromium.GetActiveBrowserForInspection")
                            content = state.ContainsKey("active") ? state["active"] : 41;
                        if (method == "Chromium.GetAllBrowsers")
                            content = state.ContainsKey("tabs") ? state["tabs"] : new[] { 41, 73 };
                        if (method == "KeepAlive") content = "KeepAlive";
                        if (method == "Extension.GetVersion" || method == "chrome.getExtensionVersion") content = "fixture";
                        if (method == "chrome.executeJavaScriptInBackground") {
                            var parameters = request["params"] as System.Collections.Generic.Dictionary<string, object>;
                            var code = (string)parameters["code"];
                            content = code.Contains("chrome.tabs.create")
                                ? (object)new { id = 41, url = "about:blank", pendingUrl = "https://example.com/", status = "loading" }
                                : "{\"ua\":\"Edg/130.0\",\"brands\":[]}";
                        }
                        if (method == "chrome.create") content = 41;
                        if (method == "chrome.query")
                            content = new[] { state.ContainsKey("active") ? state["active"] : 41 };
                        if (method == "browser.getInfo")
                            content = new { url = "https://example.com/", title = "Observed fixture page" };
                        if (method == "browser.captureVisibleArea")
                            content = "data:image/png;base64,iVBORw0KGgo=";
                        object error = method == Environment.GetEnvironmentVariable("XBOT_TEST_WEB_FAIL_METHOD")
                            || (state.ContainsKey("fail") && method == (string)state["fail"])
                            ? (object)new { message = "fixture handshake failure" } : null;
                        if (shared) {
                            var inner = Json.Serialize(new { code = 200, result = new { content = content, error = error } });
                            content = "<execution_result><return_value>XBOT_BRIDGE_V1:"
                                + Convert.ToBase64String(Encoding.UTF8.GetBytes(inner))
                                + "</return_value><console_output></console_output></execution_result>";
                            error = null;
                        }
                        var payload = Encoding.UTF8.GetBytes(Json.Serialize(new { code = 200, result = new { content = content, error = error } }));
                        pipe.Write(BitConverter.GetBytes(payload.Length), 0, 4);
                        pipe.Write(payload, 0, payload.Length);
                        pipe.Flush();
                    }
                } catch (IOException) { }
            }
        }
        return 0;
    }
}

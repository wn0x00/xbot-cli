using System;
using System.IO;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Threading;

namespace XbotInjectee;

/// <summary>
/// Loopback-only authenticated HttpListener surface for legacy app-ID operations:
///   GET  /health           — liveness, buildId, currentUserId, and capabilities
///   POST /control/stop     — graceful listener stop for version upgrades
///   POST /activity/open    — OpenExistingActivity (edit mode only)
///   POST /activity/publish — PublishExistingDraft (already-synced draft only)
/// Every route requires X-Xbot-Token matching the current-user-ACL token file.
/// Writes and /control/stop are serialized via a single in-flight mutex.
/// </summary>
internal static class HttpHost
{
    public const string TokenHeader = "X-Xbot-Token";
    private static HttpListener _listener;
    private static int _activeRequests;
    private static int _writeInFlight;
    private static readonly object Admission = new();
    private static bool _stopping;
    private static Func<string> _tokenProvider = LoadDefaultToken;
    private static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    };

    public static void Run(int port) => Run(port, LoadDefaultToken, null);

    public static void Run(int port, Func<string> tokenProvider, Func<string, string, string, JsonElement, (int status, object body)> testHandler = null)
    {
        _tokenProvider = tokenProvider ?? LoadDefaultToken;
        var listener = new HttpListener();
        listener.Prefixes.Add($"http://127.0.0.1:{port}/");
        try { listener.Start(); }
        catch (Exception ex)
        {
            BootstrapLog.Error($"HttpListener.Start on {port}: {ex.Message}");
            return;
        }
        _listener = listener;
        lock (Admission) { _stopping = false; }
        Interlocked.Exchange(ref _writeInFlight, 0);
        BootstrapLog.Info($"http listening on {port}");

        while (true)
        {
            HttpListenerContext ctx;
            try { ctx = listener.GetContext(); }
            catch (Exception ex) { BootstrapLog.Error("GetContext: " + ex.Message); break; }
            bool admitted;
            lock (Admission)
            {
                admitted = !_stopping;
                if (admitted) _activeRequests++;
            }
            if (!admitted)
            {
                try { WriteJson(ctx, 503, new { ok = false, detail = "control listener is upgrading" }); }
                catch { }
                continue;
            }
            ThreadPool.QueueUserWorkItem(_ =>
            {
                try { Handle(ctx, testHandler); }
                catch (Exception ex)
                {
                    try { WriteJson(ctx, 500, new { ok = false, error = ex.GetType().Name, detail = ex.Message }); }
                    catch { }
                }
                finally { Interlocked.Decrement(ref _activeRequests); }
            });
        }
    }

    public static void Stop()
    {
        try { _listener?.Stop(); }
        catch { }
    }

    internal static string DefaultTokenPath()
    {
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Path.Combine(local, "guanzhu-xbot", "legacy-bridge.token");
    }

    private static string LoadDefaultToken()
    {
        var env = Environment.GetEnvironmentVariable("XBOT_INPROC_TOKEN");
        if (!string.IsNullOrEmpty(env)) return env.Trim();
        try
        {
            var path = DefaultTokenPath();
            if (!File.Exists(path)) return null;
            return File.ReadAllText(path, Encoding.UTF8).Trim();
        }
        catch (Exception ex)
        {
            BootstrapLog.Error("LoadDefaultToken: " + ex.Message);
            return null;
        }
    }

    private static bool IsAuthorized(HttpListenerRequest req)
    {
        var expected = _tokenProvider?.Invoke();
        if (string.IsNullOrEmpty(expected) || expected.Length < 32) return false;
        var provided = req.Headers[TokenHeader];
        if (string.IsNullOrEmpty(provided)) return false;
        var a = Encoding.UTF8.GetBytes(expected);
        var b = Encoding.UTF8.GetBytes(provided.Trim());
        return a.Length == b.Length && CryptographicOperations.FixedTimeEquals(a, b);
    }

    private static int StatusForFailure(string detail)
    {
        if (string.IsNullOrEmpty(detail)) return 500;
        if (detail.StartsWith("ACCOUNT_MISMATCH", StringComparison.Ordinal)) return 403;
        if (detail.StartsWith("BAD_", StringComparison.Ordinal)) return 400;
        if (detail.StartsWith("STUDIO_BUSY", StringComparison.Ordinal)
            || detail.StartsWith("PUBLISH_STUDIO_NOT_READY", StringComparison.Ordinal)
            || detail.StartsWith("INPROC_BUSY", StringComparison.Ordinal))
            return 409;
        return 500;
    }

    private static void Handle(HttpListenerContext ctx, Func<string, string, string, JsonElement, (int status, object body)> testHandler)
    {
        var req = ctx.Request;
        var path = req.Url?.AbsolutePath?.TrimEnd('/') ?? "";
        var method = req.HttpMethod.ToUpperInvariant();

        // Loopback-only control surface: reject browser-initiated POSTs first.
        if (method == "POST" && !string.IsNullOrEmpty(req.Headers["Origin"]))
        {
            WriteJson(ctx, 403, new { ok = false, detail = "browser-origin request rejected" });
            return;
        }

        // Fail closed on every endpoint unless the caller presents the protected token.
        if (!IsAuthorized(req))
        {
            WriteJson(ctx, 401, new { ok = false, detail = "UNAUTHORIZED: missing or invalid bridge token" });
            return;
        }

        if (method == "GET" && path == "/health")
        {
            var buildId = typeof(Entry).Assembly.GetName().Name;
            WriteJson(ctx, 200, ActivityBridgeActions.GetCapabilities(buildId));
            return;
        }

        if (method == "POST" && path == "/control/stop")
        {
            if (Interlocked.CompareExchange(ref _writeInFlight, 1, 0) != 0)
            {
                WriteJson(ctx, 409, new { ok = false, detail = "INPROC_BUSY: write operation in flight" });
                return;
            }
            bool accepted;
            lock (Admission)
            {
                accepted = _activeRequests == 1 && !_stopping;
                if (accepted) _stopping = true;
            }
            if (!accepted)
            {
                Interlocked.Exchange(ref _writeInFlight, 0);
                WriteJson(ctx, 409, new { ok = false, detail = "control host busy" });
                return;
            }
            WriteJson(ctx, 200, new { ok = true, detail = "stopping control listener" });
            ThreadPool.QueueUserWorkItem(_ => _listener.Stop());
            return;
        }

        if (method == "POST" && (path == "/activity/open" || path == "/activity/publish"))
        {
            if (Interlocked.CompareExchange(ref _writeInFlight, 1, 0) != 0)
            {
                var busyData = path == "/activity/open"
                    ? (object)new { accepted = false }
                    : new { dispatched = false };
                WriteJson(ctx, 409, new { ok = false, detail = "INPROC_BUSY: another write operation is already running", data = busyData });
                return;
            }
            try
            {
                JsonDocument doc;
                try
                {
                    using var reader = new StreamReader(req.InputStream, req.ContentEncoding);
                    doc = JsonDocument.Parse(reader.ReadToEnd());
                }
                catch (Exception ex)
                {
                    var badData = path == "/activity/open"
                        ? (object)new { accepted = false }
                        : new { dispatched = false };
                    WriteJson(ctx, 400, new { ok = false, detail = "BAD_BODY: " + ex.Message, data = badData });
                    return;
                }
                using (doc)
                {
                    var root = doc.RootElement;
                    var appId = root.TryGetProperty("appId", out var a) && a.ValueKind == JsonValueKind.String ? a.GetString() : null;
                    var expectedAppId = root.TryGetProperty("expectedAppId", out var ea) && ea.ValueKind == JsonValueKind.String ? ea.GetString() : null;
                    if (!string.IsNullOrEmpty(expectedAppId) && !string.Equals(expectedAppId, appId, StringComparison.Ordinal))
                    {
                        var mismatchData = path == "/activity/open"
                            ? (object)new { appId, expectedAppId, accepted = false }
                            : new { appId, expectedAppId, dispatched = false };
                        WriteJson(ctx, 400, new { ok = false, detail = "BAD_TARGET: expectedAppId does not match appId", data = mismatchData });
                        return;
                    }
                    if (testHandler != null)
                    {
                        var handled = testHandler(method, path, req.Headers[TokenHeader], root);
                        WriteJson(ctx, handled.status, handled.body);
                        return;
                    }
                    var expectedUserId = root.TryGetProperty("expectedUserId", out var eu) && eu.ValueKind == JsonValueKind.String ? eu.GetString() : null;

                    if (path == "/activity/open")
                    {
                        var mode = root.TryGetProperty("mode", out var m) && m.ValueKind == JsonValueKind.String ? m.GetString() : "edit";
                        var timeoutSeconds = root.TryGetProperty("timeoutSeconds", out var t) && t.TryGetInt32(out var tv) ? tv : 120;
                        var r = ActivityBridgeActions.OpenExistingActivity(appId, mode, expectedUserId, timeoutSeconds);
                        WriteJson(ctx, r.ok ? 200 : StatusForFailure(r.detail), r);
                        return;
                    }
                    else
                    {
                        var updateLog = root.TryGetProperty("updateLog", out var u) && u.ValueKind == JsonValueKind.String ? u.GetString() : "";
                        var timeoutSeconds = root.TryGetProperty("timeoutSeconds", out var t) && t.TryGetInt32(out var tv) ? tv : 180;
                        var r = ActivityBridgeActions.PublishExistingDraft(appId, updateLog, expectedUserId, timeoutSeconds);
                        WriteJson(ctx, r.ok ? 200 : StatusForFailure(r.detail), r);
                        return;
                    }
                }
            }
            finally
            {
                Interlocked.Exchange(ref _writeInFlight, 0);
            }
        }

        WriteJson(ctx, 404, new { ok = false, error = "not_found", path });
    }

    private static void WriteJson(HttpListenerContext ctx, int status, object obj)
    {
        ctx.Response.StatusCode = status;
        ctx.Response.ContentType = "application/json; charset=utf-8";
        var bytes = Encoding.UTF8.GetBytes(JsonSerializer.Serialize(obj, Json));
        ctx.Response.OutputStream.Write(bytes, 0, bytes.Length);
        ctx.Response.OutputStream.Close();
    }
}

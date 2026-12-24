# Compile HttpHost.cs with lightweight stubs and verify auth, CSRF, target, and concurrency guards.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$httpHostPath = Join-Path $root 'payload\injectee\src\HttpHost.cs'
if (-not (Test-Path $httpHostPath)) { throw "missing $httpHostPath" }

$references = @(Get-ChildItem (Join-Path $PSHOME 'ref') -Filter '*.dll' | ForEach-Object FullName)
$roslynRefs = $references + @((Join-Path $PSHOME 'Microsoft.CodeAnalysis.dll'), (Join-Path $PSHOME 'Microsoft.CodeAnalysis.CSharp.dll'))

$stubSource = @'
using System;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Threading;
using System.Threading.Tasks;

namespace XbotInjectee
{
    internal static class Entry { }
    internal static class BootstrapLog
    {
        public static void Info(string msg) { }
        public static void Error(string msg) { }
    }
    internal static class ActivityBridgeActions
    {
        public static object GetCapabilities(string buildId) => new
        {
            ok = true,
            controlProtocol = 3,
            authRequired = true,
            buildId,
            hasApplication = true,
            currentUserId = "test-user",
            capabilities = new[] { "OpenExistingActivity", "PublishExistingDraft" },
        };
        public static (bool ok, string detail, object data) OpenExistingActivity(string appId, string mode, string expectedUserId, int timeoutSeconds)
            => (true, "stub", new { appId, mode, expectedUserId, timeoutSeconds });
        public static (bool ok, string detail, object data) PublishExistingDraft(string appId, string updateLog, string expectedUserId, int timeoutSeconds)
            => (true, "stub", new { appId, updateLog, expectedUserId, timeoutSeconds });
    }

    public static class HttpHostSelfTest
    {
        private static int FreePort()
        {
            var l = new TcpListener(IPAddress.Loopback, 0);
            l.Start();
            var port = ((IPEndPoint)l.LocalEndpoint).Port;
            l.Stop();
            return port;
        }

        private static void Assert(bool cond, string message)
        {
            if (!cond) throw new Exception("ASSERT FAILED: " + message);
        }

        public static void Run()
        {
            const string token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
            var port = FreePort();
            var entered = new ManualResetEventSlim(false);
            var release = new ManualResetEventSlim(false);

            var serverThread = new Thread(() =>
                HttpHost.Run(port, () => token, (method, path, tok, root) =>
                {
                    if (path == "/activity/publish")
                    {
                        entered.Set();
                        release.Wait(TimeSpan.FromSeconds(5));
                        return (200, new { ok = true, detail = "published", data = new { dispatched = true } });
                    }
                    return (200, new { ok = true, detail = "ok" });
                }))
            { IsBackground = true };
            serverThread.Start();

            using var client = new HttpClient { BaseAddress = new Uri($"http://127.0.0.1:{port}"), Timeout = TimeSpan.FromSeconds(10) };

            var ready = false;
            for (var i = 0; i < 40; i++)
            {
                try
                {
                    using var r = client.GetAsync("/health").GetAwaiter().GetResult();
                    ready = true;
                    break;
                }
                catch { Thread.Sleep(50); }
            }
            Assert(ready, "HttpHost listener did not start");

            // 1. Missing token -> 401
            using (var r = client.GetAsync("/health").GetAwaiter().GetResult())
                Assert(r.StatusCode == HttpStatusCode.Unauthorized, $"missing token expected 401, got {r.StatusCode}");

            // 2. Wrong token -> 401
            using (var req = new HttpRequestMessage(HttpMethod.Get, "/health"))
            {
                req.Headers.Add("X-Xbot-Token", "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef");
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.Unauthorized, $"wrong token expected 401, got {r.StatusCode}");
            }

            // 3. Browser Origin header on POST -> 403
            using (var req = new HttpRequestMessage(HttpMethod.Post, "/activity/publish"))
            {
                req.Headers.Add("Origin", "https://evil.example");
                req.Headers.Add("X-Xbot-Token", token);
                req.Content = new StringContent("{}", Encoding.UTF8, "application/json");
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.Forbidden, $"Origin POST expected 403, got {r.StatusCode}");
            }

            // 4. Valid token GET /health -> 200 with controlProtocol=3 and authRequired=true
            using (var req = new HttpRequestMessage(HttpMethod.Get, "/health"))
            {
                req.Headers.Add("X-Xbot-Token", token);
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                var body = r.Content.ReadAsStringAsync().GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.OK, $"valid /health expected 200, got {r.StatusCode}: {body}");
                using var doc = JsonDocument.Parse(body);
                Assert(doc.RootElement.GetProperty("controlProtocol").GetInt32() == 3, "expected controlProtocol=3");
                Assert(doc.RootElement.GetProperty("authRequired").GetBoolean(), "expected authRequired=true");
            }

            // 5. Mismatched expectedAppId -> 400 BAD_TARGET
            using (var req = new HttpRequestMessage(HttpMethod.Post, "/activity/publish"))
            {
                req.Headers.Add("X-Xbot-Token", token);
                req.Content = new StringContent("{\"appId\":\"aaa\",\"expectedAppId\":\"bbb\",\"expectedUserId\":\"u1\"}", Encoding.UTF8, "application/json");
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                var body = r.Content.ReadAsStringAsync().GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.BadRequest, $"target mismatch expected 400, got {r.StatusCode}: {body}");
                Assert(body.Contains("BAD_TARGET"), $"expected BAD_TARGET detail, got {body}");
            }

            // 6. Concurrent write & /control/stop while write in flight -> 409 Conflict
            var firstWrite = Task.Run(() =>
            {
                using var req = new HttpRequestMessage(HttpMethod.Post, "/activity/publish");
                req.Headers.Add("X-Xbot-Token", token);
                req.Content = new StringContent("{\"appId\":\"v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9\",\"expectedAppId\":\"v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9\",\"expectedUserId\":\"u1\"}", Encoding.UTF8, "application/json");
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                return r.StatusCode;
            });
            Assert(entered.Wait(TimeSpan.FromSeconds(5)), "first write did not enter handler");

            using (var req = new HttpRequestMessage(HttpMethod.Post, "/activity/open"))
            {
                req.Headers.Add("X-Xbot-Token", token);
                req.Content = new StringContent("{\"appId\":\"v15dbwdn-2a7z-m4h5-ff2q-nrfimobhfrh9\"}", Encoding.UTF8, "application/json");
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                var body = r.Content.ReadAsStringAsync().GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.Conflict, $"concurrent open expected 409, got {r.StatusCode}: {body}");
            }
            using (var req = new HttpRequestMessage(HttpMethod.Post, "/control/stop"))
            {
                req.Headers.Add("X-Xbot-Token", token);
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.Conflict, $"stop while busy expected 409, got {r.StatusCode}");
            }
            release.Set();
            Assert(firstWrite.GetAwaiter().GetResult() == HttpStatusCode.OK, "first write should succeed with 200");

            // 7. Clean stop with valid token -> 200
            using (var req = new HttpRequestMessage(HttpMethod.Post, "/control/stop"))
            {
                req.Headers.Add("X-Xbot-Token", token);
                using var r = client.SendAsync(req).GetAwaiter().GetResult();
                Assert(r.StatusCode == HttpStatusCode.OK, $"clean stop expected 200, got {r.StatusCode}");
            }
            Assert(serverThread.Join(TimeSpan.FromSeconds(5)), "server thread did not exit after /control/stop");
        }
    }
}
'@

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
public static class HttpHostTestCompiler {
  public static Assembly Compile(string httpHostPath, string stubSource, string[] refPaths) {
    var parse = CSharpParseOptions.Default.WithLanguageVersion(LanguageVersion.CSharp10);
    var trees = new[] {
      CSharpSyntaxTree.ParseText(File.ReadAllText(httpHostPath), parse, httpHostPath),
      CSharpSyntaxTree.ParseText(stubSource, parse, "HttpHostSelfTest.cs"),
    };
    var refs = refPaths.Select(p => MetadataReference.CreateFromFile(p)).ToArray();
    var comp = CSharpCompilation.Create("HttpHostSelfTest_" + Guid.NewGuid().ToString("N"), trees, refs,
      new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary));
    using var ms = new MemoryStream();
    var emit = comp.Emit(ms);
    if (!emit.Success) {
      var errors = emit.Diagnostics.Where(d => d.Severity == DiagnosticSeverity.Error).Select(d => d.ToString());
      throw new Exception(string.Join(Environment.NewLine, errors));
    }
    ms.Position = 0;
    return Assembly.Load(ms.ToArray());
  }
}
'@ -ReferencedAssemblies $roslynRefs -CompilerOptions '/nowarn:1701,1702'

$asm = [HttpHostTestCompiler]::Compile($httpHostPath, $stubSource, $references)
$asm.GetType('XbotInjectee.HttpHostSelfTest').GetMethod('Run').Invoke($null, $null)
Write-Host "HttpHostSelfTest passed: missing/wrong token 401, Origin 403, valid /health 200, target mismatch 400, concurrent write/stop 409, clean stop 200"

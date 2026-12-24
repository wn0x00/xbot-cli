param(
  [string]$ShadowBotDir = $(
    if ($env:XBOT_SHADOWBOT_DIR) { $env:XBOT_SHADOWBOT_DIR }
    else {
      $running = Get-Process ShadowBot.Shell -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path
      if ($running) { Split-Path $running -Parent }
      else { 'C:\Program Files\ShadowBot' }
    }
  ),
  [string]$DotnetRoot = 'C:\Program Files\dotnet',
  [switch]$CheckOnly
)
# Build or verify the minimal in-process payload and its manifest.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$payload = Join-Path $root 'payload'
$deploy = Join-Path $payload 'deploy'
$manifestPath = Join-Path $deploy 'payload.manifest.json'
$deployNames = @('XbotInjectee.dll', 'XbotInjectee.identity', 'XbotInjectee.runtimeconfig.json', 'XbotShim.dll')

function Get-Sha256Hex([byte[]]$bytes) {
  $sha = [System.Security.Cryptography.SHA256]::Create()
  try { return ([System.Convert]::ToHexString($sha.ComputeHash($bytes))).ToLowerInvariant() }
  finally { $sha.Dispose() }
}

function Get-SourceSha256([string]$payloadRoot) {
  $rels = [System.Collections.Generic.List[string]]::new()
  foreach ($f in Get-ChildItem (Join-Path $payloadRoot 'injectee\src') -Recurse -File -Filter '*.cs') {
    $rels.Add($f.FullName.Substring($payloadRoot.Length + 1).Replace('\', '/'))
  }
  $rels.Add('injectee/XbotInjectee.runtimeconfig.json')
  foreach ($f in Get-ChildItem (Join-Path $payloadRoot 'shim\src') -Recurse -File -Filter '*.rs') {
    $rels.Add($f.FullName.Substring($payloadRoot.Length + 1).Replace('\', '/'))
  }
  $rels.Add('shim/Cargo.toml')
  $rels.Add('shim/Cargo.lock')
  $sorted = $rels.ToArray()
  [System.Array]::Sort($sorted, [System.StringComparer]::Ordinal)

  $ms = [System.IO.MemoryStream]::new()
  try {
    $utf8 = [System.Text.Encoding]::UTF8
    foreach ($rel in $sorted) {
      $full = Join-Path $payloadRoot ($rel.Replace('/', '\'))
      $bytes = [System.IO.File]::ReadAllBytes($full)
      $relBytes = $utf8.GetBytes($rel)
      $lenBytes = $utf8.GetBytes($bytes.Length.ToString([System.Globalization.CultureInfo]::InvariantCulture))
      $ms.Write($relBytes, 0, $relBytes.Length); $ms.WriteByte(0)
      $ms.Write($lenBytes, 0, $lenBytes.Length); $ms.WriteByte(0)
      $ms.Write($bytes, 0, $bytes.Length); $ms.WriteByte(0)
    }
    return Get-Sha256Hex $ms.ToArray()
  } finally { $ms.Dispose() }
}

function Test-PayloadManifest([string]$payloadRoot, [string]$deployDir, [string]$manifestFile) {
  if (-not (Test-Path $manifestFile)) { throw "missing $manifestFile" }
  $manifest = Get-Content $manifestFile -Raw -Encoding UTF8 | ConvertFrom-Json
  $actualSource = Get-SourceSha256 $payloadRoot
  if ($manifest.sourceSha256 -ne $actualSource) {
    throw "sourceSha256 mismatch (manifest=$($manifest.sourceSha256), actual=$actualSource); run scripts/build-payload.ps1"
  }
  $identity = (Get-Content (Join-Path $deployDir 'XbotInjectee.identity') -Raw -Encoding UTF8).Trim()
  if ($manifest.identity -ne $identity) {
    throw "identity mismatch (manifest=$($manifest.identity), file=$identity); run scripts/build-payload.ps1"
  }
  foreach ($name in $deployNames) {
    $path = Join-Path $deployDir $name
    if (-not (Test-Path $path)) { throw "missing deployed file: $path" }
    $bytes = [System.IO.File]::ReadAllBytes($path)
    $sha = Get-Sha256Hex $bytes
    $entry = $manifest.files.$name
    if ($null -eq $entry) { throw "manifest missing entry for $name" }
    if ($entry.bytes -ne $bytes.Length -or $entry.sha256 -ne $sha) {
      throw "deployed file mismatch for $name (manifest=$($entry.bytes)B/$($entry.sha256), actual=$($bytes.Length)B/$sha)"
    }
  }
}

if ($CheckOnly) {
  Test-PayloadManifest $payload $deploy $manifestPath
  Write-Host "payload manifest verified: $manifestPath"
  exit 0
}

New-Item -ItemType Directory -Force $deploy | Out-Null

# 1. shim -> payload/deploy/XbotShim.dll
cargo build --release --manifest-path (Join-Path $payload 'shim/Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'payload shim build failed' }
Copy-Item (Join-Path $payload 'shim/target/release/XbotShim.dll') $deploy -Force
Copy-Item (Join-Path $payload 'injectee/XbotInjectee.runtimeconfig.json') $deploy -Force

# 2. injectee -> payload/deploy/XbotInjectee.dll (+ .identity)
$references = @(Get-ChildItem (Join-Path $PSHOME 'ref') -Filter '*.dll' | ForEach-Object FullName)
$references += @((Join-Path $PSHOME 'Microsoft.CodeAnalysis.dll'), (Join-Path $PSHOME 'Microsoft.CodeAnalysis.CSharp.dll'))
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
public static class BuildInjectee {
 private static bool Managed(string path) { try { System.Reflection.AssemblyName.GetAssemblyName(path); return true; } catch (BadImageFormatException) { return false; } }
 public static string Build(string payload, string core, string desktop, string shadowBot) {
   var parse = CSharpParseOptions.Default.WithLanguageVersion(LanguageVersion.CSharp10);
   var trees = Directory.GetFiles(Path.Combine(payload, "injectee", "src"), "*.cs")
     .OrderBy(p => p, StringComparer.OrdinalIgnoreCase)
     .Select(p => CSharpSyntaxTree.ParseText(File.ReadAllText(p), parse, p)).ToList();
   var paths = Directory.GetFiles(core, "*.dll").Concat(Directory.GetFiles(desktop, "*.dll"))
     .Concat(new[] { Path.Combine(shadowBot, "Caliburn.Micro.dll"), Path.Combine(shadowBot, "ShadowBot.Components.Protocol.dll") })
     .Where(Managed).GroupBy(Path.GetFileName, StringComparer.OrdinalIgnoreCase).Select(g => g.Last());
   var refs = paths.Select(p => MetadataReference.CreateFromFile(p));
   var source = string.Join("\n", trees.Select(t => t.ToString()));
   var hash = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(source))).Substring(0, 16);
   var identity = "XbotInjectee.LegacyActivity_" + hash;
   var compilation = CSharpCompilation.Create(identity, trees, refs, new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, optimizationLevel: OptimizationLevel.Release, platform: Platform.X64));
   var output = Path.Combine(payload, "deploy", "XbotInjectee.dll");
   using (var stream = File.Create(output + ".build")) {
     var result = compilation.Emit(stream);
     var errors = result.Diagnostics.Where(d => d.Severity == DiagnosticSeverity.Error).Select(d => d.ToString()).ToArray();
     if (!result.Success) throw new Exception(string.Join(Environment.NewLine, errors));
   }
   File.Move(output + ".build", output, true);
   File.WriteAllText(Path.Combine(payload, "deploy", "XbotInjectee.identity"), identity);
   return output;
 }
}
'@ -ReferencedAssemblies $references -CompilerOptions '/nowarn:1701,1702'

$core = Get-ChildItem (Join-Path $DotnetRoot 'shared\Microsoft.NETCore.App') -Directory | Where-Object Name -Like '6.*' | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
$desktop = Get-ChildItem (Join-Path $DotnetRoot 'shared\Microsoft.WindowsDesktop.App') -Directory | Where-Object Name -Like '6.*' | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $core -or -not $desktop) { throw '.NET 6 core and desktop runtime assemblies are required' }
if (-not (Test-Path (Join-Path $ShadowBotDir 'Caliburn.Micro.dll'))) { throw "ShadowBot reference assemblies not found under $ShadowBotDir (set XBOT_SHADOWBOT_DIR)" }
$out = [BuildInjectee]::Build($payload, $core.FullName, $desktop.FullName, $ShadowBotDir)

# 3. Emit deterministic manifest linking sourceSha256 and final deployed bytes.
$filesMap = [ordered]@{}
foreach ($name in $deployNames) {
  $bytes = [System.IO.File]::ReadAllBytes((Join-Path $deploy $name))
  $filesMap[$name] = [ordered]@{
    bytes = $bytes.Length
    sha256 = (Get-Sha256Hex $bytes)
  }
}
$identity = (Get-Content (Join-Path $deploy 'XbotInjectee.identity') -Raw -Encoding UTF8).Trim()
$manifest = [ordered]@{
  schemaVersion = 1
  identity = $identity
  sourceSha256 = (Get-SourceSha256 $payload)
  files = $filesMap
}
$json = ($manifest | ConvertTo-Json -Depth 5) + "`n"
[System.IO.File]::WriteAllText($manifestPath, $json, [System.Text.UTF8Encoding]::new($false))
Test-PayloadManifest $payload $deploy $manifestPath
Write-Host "payload ready: $out ($identity, sourceSha256=$($manifest.sourceSha256))"

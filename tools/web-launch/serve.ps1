# Serve this folder to the browser on this computer only.
#
# The web build needs an http address: browsers block WebAssembly and service
# workers on file://. This script does that one job on 127.0.0.1, so nothing
# leaves the machine. Close the window to stop it.
#
# Used by "Start Ledge.cmd". A test can pass -NoBrowser.

param(
  [switch]$NoBrowser,
  [int]$Port = 8123
)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($PSScriptRoot)

$types = @{
  '.html'        = 'text/html; charset=utf-8'
  '.js'          = 'text/javascript; charset=utf-8'
  '.css'         = 'text/css; charset=utf-8'
  '.wasm'        = 'application/wasm'
  '.json'        = 'application/json; charset=utf-8'
  '.webmanifest' = 'application/manifest+json; charset=utf-8'
  '.txt'         = 'text/plain; charset=utf-8'
  '.svg'         = 'image/svg+xml'
  '.png'         = 'image/png'
  '.ico'         = 'image/x-icon'
}

$listener = $null
for ($p = $Port; $p -lt ($Port + 10); $p++) {
  try {
    $try = [System.Net.HttpListener]::new()
    $try.Prefixes.Add("http://127.0.0.1:$p/")
    $try.Start()
    $listener = $try
    $Port = $p
    break
  } catch {
    if ($try) { $try.Close() }
  }
}

if (-not $listener) {
  Write-Host 'Could not open a local port for Ledge.'
  exit 1
}

$address = "http://127.0.0.1:$Port/"
Write-Host ''
Write-Host "  Ledge web is at $address"
Write-Host '  Nothing is sent to the internet.'
Write-Host '  Close this window to stop it.'
Write-Host ''

if (-not $NoBrowser) {
  try { Start-Process $address } catch { Write-Host "Open $address in your browser." }
}

while ($listener.IsListening) {
  try {
    $context = $listener.GetContext()
  } catch {
    break
  }

  $response = $context.Response
  try {
    $path = $context.Request.Url.LocalPath
    if ($path -eq '/' -or $path -eq '') { $path = '/index.html' }

    $rel = [Uri]::UnescapeDataString($path).TrimStart('/').Replace('/', [IO.Path]::DirectorySeparatorChar)
    $full = [IO.Path]::GetFullPath([IO.Path]::Combine($root, $rel))

    # A folder is the page inside it, like a web host does: /ledger/ shows
    # /ledger/index.html. A folder name without the last slash gets a redirect,
    # so the page's relative paths still point inside that folder.
    if (Test-Path -LiteralPath $full -PathType Container) {
      if (-not $path.EndsWith('/')) {
        $response.StatusCode = 301
        $response.Headers['Location'] = "$path/"
        $response.ContentLength64 = 0
        # continue, not return: return would end this whole script, and the
        # server would stop after one redirect.
        continue
      }
      $full = [IO.Path]::Combine($full, 'index.html')
    }

    $inside = $full.Equals($root, [StringComparison]::OrdinalIgnoreCase) -or
      $full.StartsWith($root + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)
    if (-not $inside -or -not (Test-Path -LiteralPath $full -PathType Leaf)) {
      $response.StatusCode = 404
      $body = [Text.Encoding]::UTF8.GetBytes('Not found')
      $response.ContentType = 'text/plain; charset=utf-8'
      $response.ContentLength64 = $body.Length
      $response.OutputStream.Write($body, 0, $body.Length)
    } else {
      $bytes = [IO.File]::ReadAllBytes($full)
      $ext = [IO.Path]::GetExtension($full).ToLowerInvariant()
      $response.ContentType = if ($types.ContainsKey($ext)) { $types[$ext] } else { 'application/octet-stream' }
      # A fresh copy each time, so a new build is never hidden by the cache.
      $response.Headers['Cache-Control'] = 'no-store'
      $response.ContentLength64 = $bytes.Length
      $response.OutputStream.Write($bytes, 0, $bytes.Length)
    }
  } catch {
    try { $response.StatusCode = 500 } catch { }
  } finally {
    try { $response.OutputStream.Close() } catch { }
  }
}

$listener.Close()

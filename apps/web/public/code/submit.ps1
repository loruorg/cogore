# Cogore code practice: send the source files of this folder for review.
# Usage: & ([scriptblock]::Create((irm https://cogore.com/code/submit.ps1))) SESSION_ID UPLOAD_TOKEN [API_BASE] [-Yes] [-Notes TEXT]
# -Yes sends the files with no question, for a coding agent or a script with no console.
# Works in PowerShell 5.1 and 7. Keep this file ASCII: 5.1 can read a download as Latin-1.
# The script never calls exit when it runs as a script block, so the window stays open.
# $LASTEXITCODE is 0 after a successful upload and 1 after a failure.
param(
  [string]$SessionId,
  [string]$UploadToken,
  [string]$ApiBase = 'https://api.cogore.com',
  [switch]$Yes,
  [string]$Notes = ''
)

$CogoreFileMax = 102400
$CogoreTotalMax = 204800
$CogoreBodyMax = 300000
$CogoreNotesMax = 2000
$CogoreUsage = 'Usage: & ([scriptblock]::Create((irm https://cogore.com/code/submit.ps1))) SESSION_ID UPLOAD_TOKEN [API_BASE] [-Yes] [-Notes TEXT]'

$CogoreExts = @{}
foreach ($e in ('c h cc cpp cxx hpp hh hxx cs fs fsi fsx vb java kt kts scala sc groovy gradle go rs py pyi rb php swift m mm js mjs cjs jsx ts mts cts tsx vue svelte dart lua pl pm r jl ex exs erl hrl clj cljs cljc edn ml mli hs elm zig nim sol sh bash zsh fish ps1 psm1 bat cmd md markdown txt rst adoc json jsonc json5 yaml yml toml xml sql proto graphql gql html htm css scss sass less cmake' -split ' ')) { $CogoreExts[$e] = $true }
$CogoreNames = @{}
foreach ($e in ('makefile gnumakefile dockerfile containerfile gemfile rakefile justfile procfile go.mod' -split ' ')) { $CogoreNames[$e] = $true }
$CogoreSkipDirs = @{}
foreach ($e in ('.git node_modules target dist build vendor venv .venv __pycache__ bin obj .idea .vscode' -split ' ')) { $CogoreSkipDirs[$e] = $true }

# 'K' to keep, 'S' for a file that may hold a secret, $null to skip.
function Get-CogoreKind([string]$Rel) {
  $low = $Rel.ToLowerInvariant()
  $parts = $low.Split('/')
  for ($i = 0; $i -lt $parts.Length - 1; $i++) { if ($CogoreSkipDirs.ContainsKey($parts[$i])) { return $null } }
  $base = $parts[$parts.Length - 1]
  if ($base -match '^\.env' -or $base -match '\.env$' -or $base -match '^id_(rsa|dsa|ecdsa|ed25519)' -or
    $base -match '\.(pem|key|p12|pfx|jks|keystore)$' -or $base -match '^\.(npmrc|pypirc|netrc|git-credentials)$' -or
    $low -match 'secret|credential') { return 'S' }
  if ($base -match 'lock\.(json|ya?ml)$' -or $base -match 'shrinkwrap\.json$' -or $base -match '\.lock$' -or $base -eq 'go.sum') { return $null }
  if ($base -match '[.-]min\.[a-z0-9]+$') { return $null }
  if ($CogoreNames.ContainsKey($base)) { return 'K' }
  $dot = $base.LastIndexOf('.')
  if ($dot -ge 0 -and $CogoreExts.ContainsKey($base.Substring($dot + 1))) { return 'K' }
  return $null
}

function Get-CogoreWalk([string]$Dir, [string]$Prefix) {
  foreach ($item in (Get-ChildItem -LiteralPath $Dir -Force -ErrorAction SilentlyContinue)) {
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
    $rel = if ($Prefix) { $Prefix + '/' + $item.Name } else { $item.Name }
    if ($item.PSIsContainer) {
      if (-not $CogoreSkipDirs.ContainsKey($item.Name)) { Get-CogoreWalk $item.FullName $rel }
    } else { $rel }
  }
}

function Format-CogoreKb([long]$Bytes) {
  if ($Bytes -lt 1024) { return ('{0} B' -f $Bytes) }
  [string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0:0.0} KB', $Bytes / 1024)
}

function ConvertTo-CogoreJson([string]$Text) {
  $escaped = [regex]::Replace($Text, '[\\"\x00-\x1f\x7f]', [Text.RegularExpressions.MatchEvaluator] {
      param($m)
      $code = [int][char]$m.Value
      switch ($code) {
        8 { '\b' }
        9 { '\t' }
        10 { '\n' }
        12 { '\f' }
        13 { '\r' }
        34 { '\"' }
        92 { '\\' }
        default { '\u{0:x4}' -f $code }
      }
    })
  '"' + $escaped + '"'
}

function Get-CogoreField($Reply, [string]$Name) {
  if ($null -eq $Reply -or -not ($Reply.PSObject.Properties.Name -contains $Name)) { return '' }
  $value = [string]$Reply.$Name
  $value = [regex]::Replace($value, '[\x00-\x1f\x7f]', '')
  if ($value.Length -gt 300) { $value = $value.Substring(0, 300) }
  $value
}

function Read-CogoreLine([string]$Prompt) {
  Write-Host -NoNewline $Prompt
  # A PowerShell with no console refuses the question.
  try { $line = Read-Host } catch { $line = $null }
  if ($null -eq $line) { '' } else { [string]$line }
}

function Invoke-CogoreSubmit {
  if (-not $SessionId -or -not $UploadToken) { throw $CogoreUsage }
  # The session ID is a UUID. The upload token has 43 base64url characters.
  if ($SessionId -notmatch '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$') { throw 'The session ID is not valid. Copy the command from the browser again.' }
  if ($UploadToken -cnotmatch '^[A-Za-z0-9_-]{43}$') { throw 'The upload token is not valid. Copy the command from the browser again.' }
  if ($ApiBase -notmatch '^https?://.') { throw 'The API address must start with http:// or https://.' }
  if ($ApiBase -cnotmatch '^[A-Za-z0-9._~:/?#@%+=,;&-]+$') { throw 'The API address is not valid.' }
  $api = $ApiBase.TrimEnd('/')

  $here = (Get-Location -PSProvider FileSystem).ProviderPath
  $homeDir = [Environment]::GetFolderPath('UserProfile')
  $root = [IO.Path]::GetPathRoot($here)
  if ($here.TrimEnd('\', '/') -eq $homeDir.TrimEnd('\', '/') -or $here -eq $root) { throw 'Run this command in your project folder.' }

  $listed = @()
  $inGit = $false
  if (Get-Command git -CommandType Application -ErrorAction SilentlyContinue) {
    $null = & git rev-parse --is-inside-work-tree 2>$null
    $inGit = ($LASTEXITCODE -eq 0)
  }
  if ($inGit) {
    # Read the list as UTF-8 with NUL separators, so no file name is quoted or garbled.
    $start = New-Object Diagnostics.ProcessStartInfo('git', 'ls-files -z --cached --others --exclude-standard')
    $start.WorkingDirectory = $here
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.StandardOutputEncoding = New-Object Text.UTF8Encoding($false)
    $git = [Diagnostics.Process]::Start($start)
    $names = $git.StandardOutput.ReadToEnd()
    $git.WaitForExit()
    if ($git.ExitCode -ne 0) { throw 'Git cannot list the files in this folder.' }
    $listed = $names.Split([char]0)
  } else {
    $listed = @(Get-CogoreWalk $here '')
  }

  $unique = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::Ordinal)
  foreach ($rel in $listed) { if ($rel) { $null = $unique.Add($rel) } }
  $sorted = New-Object 'string[]' $unique.Count
  $unique.CopyTo($sorted)
  [Array]::Sort($sorted, [StringComparer]::Ordinal)

  $strict = New-Object Text.UTF8Encoding($false, $true)
  $files = New-Object 'Collections.Generic.List[object]'
  $sizes = New-Object 'Collections.Generic.List[object]'
  [long]$total = 0
  $over = $false
  foreach ($rel in $sorted) {
    $kind = Get-CogoreKind $rel
    if (-not $kind) { continue }
    if ($kind -eq 'S') { Write-Host "Skipped, may hold a secret: $rel"; continue }
    try { $full = [IO.Path]::Combine($here, $rel); $info = New-Object IO.FileInfo($full) } catch { continue }
    if (-not $info.Exists -or ($info.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
    if ($info.Length -gt $CogoreFileMax) { Write-Host "Skipped, larger than 100 KB: $rel"; continue }
    if ($over) {
      $total += $info.Length
      $sizes.Add([pscustomobject]@{ Size = $info.Length; Path = $rel })
      continue
    }
    try { $bytes = [IO.File]::ReadAllBytes($full) } catch { continue }
    if ([Array]::IndexOf($bytes, [byte]0) -ge 0) { continue }
    try { $text = $strict.GetString($bytes) } catch { continue }
    if ($text -cmatch '-----BEGIN [A-Z ]*PRIVATE KEY') { Write-Host "Skipped, may hold a secret: $rel"; continue }
    $files.Add([pscustomobject]@{ Path = $rel; Text = $text })
    $sizes.Add([pscustomobject]@{ Size = $bytes.Length; Path = $rel })
    $total += $bytes.Length
    if ($total -gt $CogoreTotalMax) { $over = $true }
  }

  if ($over) {
    Write-Host 'Largest files:'
    foreach ($s in ($sizes | Sort-Object -Property Size -Descending | Select-Object -First 10)) {
      Write-Host ('  {0}  {1}' -f (Format-CogoreKb $s.Size).PadLeft(10), $s.Path)
    }
    throw ('The files are {0}. The limit is 200 KB. Remove the largest files or add them to .gitignore.' -f (Format-CogoreKb $total))
  }
  if ($files.Count -eq 0) { throw 'No source files found in this folder.' }

  Write-Host 'Files to send:'
  foreach ($s in $sizes) { Write-Host ('  {0}  {1}' -f (Format-CogoreKb $s.Size).PadLeft(10), $s.Path) }
  $noun = if ($files.Count -eq 1) { 'file' } else { 'files' }
  Write-Host ('Total: {0} {1}, {2}' -f $files.Count, $noun, (Format-CogoreKb $total))

  if (-not $Yes) {
    $answer = Read-CogoreLine 'Send these files to Cogore for AI review? [y/N] '
    if ($answer -notmatch '^(y|yes)$') {
      Write-Host 'Nothing was sent.'
      if (-not $answer -and [Console]::IsInputRedirected) {
        Write-Host 'No console can answer. If the owner of the files agrees, run the command again with -Yes at the end.'
      }
      return 1
    }
  }
  $notes = $Notes
  if (-not $Yes -and -not $notes) { $notes = Read-CogoreLine 'Notes for the reviewer (optional): ' }
  # The server counts characters as code points: a surrogate pair is one character.
  $points = 0
  for ($i = 0; $i -lt $notes.Length; $i++) {
    if ([char]::IsLowSurrogate($notes[$i])) { continue }
    if ($points -eq $CogoreNotesMax) {
      $notes = $notes.Substring(0, $i)
      Write-Host 'The notes were cut to 2000 characters.'
      break
    }
    $points++
  }

  $json = New-Object Text.StringBuilder
  $null = $json.Append('{"files":[')
  for ($i = 0; $i -lt $files.Count; $i++) {
    if ($i -gt 0) { $null = $json.Append(',') }
    $null = $json.Append('{"path":').Append((ConvertTo-CogoreJson $files[$i].Path))
    $null = $json.Append(',"content":').Append((ConvertTo-CogoreJson $files[$i].Text)).Append('}')
  }
  $null = $json.Append(']')
  if ($notes) { $null = $json.Append(',"notes":').Append((ConvertTo-CogoreJson $notes)) }
  $null = $json.Append(',"consent":true}')
  $body = (New-Object Text.UTF8Encoding($false)).GetBytes($json.ToString())
  if ($body.Length -gt $CogoreBodyMax) { throw 'The upload is too large after encoding. Remove some files and try again.' }

  Write-Host 'Sending...'
  Add-Type -AssemblyName System.Net.Http
  try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }
  $client = New-Object Net.Http.HttpClient
  try {
    $client.Timeout = [TimeSpan]::FromSeconds(180)
    $client.DefaultRequestHeaders.ExpectContinue = $false
    $request = New-Object Net.Http.HttpRequestMessage([Net.Http.HttpMethod]::Post, "$api/v1/code/sessions/$SessionId/bundle")
    $request.Headers.Authorization = New-Object Net.Http.Headers.AuthenticationHeaderValue('Bearer', $UploadToken)
    $request.Headers.Accept.ParseAdd('application/json')
    $content = [Net.Http.ByteArrayContent]::new($body)
    $content.Headers.ContentType = New-Object Net.Http.Headers.MediaTypeHeaderValue('application/json')
    $request.Content = $content
    try { $response = $client.SendAsync($request).GetAwaiter().GetResult() }
    catch { throw "Cannot connect to $api. Check your connection and try again." }
    $status = [int]$response.StatusCode
    $replyText = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult()
  } finally { $client.Dispose() }

  $reply = $null
  try { $reply = $replyText | ConvertFrom-Json -ErrorAction Stop } catch { }
  if ($status -ge 200 -and $status -lt 300) {
    $result = Get-CogoreField $reply 'status'
    if ($result -eq 'failed') { throw 'Review is not available now. Go back to the browser.' }
    if (-not $result) { $result = 'received' }
    Write-Host ('Sent {0} {1}. Status: {2}.' -f $files.Count, $noun, $result)
    Write-Host 'Go back to the browser tab.'
    return 0
  }
  if ($status -eq 429) { throw 'No reviews left today. Try again tomorrow.' }
  $message = Get-CogoreField $reply 'error'
  if (-not $message) { $message = Get-CogoreField $reply 'detail' }
  if (-not $message) { $message = 'The upload failed.' }
  throw ('{0} (HTTP {1})' -f $message, $status)
}

$CogoreCode = 1
try { $CogoreCode = Invoke-CogoreSubmit | Select-Object -Last 1 }
catch { Write-Host ('Error: ' + $_.Exception.Message) -ForegroundColor Red }
$global:LASTEXITCODE = $CogoreCode
if ($PSCommandPath) { exit $CogoreCode }

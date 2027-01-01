# Run only in the offline test VM. viewer.exe is the isolated cargo example.
param([string]$Mode='edit',[int]$Device=0)
$ErrorActionPreference='Stop'
if (!(Test-Path C:\keyrx-test-vm)) { throw 'VM only' }
$root = Join-Path $PSScriptRoot ([guid]::NewGuid().ToString())
$folder=New-Item -Type Directory "$root\profiles"
$file = Join-Path $folder.FullName 'daily.toml'
Copy-Item "$PSScriptRoot\dvorak_jis_layers.toml" $file
$initial=(Get-FileHash $file).Hash
$start=New-Object Diagnostics.ProcessStartInfo
$start.FileName="$PSScriptRoot\viewer.exe"
$start.Arguments=$root
$start.UseShellExecute=$false
$start.RedirectStandardOutput=$true
$start.CreateNoWindow=$true
$proc=[Diagnostics.Process]::Start($start)
try {
    $url=$proc.StandardOutput.ReadLine()
    if ($url -notmatch '^http://127\.0\.0\.1:\d+/#([a-f0-9]{64})$'){throw 'No private endpoint'}
    $origin=($url -split '/#')[0]
    $token=$Matches[1]
    function Invoke-Editor([string]$action,[int]$id=0,[string]$data='') {
        $h=@{'X-Keyrx'=$token;Origin=$origin;'X-Keyrx-Attempt'="$id";'X-Keyrx-Revision'="$revision"}
        if ($data){ $h['X-Keyrx-Edit']=$data }
        $response=Invoke-WebRequest "$origin/$action" -Headers $h -Method POST -UseBasicParsing -DisableKeepAlive
        $reply=[Text.Encoding]::UTF8.GetString($response.RawContentStream.ToArray()) | ConvertFrom-Json
        if ($reply.error -and $Mode -ne 'blur'){throw $reply.error.message}
        return $reply
    }
    $revision=0
    $state=Invoke-Editor state
    $revision=$state.revision
    $devices=(Invoke-Editor layouts).devices
    "Keyboards: "+$devices.Count
    foreach ($d in $devices) { $d.label }
    if ($Mode -eq 'edit') {
        $data='[{"what":"rule","match":"*","key":"D","was":{"do":"keys","keys":["Q"]},"now":{"do":"keys","keys":["Right"]}}]'
        $draft=Invoke-Editor draft 1 $data
        if (!$draft.after.Contains('D = "Right"') -or (Get-FileHash $file).Hash -ne $initial){ throw 'preview' }
        $null=Invoke-Editor save 1
        if ((Get-FileHash "$folder\daily.keyrx-backup").Hash -ne $initial){throw 'backup'}
        $new=Invoke-Editor reload 2
        if ($new.live.fingerprint -eq $state.live.fingerprint -or $new.reload_error){throw 'reload'}
        $revision=$new.revision
        $null=Invoke-Editor draft 3 restore
        $null=Invoke-Editor save 3
        $old=Invoke-Editor reload 4
        if ($old.live.fingerprint -ne $state.live.fingerprint -or (Get-FileHash $file).Hash -ne $initial){throw 'restore'}
        'OK Windows isolated service: preview, save, backup, reload, restore'
    } elseif ($Mode -eq 'browser') {
        Start-Process msedge.exe -ArgumentList "--no-first-run --user-data-dir=$root\edge --new-window $url"
        $null=$proc.WaitForExit(150000)
    } else {
        $null=Invoke-Editor prepare 1
        $null=Invoke-Editor register 1 ($devices[$Device] | ConvertTo-Json -Compress)
        do {
            Start-Sleep -Milliseconds 200
            $response=Invoke-Editor row 1
        } while ($response.waiting)
        if ($Mode -eq 'blur') {
            if (!$response.error -or $response.row){throw 'expected discarded row'}
            'OK discarded after focus loss'
        } else {
            'Unique positions: '+($response.row -join ',')
        }
        if ((Invoke-Editor state).mode -ne 'remapping'){throw 'lease leaked'}
        'OK remapping resumed'
    }
    if (!$proc.HasExited) { $null=Invoke-Editor close }
} finally {
    if (!$proc.WaitForExit(3000)){ $proc.Kill() }
}

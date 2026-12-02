# 把 demo_output.txt 渲染成终端窗口样式的 PNG（GDI+，零依赖）
Add-Type -AssemblyName System.Drawing

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$src  = Join-Path $here 'demo_output.txt'
$dst  = Join-Path $here '效果图.png'

$lines = [System.IO.File]::ReadAllLines($src, [System.Text.Encoding]::UTF8)

$fontPx   = 15
$lineH    = 27
$padX     = 22
$padY     = 18
$titleH   = 38

$font    = New-Object System.Drawing.Font('Microsoft YaHei', $fontPx, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$fontT   = New-Object System.Drawing.Font('Microsoft YaHei', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$fontB   = New-Object System.Drawing.Font('Microsoft YaHei', 15, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)

# ---- 先量最大宽度
$tmpBmp = New-Object System.Drawing.Bitmap 1, 1
$tmpG   = [System.Drawing.Graphics]::FromImage($tmpBmp)
$tmpG.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
$maxW = 0
foreach ($l in $lines) {
    $w = $tmpG.MeasureString($l, $font).Width
    if ($w -gt $maxW) { $maxW = $w }
}
# 窗口标题字符串也参与宽度
$titleText = 'Windows PowerShell  —  hg8120c_auto.py --demo'
$tw = $tmpG.MeasureString($titleText, $fontT).Width
$maxW = [Math]::Max($maxW, $tw + 200)
$tmpG.Dispose(); $tmpBmp.Dispose()

$W = [int]($maxW + $padX * 2)
$H = [int]($titleH + $padY * 2 + $lines.Count * $lineH + 30)

$bmp = New-Object System.Drawing.Bitmap $W, $H
$g   = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode     = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

# ---- 背景
$bg = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(12,12,12))
$g.FillRectangle($bg, 0, 0, $W, $H)

# ---- 标题栏
$tb = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(32,32,32))
$g.FillRectangle($tb, 0, 0, $W, $titleH)

# 三个圆点
$dots = @(@(255,95,86), @(255,189,46), @(39,201,63))
for ($i = 0; $i -lt 3; $i++) {
    $b = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb($dots[$i][0], $dots[$i][1], $dots[$i][2]))
    $g.FillEllipse($b, 14 + $i * 22, 13, 13, 13)
    $b.Dispose()
}
$tc = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(200,200,200))
$g.DrawString($titleText, $fontT, $tc, 84, 12)

# ---- 颜色规则
function GetColor($l) {
    if ($l.StartsWith('===')) { return [System.Drawing.Color]::FromArgb(61,184,200) }
    if ($l.StartsWith('[+]')) { return [System.Drawing.Color]::FromArgb(78,201,176) }
    if ($l.StartsWith('[-]')) { return [System.Drawing.Color]::FromArgb(244,71,71) }
    if ($l.StartsWith('[!]')) { return [System.Drawing.Color]::FromArgb(220,220,170) }
    if ($l.StartsWith('[*]')) { return [System.Drawing.Color]::FromArgb(120,132,142) }
    if ($l.StartsWith('    ')) { return [System.Drawing.Color]::FromArgb(120,132,142) }
    if ($l -match '配置|JSON') { return [System.Drawing.Color]::FromArgb(120,132,142) }
    return [System.Drawing.Color]::FromArgb(215,215,215)
}

$y = $titleH + $padY
foreach ($l in $lines) {
    if ($l -match '^\s(超管|LOID|宽带)') {
        # 标签 + 值 分色
        $tag = $Matches[1]
        $idx = $l.IndexOf($tag)
        $pre = $l.Substring(0, $idx + $tag.Length)
        $rest = $l.Substring($idx + $tag.Length)
        $lab = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(220,180,90))
        $g.DrawString($pre, $fontB, $lab, $padX, $y)
        $x2 = $padX + $g.MeasureString($pre, $fontB).Width
        $val = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(235,235,235))
        # 密码/取值用绿色高亮
        $g.DrawString($rest, $fontB, $val, $x2, $y)
        $lab.Dispose(); $val.Dispose()
    }
    else {
        $c = GetColor($l)
        $br = New-Object System.Drawing.SolidBrush $c
        $g.DrawString($l, $font, $br, $padX, $y)
        $br.Dispose()
    }
    $y += $lineH
}

# ---- 底部 DEMO 水印标记
$wm = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(90,90,90))
$g.DrawString('DEMO · 样例数据（非真机输出）', $fontT, $wm, $padX, ($H - 26))
$wm.Dispose()

$g.Dispose()
$bmp.Save($dst, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

Write-Output ('saved: ' + $dst)
Write-Output ('size : ' + $W + ' x ' + $H)

#Requires -Version 7
# 實測：真的按熱鍵、在記事本打字、存檔後讀檔比對。說明見同資料夾的 README.md。
param(
  [ValidateSet('smoke','all')][string]$Phase='smoke',
  [int[]]$Mods=@(3,2,1,6,5,7,0,4,8,10,9,12,11,13,14,15),   # 1=Alt 2=Ctrl 4=Shift 8=Win
  [ValidateSet('matrix','side','order','numpad','state','repeat','focus','record','notify')][string[]]$Only=@('matrix','side','order','numpad','state','repeat','focus','record','notify'),
  [string[]]$Keys,   # 只測這些按鍵，例如 F18,T
  [string]$Exe="$PSScriptRoot\..\..\target\release\ime-tc-sc-switcher.exe"
)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -TypeDefinition @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Threading;
public static class W {
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, sc; public uint fl, t; public IntPtr ex; }
  [StructLayout(LayoutKind.Explicit, Size=40)] struct IN { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KI k; }
  [DllImport("user32.dll")] static extern uint SendInput(uint n, IN[] i, int s);
  [DllImport("user32.dll")] static extern uint MapVirtualKey(uint c, uint t);
  [DllImport("user32.dll")] public static extern short GetKeyState(int vk);
  [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int id, uint m, uint vk);
  [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h, int id);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("imm32.dll")] static extern IntPtr ImmGetDefaultIMEWnd(IntPtr h);
  delegate bool EP(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(EP p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  public static string Title(IntPtr h) { var s = new StringBuilder(300); GetWindowText(h, s, 300); return s.ToString(); }
  public static IntPtr Find(string part) { IntPtr r = IntPtr.Zero; EnumWindows((h,l) => { if (IsWindowVisible(h) && Title(h).Contains(part)) { r = h; return false; } return true; }, IntPtr.Zero); return r; }
  static bool Ext(ushort v) { return v == 0xA3 || v == 0xA5 || v == 0x6F || (v >= 0x21 && v <= 0x28) || v == 0x2D || v == 0x2E || v == 0x5B || v == 0x5C || v == 0x5D || v == 0x90; }
  public static void Key(int vk, bool up) { var i = new IN[1]; i[0].type = 1; i[0].k.vk = (ushort)vk; i[0].k.sc = (ushort)MapVirtualKey((uint)vk, 0); i[0].k.fl = (up ? 2u : 0) | (Ext((ushort)vk) ? 1u : 0); SendInput(1, i, Marshal.SizeOf(typeof(IN))); Thread.Sleep(12); }
  static readonly int[] MV = { 0x11, 0x10, 0x12, 0x5B }; static readonly int[] MB = { 2, 4, 1, 8 };
  public static void Chord(int mods, int vk) { for (int i = 0; i < 4; i++) if ((mods & MB[i]) != 0) Key(MV[i], false); Key(vk, false); Key(vk, true); for (int i = 3; i >= 0; i--) if ((mods & MB[i]) != 0) Key(MV[i], true); }
  // Presses the given modifier keys in order, then the key, and releases them in reverse.
  public static void Raw(int[] mods, int vk) { foreach (int m in mods) Key(m, false); Key(vk, false); Key(vk, true); for (int i = mods.Length - 1; i >= 0; i--) Key(mods[i], true); }
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
  [DllImport("user32.dll")] static extern bool PeekMessage(out MSG m, IntPtr h, uint a, uint b, uint r);
  // Holds the shortcut without the app and presses it: false means another program takes the key first.
  public static bool Received(int mods, int vk) { if (!RegisterHotKey(IntPtr.Zero, 98, (uint)mods | 0x4000, (uint)vk)) return false; Chord(mods, vk); bool got = false; MSG m;
    for (int i = 0; i < 25 && !got; i++) { while (PeekMessage(out m, IntPtr.Zero, 0x312, 0x312, 1)) got = true; Thread.Sleep(10); } UnregisterHotKey(IntPtr.Zero, 98); return got; }
  public static void ReleaseAll() { foreach (int v in new[] { 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0x5B, 0x5C }) Key(v, true); }
  public static bool Focus(IntPtr h) {
    for (int n = 0; n < 20; n++) { if (GetForegroundWindow() == h) return true; uint p, me = GetCurrentThreadId(), fg = GetWindowThreadProcessId(GetForegroundWindow(), out p);
      if (IsIconic(h)) ShowWindow(h, 9); AttachThreadInput(me, fg, true); SetForegroundWindow(h); AttachThreadInput(me, fg, false); Thread.Sleep(50); } return false; }
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v);
  [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint t);
  public static string Lang(IntPtr h) { uint p; return ((long)GetKeyboardLayout(GetWindowThreadProcessId(h, out p)) & 0xFFFF).ToString("X4"); }
  // Waits until the IME of h was switched away and back (the reload), or the time is up.
  public static bool Reloaded(IntPtr h, int ms) { bool away = false; var w = System.Diagnostics.Stopwatch.StartNew();
    while (w.ElapsedMilliseconds < ms) { string l = Lang(h); if (l != "0404") away = true; else if (away) { Thread.Sleep(60); return true; } Thread.Sleep(2); } return away; }
  [StructLayout(LayoutKind.Sequential)] struct GTI { public int cb, flags; public IntPtr active, focus, capture, menu, move, caret; public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint t, ref GTI g);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  // Input state of the front window, logged when typed text goes missing.
  public static string State(IntPtr h) { var g = new GTI { cb = Marshal.SizeOf(typeof(GTI)) }; GetGUIThreadInfo(0, ref g); var s = new StringBuilder(100); GetClassName(g.focus, s, 100);
    return "front=" + (GetForegroundWindow() == h) + " focus=" + s + " flags=0x" + g.flags.ToString("X") + " lang=" + Lang(h) + "/" + Lang(g.focus) + " conv=" + Conv(g.focus == IntPtr.Zero ? h : g.focus); }
  public static int Conv(IntPtr h) { IntPtr r; SendMessageTimeout(ImmGetDefaultIMEWnd(h), 0x283, (IntPtr)1, IntPtr.Zero, 2, 500, out r); return (int)r; }
}
'@
# 每次用新檔名，不受上次沒關掉的分頁影響
$out=[IO.Path]::GetFullPath("$PSScriptRoot\..\..\target\e2e"); $app="$out\app"; $exePath="$app\ime-tc-sc-switcher.exe"; $cfg="$app\config.json"; $name="imetest-$(Get-Date -f HHmmss)"; $txt="$out\$name.txt"; $log="$out\result.txt"; $csv="$out\result.csv"
New-Item -ItemType Directory -Force "$app" | Out-Null
if([W]::FindWindow('ime-tc-sc-switcher.shell',[NullString]::Value) -ne 0){throw '請先結束正在執行的 ime-tc-sc-switcher'}
Copy-Item $Exe $exePath -Force
Set-Content $log "開始 $(Get-Date -f 'yyyy-MM-dd HH:mm:ss') phase=$Phase"; Set-Content $csv '情境,組合,預期,實際,結果'; Set-Content $txt '' -NoNewline
function Log($s){ Write-Host $s; Add-Content $log $s }
function Row($kind,$combo,$want,$got,$res){ Add-Content $csv ('{0},"{1}",{2},{3},{4}' -f $kind,$combo,$want,$got,$res) }
$rk='HKCU:\SOFTWARE\Microsoft\IME\15.0\IMETC'; $rn='Enable Simplified Chinese Output'; $orig=(Get-ItemProperty $rk).$rn
function Reg { (Get-ItemProperty $rk).$rn }
function Char { if((Reg) -eq '0x00000001'){'国'}else{'國'} }
# 長按 Esc 1 秒中止；不論怎麼結束都會還原輸入法設定
$ready="$out\guard.txt"; Remove-Item $ready -ErrorAction SilentlyContinue
[void](Start-Process pwsh "-NoProfile -File `"$PSScriptRoot\guard.ps1`" -Parent $PID -Original $orig -App `"$exePath`" -Log `"$ready`"" -WindowStyle Hidden -PassThru)
for($i=0;$i -lt 100 -and !(Test-Path $ready);$i++){Start-Sleep -m 50}; if(!(Test-Path $ready)){throw '監看程式沒有啟動'}
function WaitFor([scriptblock]$c,$ms=1500){ $w=[Diagnostics.Stopwatch]::StartNew(); while($w.ElapsedMilliseconds -lt $ms){ if(& $c){return $true}; Start-Sleep -m 10 }; $false }
function Name($m,$k){ $p=@(); if($m -band 2){$p+='Ctrl'}; if($m -band 4){$p+='Shift'}; if($m -band 1){$p+='Alt'}; if($m -band 8){$p+='Win'}; ($p+$k) -join '+' }
function Free($m,$vk){ $ok=[W]::RegisterHotKey(0,99,$m,$vk); if($ok){[void][W]::UnregisterHotKey(0,99)}; $ok }
$startMs=[Collections.Generic.List[int]]::new(); $stopMs=[Collections.Generic.List[int]]::new(); $script:badExit=0
function Start-App($t,$n){
  [IO.File]::WriteAllText($cfg,(@{toggle_hotkey=$t;notification_hotkey=$n;show_notification=$true}|ConvertTo-Json))
  $w=[Diagnostics.Stopwatch]::StartNew(); $script:p=Start-Process $exePath -PassThru; $null=$script:p.Handle
  if(!(WaitFor {[W]::FindWindow('ime-tc-sc-switcher.shell',[NullString]::Value) -ne 0} 5000)){throw '程式沒有啟動'}
  $startMs.Add($w.ElapsedMilliseconds) }
function Stop-App {   # 從程式自己的系統匣選單選「結束」
  $w=[Diagnostics.Stopwatch]::StartNew(); $h=[W]::FindWindow('ime-tc-sc-switcher.shell',[NullString]::Value)
  [void][W]::PostMessage($h,0x8001,0,0x205); [void](WaitFor {[W]::FindWindow('#32768',[NullString]::Value) -ne 0} 1000)
  foreach($k in 0x28,0x28,0x0D){[void][W]::PostMessage($h,0x100,$k,0)}
  if($script:p.WaitForExit(3000)){ $stopMs.Add($w.ElapsedMilliseconds); if($script:p.ExitCode){$script:badExit++} }
  else { $script:badExit++; Log '  結束失敗，已強制關閉'; $script:p.Kill(); $script:p.WaitForExit() } }
# 記事本回到前景時，焦點偶爾停在外框而不是輸入區，打的字會全部不見（不開程式也會）。
# 把焦點放回輸入區，並記下發生的位置：若發生在切換之後，就可能是程式造成的
$script:lost=0; $script:noFix=$false; $script:quiet=$false
function Edit-Focus($h){
  if($script:noFix -or [W]::State($h) -match 'focus=RichEdit'){return $true}
  if(WaitFor {[W]::State($h) -match 'focus=RichEdit'} 300){return $true}
  if(!$script:quiet){$script:lost++; Log "  焦點不在輸入區（$([W]::State($h))），由 $((Get-PSCallStack)[2..4].Command -join ' < ') 發現"}
  $e=[Windows.Automation.AutomationElement]::FromHandle($h).FindFirst('Descendants',[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ClassNameProperty,'RichEditD2DPT'))
  if($e){try{$e.SetFocus()}catch{}}; WaitFor {[W]::State($h) -match 'focus=RichEdit'} 500 }
function Pad {
  foreach($try in 1..8){ $h=[W]::Find($name); if($h -ne 0 -and [W]::Focus($h) -and (Edit-Focus $h)){return $h}
    [W]::ReleaseAll(); [W]::Key(0x1B,$false); [W]::Key(0x1B,$true); Start-Sleep -m 500 }
  throw "無法切到記事本，目前前景是「$([W]::Title([W]::GetForegroundWindow()))」" }
function Send-Keys([int[]]$v){ [void](Pad); foreach($k in $v){[W]::Key($k,$false);[W]::Key($k,$true)} }
$guo=0x45,0x4A,0x49,0x36,0x0D   # ㄍㄨㄛˊ + Enter
function Type-Guo { Send-Keys $guo; Start-Sleep -m 60 }
function Clear-Pad { $h=Pad; [W]::Chord(2,0x41); [W]::Key(0x2E,$false); [W]::Key(0x2E,$true); Start-Sleep -m 100 }
$script:unsaved=0
function Read-Pad { [void](Pad); $t0=(Get-Item $txt).LastWriteTimeUtc; [W]::Chord(2,0x53)
  if(!(WaitFor {(Get-Item $txt).LastWriteTimeUtc -ne $t0} 1000)){   # 沒存到檔案就不能拿檔案內容比對
    $h=[W]::Find($name); $script:unsaved++; Log "  沒有存檔成功：前景「$([W]::Title([W]::GetForegroundWindow()))」$([W]::State($h))"
    $d=[W]::FindWindow('#32770','另存新檔'); if($d -ne 0){[void][W]::PostMessage($d,0x10,0,0); Start-Sleep -m 500; Log '  （記事本跳出「另存新檔」，已取消）'}
    return ,@('（沒有存檔）') }
  Start-Sleep -m 50
  # 只留下測試會打的字，不把意外貼上的剪貼簿內容寫進結果
  ,@((Get-Content $txt)|?{$_ -ne ''}|%{ if($_ -match '^[国國A-Za-z0-9]{1,12}$'){$_}else{"（非預期文字 $($_.Length) 字）"} }) }
function Fix-Locks { $i=0; foreach($v in 0x14,0x90,0x91){ if(([W]::GetKeyState($v) -band 1) -ne $locks[$i]){[W]::Key($v,$false);[W]::Key($v,$true)}; $i++ } }
$KeyMap=[ordered]@{}; 65..90|%{$KeyMap["$([char]$_)"]=$_}; 48..57|%{$KeyMap["$([char]$_)"]=$_}; 1..24|%{$KeyMap["F$_"]=0x6F+$_}
foreach($e in 'Backspace 8','Tab 9','Enter 13','Pause 19','CapsLock 20','Esc 27','Space 32','PageUp 33','PageDown 34','End 35','Home 36','Left 37','Up 38','Right 39','Down 40','Insert 45','Delete 46','Apps 93','NumLock 144','ScrollLock 145','; 186','= 187',', 188','- 189','. 190','/ 191','` 192','[ 219','\ 220','] 221',"' 222"){ $a=$e -split ' '; $KeyMap[$a[0]]=[int]$a[1] }
$system=@{'L'='Win+L 會鎖定螢幕';'B'='Win 組合含 B 會重設顯示卡或切到系統匣';'NumLock'='Shift+Alt+NumLock 會開啟滑鼠鍵';'Delete'='Ctrl+Alt+Delete 由系統保留'}
function Reserved($m,$k){ (($m -band 8) -and $k -in 'L','B') -or ((($m -band 5) -eq 5) -and $k -eq 'NumLock') -or ((($m -band 3) -eq 3) -and $k -eq 'Delete') }
function Other($n){ if($n -eq 'Ctrl+Shift+Alt+F11'){'Ctrl+Shift+Alt+F10'}else{'Ctrl+Shift+Alt+F11'} }
# 用這組熱鍵啟動、按一次、打一個字並換行；回傳應該打出的字
function Try-One($n,[scriptblock]$held,[scriptblock]$press){
  Start-App $n (Other $n)
  # 查詢本身會短暫占用同一組鍵，所以先等程式註冊完再查；查不到仍照樣按，以實際有沒有切換為準
  Start-Sleep -m 100; $seen=WaitFor $held 300
  $h=Pad; $r=Reg; & $press; [void][W]::Reloaded($h,450)
  if((Reg) -eq $r){Stop-App; return $(if($seen){'沒切換'}else{'沒註冊到'})}
  if($n -match 'Apps$'){Start-Sleep -m 200; Send-Keys 0x1B}   # 放開選單鍵時記事本會跳出右鍵選單，先關掉
  Fix-Locks; Type-Guo; Send-Keys 0x0D; $want=Char; Stop-App; $want }
$sum=[ordered]@{}; function Count($kind,$res){ if(!$sum.Contains($kind)){$sum[$kind]=@{通過=0;重測通過=0;失敗=0}}; $sum[$kind][$res]++ }
$fails=[Collections.Generic.List[string]]::new()
# items：@{n=名稱; held=...; press=...}。每 12 個存檔讀檔一次，有問題的逐一重測
function Run-Items($kind,$items){
  for($b=0;$b -lt $items.Count;$b+=12){ $part=@($items[$b..([Math]::Min($b+11,$items.Count-1))]); Clear-Pad; Start-Sleep -m 300
    $want=@(foreach($it in $part){ Try-One $it.n $it.held $it.press }); $typed=@($want|?{$_ -in '国','國'}); $got=Read-Pad
    Add-Content "$out\typed.txt" "[$kind $($part[0].n) … $($part[-1].n)] $($got -join ' ')"
    $aligned=$got.Count -eq $typed.Count; $j=0
    for($i=0;$i -lt $part.Count;$i++){ $w=$want[$i]; $g=''; if($w -in '国','國'){ if($aligned){$g=$got[$j]}; $j++ }
      if($g -and $g -eq $w){ Row $kind $part[$i].n $w $g '通過'; Count $kind '通過'; continue }
      Clear-Pad; Start-Sleep -m 400; $w2=Try-One $part[$i].n $part[$i].held $part[$i].press; $g2=(Read-Pad) -join ' '
      $res= if($g2 -and $g2 -eq $w2){'重測通過'}else{'失敗'}; Row $kind $part[$i].n "$w→$w2" "$g→$g2" $res; Count $kind $res
      if($res -eq '失敗'){$fails.Add("$kind $($part[$i].n)：預期 $w2，實際 $g2"); Log "  失敗 $kind $($part[$i].n)：預期 $w2，實際 $g2"} } } }
function Item($m,$k,$vk=$KeyMap[$k],[int[]]$raw){ $n=Name $m $k
  $press= if($raw){ {[W]::Raw($raw,$vk)}.GetNewClosure() } else { {[W]::Chord($m,$vk)}.GetNewClosure() }
  $free=${function:Free}; @{n=$n;held={!(& $free $m $vk)}.GetNewClosure();press=$press} }
function Pick($m){ foreach($k in 'F','J','F9','F8','K','Y','F7'){ if(($m -in 0,4) -and $k -notmatch '^F\d'){continue}; if(!(Reserved $m $k) -and (Free $m $KeyMap[$k])){return $k} } }
$all=[Diagnostics.Stopwatch]::StartNew(); $locks=0x14,0x90,0x91|%{[W]::GetKeyState($_) -band 1}; $taken=@(); $grabbed=@(); $skipped=@(); Remove-Item "$out\typed.txt" -ErrorAction SilentlyContinue
try {
  Set-ItemProperty $rk $rn '0x00000000'
  Start-Process notepad.exe $txt; if(!(WaitFor {[W]::Find($name) -ne 0} 8000)){throw '記事本沒有開啟'}; [void](Pad); Start-Sleep -m 800
  # 0. 先確認測試環境：不開程式，直接打字應該是繁體
  foreach($try in 1..3){ Clear-Pad; Start-Sleep -m 400; $sa=[W]::State((Pad)); Type-Guo; $g=(Read-Pad) -join ' '; if($g -eq '國'){break}
    Log "  不開程式時第 $try 次打字得到「$g」`n      前 $sa`n      後 $([W]::State((Pad)))"; Start-Sleep -m 800 }
  if($g -ne '國'){throw "環境不對：不開程式時打「ㄍㄨㄛˊ」得到「$g」，請切到微軟注音的中文模式"}
  # 1. 每種修飾鍵 × 每個按鍵
  if($Phase -eq 'smoke'){$Mods=@(3)}
  if('matrix' -in $Only){ foreach($m in $Mods){ $t0=$all.Elapsed.TotalSeconds; $items=@(); $tk=@(); $kind="全組合 $(Name $m '*')"
    foreach($k in $KeyMap.Keys){ if($Keys -and $k -notin $Keys){continue}; if(($m -in 0,4) -and $k -notmatch '^F\d+$'){continue}
      if(Reserved $m $k){$skipped+="$(Name $m $k)（$($system[$k])）"; Row $kind (Name $m $k) '' '' '刻意不測'; continue}
      if(Free $m $KeyMap[$k]){
        # Win 組合可能註冊得到、按了卻被別的程式（例如 PowerToys）收走；先不開程式試一次
        if(($m -band 8) -and !(& {[void](Pad); [W]::Received($m,$KeyMap[$k])})){$grabbed+=Name $m $k; Row $kind (Name $m $k) '' '' '被攔走'; Start-Sleep -m 300; [W]::Key(0x1B,$false); [W]::Key(0x1B,$true); continue}
        $items+=Item $m $k}else{$tk+=$k; Row $kind (Name $m $k) '' '' '被占用'} }
    Run-Items $kind $items; if($tk){$taken+="$(Name $m '*')：$($tk -join ' ')"}
    $c=$sum[$kind]; Log ("{0,-28} 打字 {1}｜通過 {2} 重測通過 {3} 失敗 {4}｜被占用 {5}｜{6}s" -f $kind,$items.Count,$c.通過,$c.重測通過,$c.失敗,$tk.Count,[int]($all.Elapsed.TotalSeconds-$t0)) } }
  if($Phase -eq 'all'){
    # 2. 左右修飾鍵
    $side=@{2=@(@('左Ctrl',0xA2),@('右Ctrl',0xA3));4=@(@('左Shift',0xA0),@('右Shift',0xA1));1=@(@('左Alt',0xA4),@('右Alt',0xA5));8=@(@('左Win',0x5B),@('右Win',0x5C))}
    if('side' -in $Only){ $items=@(); foreach($m in 2,4,1,8){ $k=Pick $m; foreach($s in $side[$m]){ $it=Item $m $k $KeyMap[$k] @($s[1]); $it.label="$($s[0])+$k"; $items+=$it } }
    foreach($a in $side[4]){ foreach($b in $side[1]){ $it=Item 5 'F' 0x46 @($a[1],$b[1]); $it.label="$($a[0])+$($b[0])+F"; $items+=$it } }
    foreach($it in $items){ Run-Items "左右鍵 $($it.label)" @($it) } }
    # 3. 按下順序
    if('order' -in $Only){ foreach($o in @(0x11,0x10,0x12),@(0x11,0x12,0x10),@(0x10,0x11,0x12),@(0x10,0x12,0x11),@(0x12,0x11,0x10),@(0x12,0x10,0x11)){ $l=($o|%{@{0x11='Ctrl';0x10='Shift';0x12='Alt'}[$_]}) -join '→'; Run-Items "按下順序 $l→F" @(Item 7 'F' 0x46 $o) }
    Run-Items '按下順序 Alt→Shift→F' @(Item 5 'F' 0x46 @(0x12,0x10)) }
    # 4. 數字鍵盤
    if('numpad' -in $Only){ $items=@(); foreach($v in (0x60..0x6B)+(0x6D..0x6F)){ if(Free 3 $v){$items+=Item 3 ('0x{0:X2}' -f $v) $v}else{$taken+="數字鍵盤 0x$('{0:X2}' -f $v)"} }; Run-Items '數字鍵盤 Ctrl+Alt+*' $items }
    # 5. 切換當下的狀態
    if('state' -in $Only){ Start-App 'Shift+Alt+F' 'Ctrl+Shift+Alt+X'
    function Toggle { $h=Pad; $r=Reg; [W]::Chord(5,0x46); [void][W]::Reloaded($h,450); (Reg) -ne $r }
    function Check($kind,$want,$got){ $res= if($want -eq $got){'通過'}else{'失敗'}; Row '切換當下' $kind $want $got $res; Count '切換當下' $res; Log "  切換當下 $kind：預期 $want，實際 $got $res"; if($res -eq '失敗'){$fails.Add("切換當下 $kind：預期 $want，實際 $got")} }
    foreach($x in 1,2){ Clear-Pad; Start-Sleep -m 300; $old=Char; Send-Keys 0x45,0x4A,0x49,0x36; Start-Sleep -m 200; [void](Toggle); Type-Guo; Check "字還沒選就切換 $x" "$old$(Char)" ((Read-Pad) -join ' ') }
    foreach($x in 1,2){ Clear-Pad; Start-Sleep -m 300; Send-Keys 0x14; [void](Toggle); Send-Keys 0x14; Start-Sleep -m 100; Type-Guo; Check "Caps Lock 開著時切換 $x" (Char) ((Read-Pad) -join ' ') }
    foreach($x in 1,2){ Clear-Pad; Start-Sleep -m 300; Send-Keys 0x10; Start-Sleep -m 200; Send-Keys 0x41,0x42; [void](Toggle); Send-Keys 0x41,0x42; $g=(Read-Pad) -join ' '; Log "  英文模式切換前後各打 ab：$g"
      $eng=$g -eq 'abab'; if(!$eng){Send-Keys 0x1B}; Clear-Pad; if($eng){Send-Keys 0x10; Start-Sleep -m 200}; Type-Guo; Check "英文模式時切換，回中文後打字 $x" (Char) ((Read-Pad) -join ' ') }
    Stop-App }
    # 5b. 同一次啟動內連續切換打字；對照組由測試腳本自己佔住熱鍵，不開程式也不切換
    if('repeat' -in $Only){ foreach($g in @('Shift+Alt+F',5,1),@('Ctrl+Shift+Alt+F',7,1),@('對照 Shift+Alt+F',5,0)){ $label,$m,$real=$g; $kind="連續切換 $label"
      if($real){Start-App $label 'Ctrl+Shift+Alt+F11'; [void](WaitFor {!(Free $m 0x46)})}else{[void][W]::RegisterHotKey(0,50,$m,0x46)}
      Clear-Pad; Start-Sleep -m 400
      foreach($x in 1..10){ $h=Pad; $r=Reg; [W]::Chord($m,0x46); if($real){[void][W]::Reloaded($h,450); if((Reg) -eq $r){Log "  $kind 第 $x 次沒切換"}}else{Start-Sleep -m 200}
        $before=[W]::State($h); Type-Guo; $after=[W]::State($h); $got=(Read-Pad) -join ' '; $w=Char; $res= if($got -eq $w){'通過'}else{'失敗'}
        Row $kind "第 $x 次" $w $got $res; Count $kind $res; if($res -eq '失敗'){$fails.Add("$kind 第 $x 次：預期 $w，實際 $got"); Log "  $kind 第 $x 次 預期 $w 實際 $got`n    打字前 $before`n    打字後 $after"}
        Clear-Pad }
      if($real){Stop-App}else{[void][W]::UnregisterHotKey(0,50)} } }
    # 5c. 按完熱鍵後焦點要留在輸入區。先單獨按一次 Alt 才會重現問題；對照組只佔住熱鍵、不開程式，只記錄不計分
    if('focus' -in $Only){ foreach($m in $Mods){ if(!($m -band 1)){continue}; $k=Pick $m; if(!$k){continue}; $label=Name $m $k; $vk=$KeyMap[$k]; $bad=0
      [void][W]::RegisterHotKey(0,50,$m,$vk)
      foreach($x in 1..3){ [void](Pad); [W]::Raw(@(),0x12); Start-Sleep -m 150; $script:quiet=$true; $h=Pad; $script:quiet=$false; [W]::Chord($m,$vk); Start-Sleep -m 250; if([W]::State($h) -notmatch 'focus=RichEdit'){$bad++} }
      [void][W]::UnregisterHotKey(0,50); $script:quiet=$true; [void](Pad); $script:quiet=$false; Log "  對照（不開程式）$label：3 次中焦點跑掉 $bad 次"
      Start-App $label (Other $label); Start-Sleep -m 200
      foreach($x in 1..4){ Clear-Pad; [W]::Raw(@(),0x12); Start-Sleep -m 150; $script:quiet=$true; $h=Pad; $script:quiet=$false; Start-Sleep -m 100; $r=Reg; [W]::Chord($m,$vk); [void][W]::Reloaded($h,450); Start-Sleep -m 100
        $a=[W]::State($h); $script:noFix=$true; Type-Guo; $script:noFix=$false; $g=(Read-Pad) -join ' '; $w=Char
        $ok=$g -eq $w -and $a -match 'focus=RichEdit' -and (Reg) -ne $r; $res= if($ok){'通過'}else{'失敗'}; Row '按完後的焦點' "$label 第 $x 次" $w $g $res; Count '按完後的焦點' $res
        if(!$ok){$fails.Add("按完後的焦點 $label 第 $x 次"); Log "  按完後的焦點 $label $x 預期 $w 實際 $g`n      $a"} }
      # 按住修飾鍵連按兩下：兩次都要收到，放開後修飾鍵不能卡住
      $h=Pad; $r=Reg; $n=0; foreach($i in 0..3){ if($m -band @(2,4,1,8)[$i]){[W]::Key(@(0x11,0x10,0x12,0x5B)[$i],$false)} }
      foreach($y in 1,2){ [W]::Key($vk,$false); [W]::Key($vk,$true); if(WaitFor {(Reg) -ne $r} 600){$n++; $r=Reg}; Start-Sleep -m 500 }
      foreach($i in 3..0){ if($m -band @(2,4,1,8)[$i]){[W]::Key(@(0x11,0x10,0x12,0x5B)[$i],$true)} }; Start-Sleep -m 50
      $stuck=@(0xA0,0xA1,0xA2,0xA3,0xA4,0xA5,0x5B,0x5C|?{[W]::GetAsyncKeyState($_) -band 0x8000}).Count; $res= if($n -eq 2 -and !$stuck){'通過'}else{'失敗'}
      Row '按住連按' $label 2 $n $res; Count '按住連按' $res; if($res -eq '失敗'){$fails.Add("按住連按 $label：收到 $n 次，卡住的鍵 $stuck 個")}; Stop-App } }
    # 6. 設定視窗錄製，每類一個代表，錄完回記事本打字
    if('record' -in $Only){ Start-App 'Ctrl+Shift+Alt+F11' 'Ctrl+Shift+Alt+F12'; $cur='Ctrl+Shift+Alt+F11'; $title='ime-tc-sc-switcher 設定'
    foreach($m in $Mods){ $k=Pick $m; if(!$k){Log "  錄製 $(Name $m '*') 沒有可用的鍵"; continue}; $n=Name $m $k; $res='失敗'
      foreach($try in 1,2){ Start-Process $exePath -Wait; if(!(WaitFor {[W]::Find($title) -ne 0} 3000)){continue}
        $s=[W]::Find($title); if(![W]::Focus($s)){continue}; Start-Sleep -m 300
        $btn=[Windows.Automation.AutomationElement]::FromHandle($s).FindFirst('Descendants',[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$cur))
        if(!$btn){Log "  找不到按鈕 $cur"; continue}
        $btn.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -m 200; [W]::Chord($m,$KeyMap[$k])
        $saved=WaitFor {(Get-Content -Raw $cfg|ConvertFrom-Json).toggle_hotkey -eq $n}; if($saved){$cur=$n}
        Clear-Pad; Start-Sleep -m 500; $w=''; $tr=''; foreach($x in 1,2){ $h=Pad; [W]::Chord($m,$KeyMap[$k]); $rl=[W]::Reloaded($h,450); $sa=[W]::State($h); Type-Guo; $w+=Char; $tr+="`n    第 $x 字 切換後重新載入=$rl`n      前 $sa`n      後 $([W]::State($h))" }
        $g=(Read-Pad) -join ' '; $ok=$saved -and $g -eq $w -and $w[0] -ne $w[1]; if($ok){$res= if($try -eq 1){'通過'}else{'重測通過'}; break}else{Log "  錄製 $n 第 $try 次：存檔=$saved 預期 $w 實際 $g；檔案 $([Convert]::ToHexString([IO.File]::ReadAllBytes($txt)))；標題 $([W]::Title((Pad)))$tr"} }
      Row '設定視窗錄製' $n $w $g $res; Count '設定視窗錄製' $res; if($res -eq '失敗'){$fails.Add("設定視窗錄製 $n")} }
    Stop-App }
    # 7. 開關通知，每類一個代表：只確認有開關並存檔
    if('notify' -in $Only){ foreach($m in $Mods){ $k=Pick $m; if(!$k){continue}; $n=Name $m $k; Start-App (Other $n) $n; [void](WaitFor {!(Free $m $KeyMap[$k])}); [void](Pad); $ok=$true
      foreach($v in 'false','true'){ [W]::Chord($m,$KeyMap[$k]); $ok=(WaitFor {(Get-Content -Raw $cfg) -match "`"show_notification`": $v"}) -and $ok }
      $res= if($ok){'通過'}else{'失敗'}; Row '開關通知' $n '' '' $res; Count '開關通知' $res; if(!$ok){$fails.Add("開關通知 $n")}; Stop-App } } }
  # 收尾：關掉測試用的分頁
  Clear-Pad; [void](Read-Pad); $h=Pad; if([W]::Title($h).Contains($name)){[W]::Chord(2,0x57)}
} catch { Log "中斷：$_（第 $($_.InvocationInfo.ScriptLineNumber) 行）" }
finally {
  [W]::ReleaseAll(); if($script:p -and !$script:p.HasExited){$script:p.Kill()}; Set-ItemProperty $rk $rn $orig; Fix-Locks
  Log "記事本焦點不在輸入區共 $($script:lost) 次（已放回後再打字）；存檔失敗 $($script:unsaved) 次"
  Log ''; Log '== 結果 =='; $t=@{通過=0;重測通過=0;失敗=0}
  foreach($k in $sum.Keys){ $c=$sum[$k]; foreach($x in @($t.Keys)){$t[$x]+=$c[$x]}; Log ("{0,-32} 通過 {1} 重測通過 {2} 失敗 {3}" -f $k,$c.通過,$c.重測通過,$c.失敗) }
  Log "已測試 $($t.通過+$t.重測通過+$t.失敗)：通過 $($t.通過)、重測通過 $($t.重測通過)、失敗 $($t.失敗)"; foreach($f in $fails){Log "  失敗：$f"}
  Log '被占用（Windows 或其他程式已註冊，無法使用）：'; foreach($x in $taken){Log "  $x"}
  Log '被攔走（註冊得到，但不開本程式時按了也收不到）：'; if($grabbed){Log "  $($grabbed -join ' ')"}
  Log '刻意不測：'; foreach($x in $skipped){Log "  $x"}
  if($startMs.Count){Log "啟動 $($startMs.Count) 次，平均 $([int]($startMs|measure -Average).Average) ms、最久 $(($startMs|measure -Maximum).Maximum) ms；正常結束 $($stopMs.Count) 次，平均 $([int]($stopMs|measure -Average).Average) ms；異常結束 $($script:badExit) 次"}
  Log "輸入法設定已還原為 $(Reg)，共 $([int]$all.Elapsed.TotalSeconds) 秒"; Log END }

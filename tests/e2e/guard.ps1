# 監看一次實測：長按 Esc 1 秒就中止；測試不論怎麼結束，都關掉受測程式並還原輸入法設定。
param([int]$Parent,[string]$Original,[string]$App,[string]$Log)
Add-Type -Name G -Namespace U -MemberDefinition '[DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v);[DllImport("user32.dll")] public static extern void keybd_event(byte v,byte s,uint f,UIntPtr e);'
Set-Content $Log 'ready'; $held=0; $why='測試結束'; $p=Get-Process -Id $Parent -ErrorAction SilentlyContinue
while($p -and !$p.HasExited){
  if([U.G]::GetAsyncKeyState(0x1B) -band 0x8000){$held+=40}else{$held=0}
  # 不可用 Kill($true)：監看程式也在同一棵行程樹裡，會失敗
  if($held -ge 1000){ $why='長按 Esc 中止'; $p.Kill(); $null=$p.WaitForExit(2000); break }
  Start-Sleep -m 40 }
Get-Process ime-tc-sc-switcher -ErrorAction SilentlyContinue | ?{$_.Path -eq $App} | Stop-Process -Force
foreach($m in 0xA0,0xA1,0xA2,0xA3,0xA4,0xA5,0x5B,0x5C){ if([U.G]::GetAsyncKeyState($m) -band 0x8000){[U.G]::keybd_event($m,0,2,[UIntPtr]::Zero)} }
$k='HKCU:\SOFTWARE\Microsoft\IME\15.0\IMETC'; Set-ItemProperty $k 'Enable Simplified Chinese Output' $Original
Add-Content $Log "$why；輸入法設定 $((Get-ItemProperty $k).'Enable Simplified Chinese Output')"

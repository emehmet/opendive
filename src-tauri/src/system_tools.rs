use std::io::Write;
use std::process::{Command as StdCommand, Stdio};
use std::time::Duration;

use tokio::process::Command;
use tokio_util::sync::CancellationToken;

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    let mut iter = trimmed.char_indices();
    if let Some((idx, _)) = iter.nth(max_chars) {
        format!("{}…\n[output truncated]", &trimmed[..idx])
    } else {
        trimmed.to_string()
    }
}

fn configure_platform_shell(command: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        let wrapped = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {command}"
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &wrapped,
        ]);
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("/bin/zsh");
        cmd.args(["-c", command]);
        cmd
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", command]);
        cmd
    }
}

pub async fn run_shell_command(
    command: &str,
    timeout_ms: Option<u64>,
    cancel: &CancellationToken,
) -> Result<String, String> {
    run_shell_command_with_env(command, timeout_ms, None, cancel).await
}

async fn run_shell_command_with_env(
    command: &str,
    timeout_ms: Option<u64>,
    query_arg: Option<&str>,
    cancel: &CancellationToken,
) -> Result<String, String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Shell command cannot be empty".to_string());
    }
    if cancel.is_cancelled() {
        return Err("Cancelled".to_string());
    }

    let timeout = Duration::from_millis(timeout_ms.unwrap_or(15_000).clamp(1_000, 30_000));
    let mut cmd = configure_platform_shell(trimmed);
    cmd.kill_on_drop(true);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    if let Some(arg) = query_arg {
        cmd.env("OPENDIVE_QUERY_ARG", arg);
    }

    let output = tokio::select! {
        _ = cancel.cancelled() => {
            return Err("Shell command cancelled".to_string());
        }
        _ = tokio::time::sleep(timeout) => {
            return Err(format!("Shell command timed out after {}ms", timeout.as_millis()));
        }
        res = cmd.output() => {
            res.map_err(|e| format!("Failed to execute shell command: {e}"))?
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let code = output.status.code().unwrap_or(-1);

    let mut combined = String::new();
    if !stdout.trim().is_empty() {
        combined.push_str(stdout.trim());
    }
    if !stderr.trim().is_empty() {
        if !combined.is_empty() {
            combined.push_str("\n[stderr]\n");
        }
        combined.push_str(stderr.trim());
    }
    if combined.is_empty() {
        combined = format!("(exit code {code}, no output)");
    } else if !output.status.success() {
        combined = format!("(exit code {code})\n{combined}");
    }

    if !output.status.success() {
        return Err(format!("Command failed (exit {code})"));
    }
    Ok(truncate_chars(&combined, 4000))
}

pub async fn run_system_query(
    kind: &str,
    arg: Option<&str>,
    cancel: &CancellationToken,
) -> Result<String, String> {
    let norm_kind = kind.trim().to_ascii_lowercase();
    match norm_kind.as_str() {
        "installed_apps" | "programs" | "apps" => {
            #[cfg(target_os = "windows")]
            let script = r#"
$paths = @(
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
$items = Get-ItemProperty $paths -ErrorAction SilentlyContinue |
  Where-Object { $_.DisplayName -and $_.DisplayName.Trim() -ne '' } |
  Select-Object -ExpandProperty DisplayName |
  Sort-Object -Unique
$count = @($items).Count
"Total installed programs: $count"
$items | Select-Object -First 120 | ForEach-Object { "- $_" }
"#;
            #[cfg(target_os = "macos")]
            let script = r#"
apps=$(ls -1 /Applications ~/Applications 2>/dev/null | grep -i '\.app$' | sed 's/\.app$//' | sort -u)
count=$(echo "$apps" | grep -c .)
echo "Total installed apps: $count"
echo "$apps" | head -n 120 | sed 's/^/- /'
"#;
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            let script = r#"
apps=$(ls -1 /usr/share/applications ~/.local/share/applications 2>/dev/null | grep '\.desktop$' | sed 's/\.desktop$//' | sort -u)
count=$(echo "$apps" | grep -c .)
echo "Total installed desktop apps: $count"
echo "$apps" | head -n 120 | sed 's/^/- /'
"#;
            run_shell_command_with_env(script, Some(10_000), None, cancel).await
        }
        "running_apps" | "processes" => {
            #[cfg(target_os = "windows")]
            let script = r#"
Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 25 |
  ForEach-Object { "{0} (PID {1}) - {2:N0} MB" -f $_.ProcessName, $_.Id, ($_.WorkingSet64 / 1MB) }
"#;
            #[cfg(target_os = "macos")]
            let script = r#"ps -Ao pid,pcpu,rss,comm -r | head -n 26"#;
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            let script = r#"ps -eo pid,pcpu,rss,comm --sort=-rss | head -n 26"#;
            run_shell_command_with_env(script, Some(8_000), None, cancel).await
        }
        "system_info" | "sysinfo" => {
            #[cfg(target_os = "windows")]
            let script = r#"
$os = Get-CimInstance Win32_OperatingSystem
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$totRam = [math]::Round($os.TotalVisibleMemorySize / 1MB, 1)
$freeRam = [math]::Round($os.FreePhysicalMemory / 1MB, 1)
$usedRam = [math]::Round($totRam - $freeRam, 1)
"OS: $($os.Caption) ($($os.Version))"
"CPU: $cpu"
"RAM: $usedRam GB used / $totRam GB total"
Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Used -ne $null } | ForEach-Object {
  $free = [math]::Round($_.Free / 1GB, 1)
  $total = [math]::Round(($_.Used + $_.Free) / 1GB, 1)
  "Drive $($_.Name): $free GB free / $total GB total"
}
$bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
if ($bat) { "Battery: $($bat.EstimatedChargeRemaining)%" }
"#;
            #[cfg(target_os = "macos")]
            let script = r#"sw_vers; sysctl -n machdep.cpu.brand_string; df -h /"#;
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            let script = r#"uname -a; free -h 2>/dev/null || true; df -h /"#;
            run_shell_command_with_env(script, Some(10_000), None, cancel).await
        }
        "find_files" | "files" => {
            #[cfg(target_os = "windows")]
            let script = r#"
$q = $env:OPENDIVE_QUERY_ARG
$roots = @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('MyDocuments'), (Join-Path $HOME 'Downloads'))
if ($q -and (Test-Path $q)) {
  Get-ChildItem -Path $q -Force -ErrorAction SilentlyContinue | Select-Object -First 40 -ExpandProperty FullName
} else {
  $pat = if ($q) { "*$q*" } else { "*" }
  foreach ($r in $roots) {
    if (Test-Path $r) {
      Get-ChildItem -Path $r -Recurse -Depth 2 -Filter $pat -ErrorAction SilentlyContinue | Select-Object -First 20 -ExpandProperty FullName
    }
  }
}
"#;
            #[cfg(not(target_os = "windows"))]
            let script = r#"
q="${OPENDIVE_QUERY_ARG:-}"
if [ -n "$q" ] && [ -e "$q" ]; then
  ls -la "$q" | head -n 40
else
  find "$HOME/Desktop" "$HOME/Documents" "$HOME/Downloads" -maxdepth 3 -iname "*${q}*" 2>/dev/null | head -n 40
fi
"#;
            run_shell_command_with_env(script, Some(10_000), arg, cancel).await
        }
        "read_file" => {
            let path = arg
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "read_file requires `arg` file path".to_string())?;
            if cancel.is_cancelled() {
                return Err("Cancelled".to_string());
            }
            use tokio::io::AsyncReadExt;
            let info=tokio::fs::metadata(path).await.map_err(|e|e.to_string())?;
            if !info.is_file() || info.len()>1024*1024{return Err("Expected regular file up to 1 MiB".into())}
            let file=tokio::fs::File::open(path).await.map_err(|e|e.to_string())?;
            let mut content=String::new();
            file.take(1024*1024+1).read_to_string(&mut content).await.map_err(|e|e.to_string())?;
            if content.len()>1024*1024{return Err("File too large".into())}
            if content.trim().is_empty() {
                Ok("(file is empty)".to_string())
            } else {
                Ok(truncate_chars(&content, 4000))
            }
        }
        other => Err(format!(
            "Desteklenmeyen system_query türü `{other}` (kullanılabilir: installed_apps, running_apps, system_info, find_files, read_file)"
        )),
    }
}

pub async fn run_system_control(
    command: &str,
    value: Option<i32>,
    cancel: &CancellationToken,
) -> Result<String, String> {
    let cmd_norm = command.trim().to_ascii_lowercase();
    let val = value.unwrap_or(50).clamp(0, 100);

    #[cfg(target_os = "windows")]
    {
        let script = match cmd_norm.as_str() {
            "volume_up" => "(New-Object -ComObject WScript.Shell).SendKeys([char]175); 'Volume up'".to_string(),
            "volume_down" => "(New-Object -ComObject WScript.Shell).SendKeys([char]174); 'Volume down'".to_string(),
            "volume_mute" => "(New-Object -ComObject WScript.Shell).SendKeys([char]173); 'Volume mute toggled'".to_string(),
            "volume_set" => format!(
                "$ws = New-Object -ComObject WScript.Shell; 1..50 | ForEach-Object {{ $ws.SendKeys([char]174) }}; $steps = [math]::Round({val} / 2); if ($steps -gt 0) {{ 1..$steps | ForEach-Object {{ $ws.SendKeys([char]175) }} }}; 'Volume set ~{val}%'"
            ),
            "media_play_pause" => "(New-Object -ComObject WScript.Shell).SendKeys([char]179); 'Media play/pause'".to_string(),
            "media_next" => "(New-Object -ComObject WScript.Shell).SendKeys([char]176); 'Media next'".to_string(),
            "media_prev" => "(New-Object -ComObject WScript.Shell).SendKeys([char]177); 'Media previous'".to_string(),
            "brightness_set" => format!(
                "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1, {val}); 'Brightness set to {val}%'"
            ),
            "dark_mode" => r#"Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -Value 0; Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name SystemUsesLightTheme -Value 0; 'Dark mode enabled'"#.to_string(),
            "light_mode" => r#"Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme -Value 1; Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name SystemUsesLightTheme -Value 1; 'Light mode enabled'"#.to_string(),
            "lock_screen" => "rundll32.exe user32.dll,LockWorkStation; 'Screen locked'".to_string(),
            other => return Err(format!("Desteklenmeyen system_control komutu: {other}")),
        };
        return run_shell_command(&script, Some(8_000), cancel).await;
    }

    #[cfg(target_os = "macos")]
    {
        let script = match cmd_norm.as_str() {
            "volume_up" => "osascript -e 'set volume output volume ((output volume of (get volume settings)) + 10)' && echo 'Volume up'".to_string(),
            "volume_down" => "osascript -e 'set volume output volume ((output volume of (get volume settings)) - 10)' && echo 'Volume down'".to_string(),
            "volume_mute" => "osascript -e 'set volume output muted (not (output muted of (get volume settings)))' && echo 'Volume mute toggled'".to_string(),
            "volume_set" => format!("osascript -e 'set volume output volume {val}' && echo 'Volume set to {val}%'"),
            "media_play_pause" => return Err("Unsupported on this platform".into()),
            "media_next" => return Err("Unsupported on this platform".into()),
            "media_prev" => return Err("Unsupported on this platform".into()),
            "brightness_set" => return Err("Unsupported on this platform".into()),
            "dark_mode" => "osascript -e 'tell application \"System Events\" to tell appearance preferences to set dark mode to true' && echo 'Dark mode enabled'".to_string(),
            "light_mode" => "osascript -e 'tell application \"System Events\" to tell appearance preferences to set dark mode to false' && echo 'Light mode enabled'".to_string(),
            "lock_screen" => "pmset displaysleepnow && echo 'Screen locked'".to_string(),
            other => return Err(format!("Desteklenmeyen system_control komutu: {other}")),
        };
        return run_shell_command(&script, Some(8_000), cancel).await;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if cancel.is_cancelled() {
            return Err("Cancelled".to_string());
        }
        let script = match cmd_norm.as_str() {
            "volume_up" => "pactl set-sink-volume @DEFAULT_SINK@ +10%".to_string(),
            "volume_down" => "pactl set-sink-volume @DEFAULT_SINK@ -10%".to_string(),
            "volume_mute" => "pactl set-sink-mute @DEFAULT_SINK@ toggle".to_string(),
            "volume_set" => format!("pactl set-sink-volume @DEFAULT_SINK@ {val}%"),
            "media_play_pause" => "playerctl play-pause".to_string(),
            "media_next" => "playerctl next".to_string(),
            "media_prev" => "playerctl previous".to_string(),
            _ => return Err("Unsupported system control".into()),
        };
        run_shell_command(&script, Some(5_000), cancel).await
    }
}

pub fn clipboard_read_sync() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let output = StdCommand::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
            ])
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| format!("Clipboard read failed: {e}"))?;
        if !output.status.success() {
            return Err("Clipboard okunamadı".to_string());
        }
        return Ok(truncate_chars(
            &String::from_utf8_lossy(&output.stdout),
            4000,
        ));
    }
    #[cfg(target_os = "macos")]
    {
        let output = StdCommand::new("pbpaste")
            .output()
            .map_err(|e| format!("pbpaste failed: {e}"))?;
        return Ok(truncate_chars(
            &String::from_utf8_lossy(&output.stdout),
            4000,
        ));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for (bin, args) in [
            ("wl-paste", &["-n"][..]),
            ("xclip", &["-o", "-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--output"][..]),
        ] {
            if let Ok(output) = StdCommand::new(bin).args(args).output() {
                if output.status.success() {
                    return Ok(truncate_chars(
                        &String::from_utf8_lossy(&output.stdout),
                        4000,
                    ));
                }
            }
        }
        Err("Clipboard tool unavailable on Linux".to_string())
    }
}

pub fn clipboard_write_sync(text: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut child = StdCommand::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; $t = [Console]::In.ReadToEnd(); Set-Clipboard -Value $t",
            ])
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Clipboard write failed: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let status = child
            .wait()
            .map_err(|e| format!("Clipboard wait failed: {e}"))?;
        if status.success() {
            return Ok(());
        } else {
            return Err("Pano yazılamadı".to_string());
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mut child = StdCommand::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("pbcopy failed: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let status = child
            .wait()
            .map_err(|e| format!("pbcopy wait failed: {e}"))?;
        if status.success() {
            return Ok(());
        } else {
            return Err("pbcopy returned non-zero status".to_string());
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for (bin, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-selection", "clipboard"][..]),
            ("xsel", &["--clipboard", "--input"][..]),
        ] {
            if let Ok(mut child) = StdCommand::new(bin)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return Ok(());
                }
            }
        }
        let _ = StdCommand::new("true").status();
        Err("Clipboard write tool unavailable on Linux".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_run_shell_command_executes_and_caps_output() {
        let cancel = CancellationToken::new();
        #[cfg(target_os = "windows")]
        let cmd = "Write-Output 'hello_opendive'; 1..600 | ForEach-Object { 'abcdef0123' }";
        #[cfg(not(target_os = "windows"))]
        let cmd = "printf 'hello_opendive\\n'; python3 -c 'print(\"x\" * 5000)' 2>/dev/null || printf '%05000d' 0";

        let out = run_shell_command(cmd, Some(5_000), &cancel).await.unwrap();
        assert!(out.contains("hello_opendive"));
        assert!(out.contains("[output truncated]"));
        assert!(out.chars().count() < 4100);
    }

    #[tokio::test]
    async fn test_run_shell_command_respects_timeout() {
        let cancel = CancellationToken::new();
        #[cfg(target_os = "windows")]
        let cmd = "Start-Sleep -Seconds 5";
        #[cfg(not(target_os = "windows"))]
        let cmd = "sleep 5";

        let err = run_shell_command(cmd, Some(1_000), &cancel)
            .await
            .unwrap_err();
        assert!(err.contains("timed out"));
    }

    #[tokio::test]
    async fn nonzero_exit_is_not_success() {
        let err = run_shell_command("exit 7", None, &CancellationToken::new())
            .await
            .unwrap_err();
        assert!(err.contains("exit 7"));
    }
    #[tokio::test]
    async fn test_system_query_read_file() {
        let cancel = CancellationToken::new();
        let path = std::env::temp_dir().join("opendive_test_read_file.txt");
        std::fs::write(&path, "Merhaba OpenDive Denetim").unwrap();

        let content = run_system_query("read_file", path.to_str(), &cancel)
            .await
            .unwrap();
        assert_eq!(content, "Merhaba OpenDive Denetim");

        let _ = std::fs::remove_file(&path);
    }
}

use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APP_BYTES: &[u8] = include_bytes!("../../clock-rust/target/release/NeonClock.exe");
const TODO_BYTES: &[u8] = include_bytes!("../../待办.txt");

fn join(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

fn env_path(name: &str) -> Result<PathBuf, String> {
    env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| format!("missing environment variable {name}"))
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("payload");
    let tmp = if env::var_os("NEONCLOCK_INSTALL_DIR").is_some() {
        path.with_extension("tmp")
    } else {
        env::temp_dir().join(format!("neonclock-{name}.tmp"))
    };
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            "Copy-Item -LiteralPath $env:NEON_TMP -Destination $env:NEON_OUT -Force",
        ])
        .env("NEON_TMP", &tmp)
        .env("NEON_OUT", path)
        .creation_flags(0x08000000)
        .status()
        .map_err(|e| format!("copy payload: {e}"))?;
    let _ = fs::remove_file(&tmp);
    if status.success() {
        Ok(())
    } else {
        Err(format!("copy payload exited with {status}"))
    }
}

fn powershell(script: &str) -> Result<(), String> {
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(0x08000000)
        .status()
        .map_err(|e| format!("start powershell: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("powershell exited with {status}"))
    }
}

fn install(silent: bool) -> Result<(), String> {
    let local_app = env_path("LOCALAPPDATA")?;
    let test_mode = env::var_os("NEONCLOCK_INSTALL_DIR").is_some();
    let dir = env::var_os("NEONCLOCK_INSTALL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| join(&local_app, "NeonClock"));
    fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;

    let app = join(&dir, "NeonClock.exe");
    let todo = join(&dir, "待办.txt");
    let uninstall = join(&dir, "Uninstall.bat");

    write_bytes(&app, APP_BYTES)?;
    if !todo.exists() {
        write_bytes(&todo, TODO_BYTES)?;
    }
    fs::write(
        &uninstall,
        "@echo off\r\nping 127.0.0.1 -n 2 >nul\r\nrmdir /s /q \"%~dp0\"\r\n",
    )
    .map_err(|e| format!("write uninstall script: {e}"))?;

    let script = r#"
$ErrorActionPreference = 'Stop'
$app = $env:NEON_APP
$dir = $env:NEON_DIR
$desktop = [Environment]::GetFolderPath('Desktop')
$programs = [Environment]::GetFolderPath('Programs')
$ws = New-Object -ComObject WScript.Shell
foreach ($base in @($desktop, $programs)) {
  $lnk = $ws.CreateShortcut((Join-Path $base 'NeonClock.lnk'))
  $lnk.TargetPath = $app
  $lnk.WorkingDirectory = $dir
  $lnk.IconLocation = "$app,0"
  $lnk.Description = '北京时间霓虹指针时钟'
  $lnk.Save()
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NeonClock'
New-Item -Force $key | Out-Null
Set-ItemProperty $key DisplayName 'NeonClock 北京时间时钟'
Set-ItemProperty $key DisplayVersion '1.1.0'
Set-ItemProperty $key Publisher 'xufei4393-cyber'
Set-ItemProperty $key InstallLocation $dir
Set-ItemProperty $key DisplayIcon $app
Set-ItemProperty $key UninstallString ('"' + (Join-Path $dir 'Uninstall.bat') + '"')
"#;

    if !test_mode {
        Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("NEON_APP", &app)
            .env("NEON_DIR", &dir)
            .creation_flags(0x08000000)
            .status()
            .map_err(|e| format!("start shortcut powershell: {e}"))?
            .success()
            .then_some(())
            .ok_or_else(|| "shortcut/registry setup failed".to_string())?;
    }

    Command::new(&app)
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("launch clock: {e}"))?;

    if !silent {
        powershell(
            "Add-Type -AssemblyName PresentationFramework; [System.Windows.MessageBox]::Show('NeonClock v1.1 安装完成，已在桌面和开始菜单创建快捷方式。','安装完成') | Out-Null",
        )?;
    }
    Ok(())
}

fn uninstall() -> Result<(), String> {
    let local_app = env_path("LOCALAPPDATA")?;
    let dir = join(&local_app, "NeonClock");
    let bat = join(&dir, "Uninstall.bat");
    powershell(
        r#"$ErrorActionPreference='Stop'; Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NeonClock' -ErrorAction SilentlyContinue; Remove-Item ([Environment]::GetFolderPath('Desktop')+'\NeonClock.lnk') -ErrorAction SilentlyContinue; Remove-Item ([Environment]::GetFolderPath('Programs')+'\NeonClock.lnk') -ErrorAction SilentlyContinue"#,
    )?;
    if bat.exists() {
        Command::new("cmd.exe")
            .args(["/c", "start", "", "/b", bat.to_str().ok_or("non-UTF8 uninstall path")?])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| format!("start uninstall: {e}"))?;
    } else {
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let silent = args.iter().any(|a| a == "--silent");
    let result = if args.iter().any(|a| a == "--uninstall") {
        uninstall()
    } else {
        install(silent)
    };
    if let Err(e) = result {
        let log = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("rust-install-debug.log")))
            .unwrap_or_else(|| env::temp_dir().join("rust-install-debug.log"));
        let _ = fs::write(&log, format!("{e}\n"));
        if !silent {
            let _ = powershell(&format!(
                "Add-Type -AssemblyName PresentationFramework; [System.Windows.MessageBox]::Show('安装失败：{e}','NeonClock Rust 安装程序') | Out-Null"
            ));
        }
        std::process::exit(1);
    }
}

//! `myapigw service` —— 把 Broker 交给 launchd 托管。
//!
//! macOS 的 launchd 就是系统的 supervisor：开机自启、崩溃重启、日志归档，
//! 都是它本来就在做的事。**所以「托管」在 Mac 上不需要引入别的东西** ——
//! 一份 plist 加上 `launchctl` 的几个调用。
//!
//! 桌面端（Tauri）和脚本用同一段代码，所以「托盘里能做的」和
//! 「命令行能做的」永远是同一件事。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

/// 这个模块出的错。
#[derive(Debug, Error)]
pub enum ServiceError {
    /// launchctl 说了什么。
    #[error("{0}")]
    Launchctl(String),
    /// 别的。
    #[error("{0}")]
    Other(String),
    /// 磁盘上的事。
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

type Result<T> = std::result::Result<T, ServiceError>;

/// 服务在 launchd 里的名字。和桌面端的 bundle identifier 一致。
pub const LABEL: &str = "org.x-net.myapigw";

/// 服务在磁盘上的位置。
#[derive(Debug, Clone)]
pub struct Paths {
    /// 用户的 LaunchAgents 目录里的 plist。
    pub plist: PathBuf,
    /// 日志目录。
    pub log_dir: PathBuf,
    /// 标准输出日志。
    pub out_log: PathBuf,
    /// 标准错误日志。
    pub err_log: PathBuf,
}

impl Paths {
    /// 用户自己家的那些位置。
    pub fn for_user() -> Result<Self> {
        let home = std::env::var("HOME")
            .map_err(|_| ServiceError::Other("HOME 没有设置".to_string()))?;
        let home = PathBuf::from(home);
        let log_dir = home.join("Library/Logs/MyAPIGW");
        let out_log = log_dir.join("broker.out.log");
        let err_log = log_dir.join("broker.err.log");
        Ok(Self {
            plist: home
                .join("Library/LaunchAgents")
                .join(format!("{LABEL}.plist")),
            log_dir,
            out_log,
            err_log,
        })
    }
}

/// 服务现在是什么样。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// 没装。
    NotInstalled,
    /// 装了，但没在跑。
    Stopped,
    /// 在跑。
    Running,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::NotInstalled => "未安装",
            State::Stopped => "已停止",
            State::Running => "运行中",
        }
    }
}

/// 一次 `launchctl` 的结果。
#[derive(Debug)]
pub struct Status {
    pub state: State,
    pub pid: Option<u32>,
    /// 用户手动关掉了它（`launchctl disable`）。开机不会自己起来。
    pub disabled: bool,
    pub paths: Paths,
    pub port: u16,
}

/// 服务在磁盘上的位置和状态。
pub fn status(paths: &Paths, port: u16) -> Result<Status> {
    if !paths.plist.exists() {
        return Ok(Status {
            state: State::NotInstalled,
            pid: None,
            disabled: false,
            paths: paths.clone(),
            port,
        });
    }

    // `launchctl print gui/<uid>/<label>`：成功就是在的，里面有
    // `state = running` 和 `pid = N`；失败就是没加载。
    //
    // （不用 `launchctl list <label>` —— macOS 14 上它给的是一整个字典，
    // 不是老版本那张三列的表。）
    let (ok, output) = launchctl(&["print", &target()])?;
    if !ok {
        // 装了但没加载 —— 停着，但下次登录会自己起来。
        return Ok(Status {
            state: State::Stopped,
            pid: None,
            disabled: disabled(),
            paths: paths.clone(),
            port,
        });
    }
    let pid = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("pid = "))
        .and_then(|value| value.trim().parse::<u32>().ok());
    let running = output.lines().any(|line| line.trim() == "state = running");

    Ok(Status {
        state: if ok && running && pid.is_some() {
            State::Running
        } else {
            State::Stopped
        },
        pid,
        disabled: disabled(),
        paths: paths.clone(),
        port,
    })
}

/// 用户是不是手动把这个服务关掉了。
fn disabled() -> bool {
    let (ok, output) = launchctl(&["print-disabled", &domain()]).unwrap_or((false, String::new()));
    // print-disabled 给的是 `"label" => disabled`。
    ok && output
        .lines()
        .any(|line| line.contains(LABEL) && line.contains("disabled"))
}

/// 装上：写 plist，然后交给 launchd。
///
/// `binary` 是 Broker 的可执行文件，**必须显式给**：CLI 调的时候是自己，
/// 桌面端调的时候是捆绑在 App 里的 sidecar —— 在这里拿 `current_exe` 猜，
/// 会把桌面端的 GUI 二进制装进 launchd。
pub fn install(paths: &Paths, binary: &Path, port: u16) -> Result<()> {
    fs::create_dir_all(&paths.log_dir)?;
    if let Some(parent) = paths.plist.parent() {
        fs::create_dir_all(parent)?;
    }

    let plist = plist(binary, paths, port);
    fs::write(&paths.plist, plist)?;

    // 先解除「不许跑」—— 被 disable 过的服务是 bootstrap 不进去的。
    let _ = launchctl(&["enable", &target()])?;
    // 已经装过的话，先卸掉再装 —— launchd 不会覆盖一个已经在跑的服务。
    let _ = launchctl(&["bootout", &target()])?;
    let (ok, output) = launchctl(&["bootstrap", &domain(), paths.plist.to_str().unwrap_or_default()])?;
    if !ok {
        return Err(ServiceError::Launchctl(format!(
            "launchctl bootstrap 失败：{output}"
        )));
    }
    Ok(())
}

/// 卸掉：从 launchd 里拿出来，plist 也删。
pub fn uninstall(paths: &Paths) -> Result<()> {
    let _ = launchctl(&["bootout", &target()])?;
    if paths.plist.exists() {
        fs::remove_file(&paths.plist)?;
    }
    Ok(())
}

/// 启动。
pub fn start(paths: &Paths) -> Result<()> {
    // 先解除「不许跑」—— disable 是会被 launchd 记住的。
    let _ = launchctl(&["enable", &target()])?;

    // 没加载就装上，载了就kickstart。
    let (loaded, _) = launchctl(&["print", &target()])?;
    let (ok, output) = if loaded {
        launchctl(&["kickstart", &target()])?
    } else {
        launchctl(&[
            "bootstrap",
            &domain(),
            paths.plist.to_str().unwrap_or_default(),
        ])?
    };
    if !ok {
        return Err(ServiceError::Launchctl(format!("启动失败：{output}")));
    }
    Ok(())
}

/// 停掉。
///
/// `KeepAlive` 意味着进程一死 launchd 就把它拉回来 —— 所以**光 kill 停不住**，
/// 用户会看着它自己又活过来。要停就得 **bootout**（把它从 launchd 里拿出来）。
///
/// plist 还在磁盘上，所以下次登录它还会自己起来 —— 这正是「暂停」的意思。
/// 要「永远别自己起来」用 `disable`（见 [`disable`]）。
pub fn stop(_paths: &Paths) -> Result<()> {
    // 本来就没加载 —— 没什么可停的。
    let (loaded, _) = launchctl(&["print", &target()])?;
    if !loaded {
        return Ok(());
    }
    let _ = launchctl(&["kill", "TERM", &target()])?;
    let (ok, output) = launchctl(&["bootout", &target()])?;
    if !ok {
        return Err(ServiceError::Launchctl(format!("停止失败：{output}")));
    }
    Ok(())
}

/// 永远别自己起来（记住这个决定，跨重启）。
pub fn disable(_paths: &Paths) -> Result<()> {
    let (ok, output) = launchctl(&["disable", &target()])?;
    if !ok {
        return Err(ServiceError::Launchctl(format!("失败：{output}")));
    }
    Ok(())
}

/// 允许它自己起来。
pub fn enable(_paths: &Paths) -> Result<()> {
    let (ok, output) = launchctl(&["enable", &target()])?;
    if !ok {
        return Err(ServiceError::Launchctl(format!("失败：{output}")));
    }
    Ok(())
}

/// 重启。
pub fn restart(_paths: &Paths) -> Result<()> {
    let (ok, output) = launchctl(&["kickstart", "-k", &target()])?;
    if !ok {
        return Err(ServiceError::Launchctl(format!("重启失败：{output}")));
    }
    Ok(())
}

/// 日志的最后几行。
pub fn logs(paths: &Paths, lines: usize) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for path in [&paths.err_log, &paths.out_log] {
        if !path.exists() {
            continue;
        }
        let text = fs::read_to_string(path).unwrap_or_default();
        let mut tail: Vec<&str> = text.lines().collect();
        let start = tail.len().saturating_sub(lines);
        tail.drain(..start);
        out.push(format!("—— {} ——", path.display()));
        out.extend(tail.into_iter().map(str::to_string));
    }
    Ok(out)
}

/// 当前用户的图形会话的 uid。
fn uid() -> String {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "0".to_string())
}

/// **域**目标：`gui/501`。
///
/// `bootstrap` 和 `bootout` 要的是这个 —— 它说的是"哪个域"，不是"哪个服务"。
fn domain() -> String {
    format!("gui/{}", uid())
}

/// **服务**目标：`gui/501/org.x-net.myapigw`。
///
/// `kickstart`、`kill`、`print` 要的是这个。
fn target() -> String {
    format!("gui/{}/{LABEL}", uid())
}

/// 跑一次 launchctl。
fn launchctl(args: &[&str]) -> Result<(bool, String)> {
    let output = Command::new("launchctl")
        .args(args)
        .output()
        .map_err(|e| ServiceError::Other(format!("跑 launchctl {}：{e}", args.join(" "))))?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.success(), text.trim().to_string()))
}

/// 那份 plist。
///
/// `RunAtLoad` 开机自启，`KeepAlive` 崩了自己回来，日志落在
/// `~/Library/Logs/MyAPIGW/`。`LimitLoadToSessionType = Aqua`
/// 是说它只在有图形界面的会话里跑 —— 后台登录（ssh）不该把它也拉起来。
fn plist(binary: &Path, paths: &Paths, port: u16) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{label}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{binary}</string>
    <string>up</string>
    <string>--port</string>
    <string>{port}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>LimitLoadToSessionType</key>
  <string>Aqua</string>
  <key>StandardOutPath</key>
  <string>{out_log}</string>
  <key>StandardErrorPath</key>
  <string>{err_log}</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>RUST_LOG</key>
    <string>myapigw=info</string>
  </dict>
</dict>
</plist>
"#,
        label = LABEL,
        binary = binary.display(),
        port = port,
        out_log = paths.out_log.display(),
        err_log = paths.err_log.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plist_says_what_launchd_needs() {
        let paths = Paths {
            plist: PathBuf::from("/tmp/x.plist"),
            log_dir: PathBuf::from("/tmp/logs"),
            out_log: PathBuf::from("/tmp/logs/out.log"),
            err_log: PathBuf::from("/tmp/logs/err.log"),
        };
        let plist = plist(Path::new("/usr/local/bin/myapigw"), &paths, 8410);
        assert!(plist.contains("<key>RunAtLoad</key>"));
        assert!(plist.contains("<key>KeepAlive</key>"));
        assert!(plist.contains("<string>/usr/local/bin/myapigw</string>"));
        assert!(plist.contains("<string>8410</string>"));
        assert!(plist.contains("<string>Aqua</string>"));
    }
}

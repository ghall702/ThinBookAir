//! Turning a workspace profile into a running remote desktop client, and watching it.

use crate::config::{self, Protocol, Workspace};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

/// How to start a client.
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Written to the client's stdin and then closed (used to pass RDP credentials
    /// without exposing them on the command line).
    pub stdin: Option<String>,
}

fn split_extra(s: &str) -> Vec<String> {
    s.split_whitespace().map(|x| x.to_string()).collect()
}

pub fn launch_spec(ws: &Workspace, password: Option<&str>) -> LaunchSpec {
    let host = ws.host.trim();
    let port = ws.port_or_default();
    match ws.protocol {
        Protocol::Rdp => {
            // FreeRDP 3: every argument goes through stdin ("/args-from:stdin"),
            // one per line, so the password never appears in `ps`.
            let mut a: Vec<String> = vec![
                format!("/v:{host}:{port}"),
                "/dynamic-resolution".into(),
                format!("/scale-desktop:{}", ws.scale.clamp(100, 500)),
                "/gfx".into(),
                "/network:auto".into(),
                "/auto-reconnect".into(),
                "/auto-reconnect-max-retries:30".into(),
                "/cert:tofu".into(),
                format!("/title:{}", ws.name),
                "/log-level:WARN".into(),
            ];
            if !ws.username.is_empty() {
                a.push(format!("/u:{}", ws.username));
            }
            if !ws.domain.is_empty() {
                a.push(format!("/d:{}", ws.domain));
            }
            if let Some(p) = password {
                a.push(format!("/p:{p}"));
            }
            if ws.audio {
                a.push("/sound:sys:pulse".into());
            }
            if ws.microphone {
                a.push("/microphone:sys:pulse".into());
            }
            if ws.clipboard {
                a.push("/clipboard".into());
            }
            if ws.share_files {
                let dir = config::shared_dir();
                let _ = std::fs::create_dir_all(&dir);
                a.push(format!("/drive:Shared,{}", dir.display()));
            }
            if ws.multimon {
                a.push("/multimon".into());
            }
            a.extend(split_extra(&ws.extra_args));
            LaunchSpec {
                program: "sdl-freerdp".into(),
                args: vec!["/args-from:stdin".into()],
                env: vec![],
                stdin: Some(a.join("\n") + "\n"),
            }
        }
        Protocol::Vnc => {
            // TigerVNC reads credentials from VNC_USERNAME / VNC_PASSWORD.
            let mut env = vec![];
            if !ws.username.is_empty() {
                env.push(("VNC_USERNAME".to_string(), ws.username.clone()));
            }
            if let Some(p) = password {
                env.push(("VNC_PASSWORD".to_string(), p.to_string()));
            }
            let mut args = vec![
                format!("{host}::{port}"),
                "-AcceptClipboard=1".into(),
                format!("-SendClipboard={}", if ws.clipboard { 1 } else { 0 }),
                "-RemoteResize=1".into(),
                "-FullScreen=1".into(),
                "-FullscreenSystemKeys=1".into(),
            ];
            args.extend(split_extra(&ws.extra_args));
            LaunchSpec {
                program: "vncviewer".into(),
                args,
                env,
                stdin: None,
            }
        }
        Protocol::Rustdesk => {
            let mut args = vec!["--connect".into(), host.to_string()];
            args.extend(split_extra(&ws.extra_args));
            LaunchSpec {
                program: "rustdesk".into(),
                args,
                env: vec![],
                stdin: None,
            }
        }
        Protocol::Moonlight => {
            let mut args = vec![
                "stream".into(),
                host.to_string(),
                if ws.app.is_empty() { "Desktop".into() } else { ws.app.clone() },
                "--display-mode".into(),
                "fullscreen".into(),
            ];
            if ws.scale >= 200 {
                args.extend(["--resolution".into(), "2560x1600".into()]);
            }
            args.extend(split_extra(&ws.extra_args));
            LaunchSpec {
                program: "moonlight".into(),
                args,
                env: vec![],
                stdin: None,
            }
        }
        Protocol::Ssh => {
            let target = if ws.username.is_empty() {
                host.to_string()
            } else {
                format!("{}@{}", ws.username, host)
            };
            let mut args = vec![
                "--app-id=thinbook-session".into(),
                format!("--title={}", ws.name),
                "ssh".into(),
                "-p".into(),
                port.to_string(),
                "-o".into(),
                "ServerAliveInterval=15".into(),
            ];
            args.extend(split_extra(&ws.extra_args));
            args.push(target);
            if ws.persistent {
                args.extend([
                    "-t".into(),
                    "tmux new -A -s thinbook || exec $SHELL -l".into(),
                ]);
            }
            LaunchSpec {
                program: "foot".into(),
                args,
                env: vec![],
                stdin: None,
            }
        }
    }
}

pub struct Exit {
    pub success: bool,
    pub code: Option<i32>,
    pub last_lines: Vec<String>,
    pub seconds: u64,
}

/// Start the client and block until it exits (run this on a worker thread).
/// `on_pid` is called as soon as the process exists so it can be stopped later.
pub fn run_blocking(spec: LaunchSpec, on_pid: impl FnOnce(u32)) -> Result<Exit, String> {
    let started = std::time::Instant::now();
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(if spec.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{} is not installed", spec.program)
        } else {
            format!("{}: {e}", spec.program)
        }
    })?;
    on_pid(child.id());
    if let (Some(text), Some(mut stdin)) = (spec.stdin, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
    }
    let mut last: Vec<String> = Vec::new();
    if let Some(err) = child.stderr.take() {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            let l = line.trim().to_string();
            if l.is_empty() {
                continue;
            }
            last.push(l);
            if last.len() > 6 {
                last.remove(0);
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok(Exit {
        success: status.success(),
        code: status.code(),
        last_lines: last,
        seconds: started.elapsed().as_secs(),
    })
}

pub fn stop(pid: u32) {
    crate::sys::spawn("kill", &["-TERM", &pid.to_string()]);
}

/// Turn a client's last log lines into a short human message.
pub fn friendly_error(ws: &Workspace, exit: &Exit) -> String {
    let joined = exit.last_lines.join(" ").to_lowercase();
    let what = if joined.contains("logon_failure")
        || joined.contains("authentication failure")
        || joined.contains("auth")
            && (joined.contains("fail") || joined.contains("denied"))
    {
        "the username or password was rejected".to_string()
    } else if joined.contains("certificate") {
        "its security certificate has changed — check it's the right computer".to_string()
    } else if joined.contains("connection refused") || joined.contains("errconnect_connect_failed") {
        "nothing is answering on that address".to_string()
    } else if joined.contains("timed out") || joined.contains("timeout") {
        "the connection timed out".to_string()
    } else if joined.contains("dns") || joined.contains("name or service not known") {
        "the address could not be found".to_string()
    } else if let Some(l) = exit.last_lines.last() {
        l.chars().take(140).collect()
    } else {
        format!("the client stopped (code {})", exit.code.unwrap_or(-1))
    };
    format!("Couldn't connect to {}: {what}", ws.name)
}

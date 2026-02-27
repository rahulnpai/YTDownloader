use anyhow::{bail, Result};
use colored::Colorize;
use std::path::Path;
use std::process::Command;

#[allow(dead_code)]

/// Sanitize a filename: strip forbidden chars, truncate to 200 chars.
pub fn sanitize(name: &str) -> String {
    let s = sanitize_filename::sanitize(name);
    let s = s.trim().to_string();
    if s.len() > 200 {
        s[..200].to_string()
    } else {
        s
    }
}

/// Ensure yt-dlp is available on PATH.
pub fn check_ytdlp(path: &str) -> Result<()> {
    let out = Command::new(path)
        .arg("--version")
        .output();

    match out {
        Ok(o) if o.status.success() => {
            let ver = String::from_utf8_lossy(&o.stdout).trim().to_string();
            println!("{} yt-dlp {}", "found".green().bold(), ver.cyan());
            Ok(())
        }
        _ => bail!(
            "yt-dlp not found. Install with:\n  pip install -U yt-dlp\nor\n  sudo curl -L https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp -o /usr/local/bin/yt-dlp && sudo chmod +x /usr/local/bin/yt-dlp"
        ),
    }
}

/// Ensure ffmpeg is available on PATH.
pub fn check_ffmpeg(path: &str) -> Result<()> {
    let out = Command::new(path)
        .arg("-version")
        .output();

    match out {
        Ok(o) if o.status.success() => {
            let first = String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            println!("{} {}", "found".green().bold(), first.cyan());
            Ok(())
        }
        _ => bail!("ffmpeg not found. Install with:\n  sudo apt install ffmpeg"),
    }
}

/// Pretty-print a file size in human-readable form.
#[allow(dead_code)]
pub fn human_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    if bytes >= GIB {
        format!("{:.2} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.2} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.2} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Check that an output path's parent directory exists, creating it if needed.
#[allow(dead_code)]
pub fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub download_dir: PathBuf,
    pub concurrent_downloads: usize,
    pub ytdlp_path: String,
    pub ffmpeg_path: String,
}

impl Config {
    pub fn new() -> Result<Self> {
        let download_dir = Self::resolve_download_dir()?;
        std::fs::create_dir_all(&download_dir)
            .with_context(|| format!("Failed to create download directory: {:?}", download_dir))?;

        Ok(Config {
            download_dir,
            concurrent_downloads: num_cpus(),
            ytdlp_path: find_binary("yt-dlp"),
            ffmpeg_path: find_binary("ffmpeg"),
        })
    }

    fn resolve_download_dir() -> Result<PathBuf> {
        if let Some(home) = dirs::home_dir() {
            let dl = home.join("Downloads").join("media-dl");
            Ok(dl)
        } else {
            Ok(PathBuf::from("./downloads"))
        }
    }
}

fn num_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().min(8))
        .unwrap_or(4)
}

fn find_binary(name: &str) -> String {
    which::which(name)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| name.to_string())
}

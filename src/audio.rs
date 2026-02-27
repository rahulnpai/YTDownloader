use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;
use crate::downloader::{DownloadTask, Downloader, FormatSpec, Quality};

pub async fn download_audio(url: &str, config: &Config) -> Result<PathBuf> {
    println!(
        "{} {}",
        "Downloading audio (mp3):".cyan().bold(),
        url
    );

    let downloader = Downloader::new(config.clone());
    let task = DownloadTask {
        url: url.to_string(),
        output_dir: config.download_dir.clone(),
        format: FormatSpec::BestAudio,
        quality: Quality::Best,
        index: None,
    };

    let path = downloader.download(task).await?;
    println!("{} {:?}", "Saved to:".green().bold(), path);
    Ok(path)
}

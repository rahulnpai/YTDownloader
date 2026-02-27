use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

use crate::config::Config;
use crate::downloader::{DownloadTask, Downloader, FormatSpec, Quality};

pub async fn download_video(
    url: &str,
    quality: Quality,
    config: &Config,
) -> Result<PathBuf> {
    println!(
        "{} {} [quality: {:?}]",
        "Downloading video:".cyan().bold(),
        url,
        quality
    );

    let downloader = Downloader::new(config.clone());
    let task = DownloadTask {
        url: url.to_string(),
        output_dir: config.download_dir.clone(),
        format: FormatSpec::BestVideo,
        quality,
        index: None,
    };

    let path = downloader.download(task).await?;
    println!(
        "{} {:?}",
        "Saved to:".green().bold(),
        path
    );
    Ok(path)
}

use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use serde::Deserialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::Command;

use crate::config::Config;
use crate::downloader::{DownloadTask, Downloader, FormatSpec, Quality};

#[derive(Debug, Deserialize)]
struct PlaylistEntry {
    id: String,
    #[allow(dead_code)]
    title: String,
    url: Option<String>,
    webpage_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PlaylistInfo {
    #[allow(dead_code)]
    title: Option<String>,
    entries: Vec<PlaylistEntry>,
}

pub async fn download_playlist(
    url: &str,
    audio_only: bool,
    quality: Quality,
    config: &Config,
) -> Result<Vec<PathBuf>> {
    println!("{} {}", "Fetching playlist info:".cyan().bold(), url);

    let entries = fetch_playlist_entries(url, &config.ytdlp_path).await?;
    let total = entries.len();

    println!(
        "{} {} items",
        "Playlist contains".green().bold(),
        total
    );

    let multi = Arc::new(MultiProgress::new());

    let overall_pb = multi.add(ProgressBar::new(total as u64));
    overall_pb.set_style(
        ProgressStyle::with_template(
            "{spinner:.green} Overall [{bar:50.yellow/white}] {pos}/{len} done | {elapsed_precise}",
        )
        .unwrap()
        .progress_chars("=>-"),
    );

    // Split into chunks of concurrent_downloads
    let chunk_size = config.concurrent_downloads;
    let mut results: Vec<PathBuf> = Vec::with_capacity(total);
    let mut failed: Vec<(usize, String)> = Vec::new();

    for (chunk_idx, chunk) in entries.chunks(chunk_size).enumerate() {
        let mut handles = Vec::new();

        for (i, entry) in chunk.iter().enumerate() {
            let global_i = chunk_idx * chunk_size + i + 1;
            let entry_url = entry
                .webpage_url
                .clone()
                .or_else(|| entry.url.clone())
                .unwrap_or_else(|| {
                    format!("https://www.youtube.com/watch?v={}", entry.id)
                });

            let cfg = config.clone();
            let q = quality.clone();
            let fmt = if audio_only {
                FormatSpec::BestAudio
            } else {
                FormatSpec::BestVideo
            };

            let dl = Downloader::new(cfg.clone());
            // Use a sub-dir named after the playlist if possible
            let output_dir = cfg.download_dir.clone();

            let task = DownloadTask {
                url: entry_url.clone(),
                output_dir,
                format: fmt,
                quality: q,
                index: Some(global_i),
            };

            let handle = tokio::spawn(async move {
                (global_i, entry_url.clone(), dl.download(task).await)
            });
            handles.push(handle);
        }

        for handle in handles {
            match handle.await {
                Ok((_idx, _url, Ok(path))) => {
                    results.push(path);
                    overall_pb.inc(1);
                }
                Ok((idx, url, Err(e))) => {
                    eprintln!("{} [{}] {}: {}", "error".red().bold(), idx, url, e);
                    failed.push((idx, url));
                    overall_pb.inc(1);
                }
                Err(e) => {
                    eprintln!("{} task panicked: {}", "error".red().bold(), e);
                    overall_pb.inc(1);
                }
            }
        }
    }

    overall_pb.finish_with_message(format!(
        "{} {}/{} downloaded",
        "playlist done".green().bold(),
        results.len(),
        total
    ));

    if !failed.is_empty() {
        eprintln!("\n{} {} items failed:", "warning".yellow().bold(), failed.len());
        for (i, url) in &failed {
            eprintln!("  [{i}] {url}");
        }
    }

    Ok(results)
}

async fn fetch_playlist_entries(
    url: &str,
    ytdlp: &str,
) -> Result<Vec<PlaylistEntry>> {
    println!("{}", "  Fetching playlist metadata (this may take a moment)...".dimmed());

    let output = Command::new(ytdlp)
        .args([
            "--flat-playlist",
            "--print-json",
            "-i",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .context("Failed to run yt-dlp for playlist info")?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // yt-dlp with --flat-playlist --print-json outputs one JSON object per line
    let mut entries: Vec<PlaylistEntry> = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str::<PlaylistEntry>(line) {
            Ok(entry) => entries.push(entry),
            Err(_) => {
                // Try parsing as a full playlist JSON with entries array
                if let Ok(info) = serde_json::from_str::<PlaylistInfo>(line) {
                    entries.extend(info.entries);
                    break;
                }
            }
        }
    }

    if entries.is_empty() {
        anyhow::bail!("No entries found in playlist. Make sure the URL is a valid playlist.");
    }

    Ok(entries)
}

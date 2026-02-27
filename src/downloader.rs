use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::config::Config;

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub output_dir: PathBuf,
    pub format: FormatSpec,
    pub quality: Quality,
    pub index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormatSpec {
    BestVideo,
    BestAudio,
    #[allow(dead_code)]
    VideoQuality(u32),
    #[allow(dead_code)]
    Best,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Quality {
    P360,
    P720,
    P1080,
    Best,
}

impl Quality {
    pub fn ytdlp_format(&self, audio_only: bool) -> String {
        if audio_only {
            return "bestaudio/best".to_string();
        }
        match self {
            Quality::P360 => {
                "bestvideo[height<=360][ext=mp4]+bestaudio[ext=m4a]/best[height<=360][ext=mp4]/best[height<=360]".to_string()
            }
            Quality::P720 => {
                "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/best[height<=720][ext=mp4]/best[height<=720]".to_string()
            }
            Quality::P1080 => {
                "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/best[height<=1080][ext=mp4]/best[height<=1080]".to_string()
            }
            Quality::Best => {
                "bestvideo[ext=mp4]+bestaudio[ext=m4a]/bestvideo+bestaudio/best".to_string()
            }
        }
    }
}

pub struct Downloader {
    pub config: Arc<Config>,
    pub multi: Arc<MultiProgress>,
}

impl Downloader {
    pub fn new(config: Config) -> Self {
        Downloader {
            config: Arc::new(config),
            multi: Arc::new(MultiProgress::new()),
        }
    }

    pub async fn download(&self, task: DownloadTask) -> Result<PathBuf> {
        let audio_only = matches!(task.format, FormatSpec::BestAudio);
        let format_str = task.quality.ytdlp_format(audio_only);

        let pb = self.multi.add(ProgressBar::new(100));
        pb.set_style(
            ProgressStyle::with_template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {percent}% | {msg}",
            )
            .unwrap()
            .progress_chars("=>-"),
        );

        let label = if let Some(i) = task.index {
            format!("[{i}] {}", &task.url[..task.url.len().min(50)])
        } else {
            task.url[..task.url.len().min(60)].to_string()
        };
        pb.set_message(label.clone());

        let output_template = if audio_only {
            task.output_dir.join("%(title)s.%(ext)s")
        } else {
            task.output_dir.join("%(title)s.%(ext)s")
        };

        let mut args: Vec<String> = vec![
            "--no-playlist".to_string(),
            "-f".to_string(),
            format_str,
            "--merge-output-format".to_string(),
            "mp4".to_string(),
            "-o".to_string(),
            output_template.to_string_lossy().to_string(),
            "--no-mtime".to_string(),
            "--newline".to_string(),
            "--progress".to_string(),
            "--ffmpeg-location".to_string(),
            self.config.ffmpeg_path.clone(),
        ];

        if audio_only {
            args.extend([
                "-x".to_string(),
                "--audio-format".to_string(),
                "mp3".to_string(),
                "--audio-quality".to_string(),
                "0".to_string(),
            ]);
        }

        // Resume support
        args.push("--continue".to_string());

        args.push(task.url.clone());

        let mut child = Command::new(&self.config.ytdlp_path)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Failed to spawn yt-dlp for: {}", task.url))?;

        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();

        let pb_clone = pb.clone();
        let stdout_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            let mut last_file: Option<String> = None;
            while let Ok(Some(line)) = reader.next_line().await {
                if let Some(pct) = parse_progress(&line) {
                    pb_clone.set_position(pct);
                }
                if line.contains("[download] Destination:") {
                    let fname = line
                        .split("Destination:")
                        .nth(1)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    last_file = Some(fname.clone());
                    pb_clone.set_message(
                        std::path::Path::new(&fname)
                            .file_name()
                            .map(|f| f.to_string_lossy().to_string())
                            .unwrap_or(fname),
                    );
                }
                // Capture the final merged/extracted output path
                if line.contains("[Merger] Merging formats into") {
                    if let Some(path) = extract_quoted(&line) {
                        last_file = Some(path);
                    }
                    pb_clone.set_message(format!("{}", "merging...".yellow()));
                }
                if line.contains("[ExtractAudio] Destination:") {
                    let fname = line
                        .split("Destination:")
                        .nth(1)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    last_file = Some(fname);
                    pb_clone.set_message(format!("{}", "extracting audio...".yellow()));
                }
            }
            last_file
        });

        let pb_err = pb.clone();
        let stderr_task = tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            let mut errors = Vec::new();
            while let Ok(Some(line)) = reader.next_line().await {
                if line.contains("ERROR") || line.contains("error") {
                    pb_err.set_message(format!("{}", line.red()));
                    errors.push(line);
                }
            }
            errors
        });

        let status = child.wait().await.context("yt-dlp process failed")?;
        let last_file = stdout_task.await.unwrap_or(None);
        let errors = stderr_task.await.unwrap_or_default();

        pb.finish_with_message(if status.success() {
            format!("{} {}", "done".green().bold(), label)
        } else {
            format!("{} {}", "failed".red().bold(), label)
        });

        if !status.success() {
            let err_msg = errors.join("\n");
            anyhow::bail!("yt-dlp failed for {}: {}", task.url, err_msg);
        }

        if let Some(f) = last_file {
            return Ok(PathBuf::from(f));
        }

        Ok(task.output_dir.clone())
    }
}

fn extract_quoted(line: &str) -> Option<String> {
    let start = line.find('"')? + 1;
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

fn parse_progress(line: &str) -> Option<u64> {
    // yt-dlp outputs lines like: [download]  45.3% of ...
    if !line.contains("[download]") {
        return None;
    }
    let trimmed = line.trim();
    let pct_part = trimmed
        .split_whitespace()
        .find(|s| s.ends_with('%'))?;
    let pct_str = pct_part.trim_end_matches('%');
    let pct: f64 = pct_str.parse().ok()?;
    Some(pct.round() as u64)
}

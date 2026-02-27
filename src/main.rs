mod audio;
mod config;
mod downloader;
mod playlist;
mod utils;
mod video;

use anyhow::Result;
use clap::{Parser, ArgGroup};
use colored::Colorize;
use downloader::Quality;

use crate::config::Config;

#[derive(Parser, Debug)]
#[command(
    name = "media-dl",
    version,
    about = "High-performance YouTube/media downloader",
    long_about = None,
)]
#[command(group(
    ArgGroup::new("mode")
        .args(["audio", "video", "playlist", "best"])
        .multiple(false)
))]
struct Cli {
    /// URL to download (video, audio, or playlist)
    url: String,

    /// Download audio as mp3
    #[arg(short, long)]
    audio: bool,

    /// Download video (default)
    #[arg(long)]
    video: bool,

    /// Download entire playlist
    #[arg(short, long)]
    playlist: bool,

    /// Download best available quality (overrides --quality)
    #[arg(long)]
    best: bool,

    /// Quality: 360, 720, 1080 (default: best)
    #[arg(short, long, value_name = "HEIGHT")]
    quality: Option<u32>,

    /// Number of concurrent downloads (playlist only, default: cpu count)
    #[arg(short = 'j', long, value_name = "N")]
    jobs: Option<usize>,

    /// Custom output directory (default: ~/Downloads/media-dl)
    #[arg(short, long, value_name = "DIR")]
    output: Option<String>,
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("{} {}", "error:".red().bold(), e);
        // Print chain of causes
        let mut source = e.source();
        while let Some(cause) = source {
            eprintln!("  {} {}", "caused by:".yellow(), cause);
            source = cause.source();
        }
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();

    print_banner();

    let mut config = Config::new()?;

    // Override output dir if specified
    if let Some(dir) = &cli.output {
        config.download_dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&config.download_dir)?;
    }

    // Override concurrency if specified
    if let Some(jobs) = cli.jobs {
        config.concurrent_downloads = jobs.max(1);
    }

    // Check dependencies
    println!("{}", "Checking dependencies...".dimmed());
    utils::check_ytdlp(&config.ytdlp_path)?;
    utils::check_ffmpeg(&config.ffmpeg_path)?;
    println!();

    println!(
        "{} {}",
        "Output directory:".dimmed(),
        config.download_dir.display().to_string().cyan()
    );
    println!();

    let quality = resolve_quality(&cli);

    if cli.playlist {
        let paths = playlist::download_playlist(
            &cli.url,
            cli.audio,
            quality,
            &config,
        )
        .await?;

        println!(
            "\n{} {} files in {}",
            "Done!".green().bold(),
            paths.len(),
            config.download_dir.display()
        );
    } else if cli.audio {
        audio::download_audio(&cli.url, &config).await?;
    } else {
        // Default: video download
        video::download_video(&cli.url, quality, &config).await?;
    }

    Ok(())
}

fn resolve_quality(cli: &Cli) -> Quality {
    if cli.best {
        return Quality::Best;
    }
    match cli.quality {
        Some(360) => Quality::P360,
        Some(720) => Quality::P720,
        Some(1080) => Quality::P1080,
        _ => Quality::Best,
    }
}

fn print_banner() {
    println!(
        "{}",
        r#"
  ███╗   ███╗███████╗██████╗ ██╗ █████╗       ██████╗ ██╗
  ████╗ ████║██╔════╝██╔══██╗██║██╔══██╗      ██╔══██╗██║
  ██╔████╔██║█████╗  ██║  ██║██║███████║█████╗██║  ██║██║
  ██║╚██╔╝██║██╔══╝  ██║  ██║██║██╔══██║╚════╝██║  ██║██║
  ██║ ╚═╝ ██║███████╗██████╔╝██║██║  ██║      ██████╔╝███████╗
  ╚═╝     ╚═╝╚══════╝╚═════╝ ╚═╝╚═╝  ╚═╝      ╚═════╝ ╚══════╝
"#
        .cyan()
    );
}

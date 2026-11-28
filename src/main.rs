mod audio_gen;
mod history_manager;
mod text_gen;

use anyhow::Result;
use clap::Parser;
use crossterm::terminal;
use history_manager::History;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use rodio::Source;
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;

struct RawGuard;
impl RawGuard {
    fn new() -> Result<Self> {
        terminal::enable_raw_mode()?;
        Ok(RawGuard)
    }
}
impl Drop for RawGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}

#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    #[arg(short, long, value_enum, default_value_t = audio_gen::Character::Nature, help = "Select the style for commentary generation")]
    persona: audio_gen::Character,
    #[arg(long, help = "Disable background music")]
    no_music: bool,
}

const NATURE_MUSIC: &[u8] = include_bytes!("music/nature.mp3");
const SPORTS_MUSIC: &[u8] = include_bytes!("music/sport.mp3");

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let mut stream = DeviceSinkBuilder::open_default_sink()?;
    stream.log_on_drop(false);
    let player = Player::connect_new(stream.mixer());

    let music_player = Player::connect_new(stream.mixer());

    if !args.no_music {
        let music = Decoder::try_from(Cursor::new(
            if args.persona == audio_gen::Character::Nature {
                NATURE_MUSIC
            } else {
                SPORTS_MUSIC
            },
        ))?;

        music_player.append(music.repeat_infinite());
        music_player.set_volume(if args.persona == audio_gen::Character::Nature {
            0.10
        } else {
            0.035
        });
        music_player.play();
    }

    let audio_generator = audio_gen::AudioGen::new(args.persona);
    let text_generator: text_gen::AIGen = text_gen::AIGen::new(args.persona);

    let (cols, rows) = terminal::size()?;
    let pair = native_pty_system().openpty(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })?;

    let mut child = pair
        .slave
        .spawn_command(CommandBuilder::new("powershell"))?;
    drop(pair.slave);

    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;

    let _raw_guard = RawGuard::new()?;

    let shutdown = Arc::new(AtomicBool::new(false));

    let history = Arc::new(Mutex::new(History::default()));
    let history_forin = Arc::clone(&history);

    let shutdown_input = Arc::clone(&shutdown);
    let input: tokio::task::JoinHandle<anyhow::Result<()>> = tokio::spawn(async move {
        let mut stdin = tokio::io::stdin();
        let mut buffer = [0u8; 4096];

        loop {
            if shutdown_input.load(Ordering::Relaxed) {
                break;
            }
            match stdin.read(&mut buffer).await {
                Ok(0) => break,
                Ok(n) => {
                    let data = &buffer[..n];
                    if let Ok(mut history) = history_forin.lock() {
                        for &byte in data {
                            history.capture_input(byte);
                        }
                    }

                    writer.write_all(data)?;
                    writer.flush()?;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    });

    let history_forout = Arc::clone(&history);
    let shutdown_output = Arc::clone(&shutdown);
    let output = std::thread::spawn(move || -> Result<()> {
        let mut stdout = io::stdout().lock();
        let mut buffer = [0u8; 4096];

        loop {
            if shutdown_output.load(Ordering::Relaxed) {
                break;
            }

            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let data = &buffer[..n];
                    stdout.write_all(data)?;
                    stdout.flush()?;

                    if let Ok(mut obs) = history_forout.lock() {
                        obs.process(data);
                    }
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    });

    let (generated_tx, mut generated_rx) = mpsc::channel::<String>(4);

    let audio_process = tokio::spawn(async move {
        while let Some(text) = generated_rx.recv().await {
            let Ok(audio_bytes) = audio_generator.generate(&text).await else {
                continue;
            };
            let Ok(audio) = Decoder::try_from(Cursor::new(audio_bytes)) else {
                continue;
            };
            player.append(audio);
        }
    });
    let history_reader = Arc::clone(&history);

    let monitor: tokio::task::JoinHandle<Result<()>> = tokio::spawn(async move {
        let mut last_sent: Option<history_manager::TerminalEvent> = None;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;

            let (last, snapshot) = {
                let Ok(history) = history_reader.lock() else {
                    continue;
                };

                (history.events.back().cloned(), history.snapshot())
            };
            let Some(last) = last else {
                continue;
            };
            if Some(&last) == last_sent.as_ref() {
                continue;
            }
            last_sent = Some(last.clone());

            // let _ = std::fs::OpenOptions::new()
            //     .create(true)
            //     .append(true)
            //     .open("history.log")
            //     .and_then(|mut file| writeln!(file, "{:#?}", last));

            let Ok(text) = text_generator
                .generate(&format!(
                    "Recent Terminal History:\n{}\n\nLast Command: {}\nOLast Output:\n{}",
                    snapshot, last.command, last.output
                ))
                .await
            else {
                continue;
            };

            if text.trim() == "SKIP" {
                continue;
            }

            if generated_tx.send(text).await.is_err() {
                continue;
            }
        }
    });

    let _status = tokio::task::spawn_blocking(move || child.wait()).await??;

    shutdown.store(true, Ordering::Relaxed);

    drop(music_player);

    monitor.abort();
    input.abort();
    audio_process.abort();
    let _ = monitor.await;
    let _ = audio_process.await;
    let _ = input.await;
    let _ = output.join();

    println!("Powershell process ended. Press any key to return to a normal shell.");

    Ok(())
}

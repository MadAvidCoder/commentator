mod audio_gen;
mod history_manager;
mod text_gen;

use anyhow::Result;
use crossterm::terminal;
use history_manager::History;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex},
    time::Duration,
};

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

#[tokio::main]
async fn main() -> Result<()> {
    let stream = DeviceSinkBuilder::open_default_sink()?;
    let player = Player::connect_new(stream.mixer());

    let audio_generator = audio_gen::AudioGen::new(audio_gen::Character::Nature);
    let text_generator: text_gen::AIGen = text_gen::AIGen::new(audio_gen::Character::Nature);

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

    let mut reader = pair.master.try_clone_reader()?;
    let mut writer = pair.master.take_writer()?;

    let _raw_guard = RawGuard::new()?;

    let history = Arc::new(Mutex::new(History::default()));
    let history_forin = Arc::clone(&history);

    let input = std::thread::spawn(move || -> Result<()> {
        let mut stdin = io::stdin().lock();
        let mut buffer = [0u8; 4096];
        let mut command = String::new();

        loop {
            match stdin.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let data = &buffer[..n];
                    for &byte in data {
                        match byte {
                            b'\r' | b'\n' => {
                                let cmd = command.trim().to_string();
                                command.clear();
                                if !cmd.is_empty()
                                    && let Ok(mut history) = history_forin.lock()
                                {
                                    history.start_command(cmd);
                                }
                            }
                            0x08 | 0x7f => {
                                command.pop();
                            }
                            0x03 => {
                                command.clear();
                            }
                            byte if byte.is_ascii() && !byte.is_ascii_control() => {
                                command.push(byte as char);
                            }
                            _ => {}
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
    let output = std::thread::spawn(move || -> Result<()> {
        let mut stdout = io::stdout().lock();
        let mut buffer = [0u8; 4096];

        loop {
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

    let history_reader = Arc::clone(&history);

    let monitor: tokio::task::JoinHandle<Result<()>> = tokio::spawn(async move {
        let mut last_sent: Option<history_manager::TerminalEvent> = None;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;

            let last = {
                let Ok(history) = history_reader.lock() else {
                    continue;
                };

                history.events.back().cloned()
            };
            let Some(last) = last else {
                continue;
            };
            if Some(&last) == last_sent.as_ref() {
                continue;
            }
            last_sent = Some(last.clone());

            let text = text_generator
                .generate(&format!(
                    "Command: {}\nOutput:\n{}",
                    last.command, last.output
                ))
                .await?;
            if text.trim() == "SKIP" {
                continue;
            }

            let audio_bytes: bytes::Bytes = audio_generator.generate(&text).await?;
            let audio = Decoder::try_from(Cursor::new(audio_bytes))?;
            player.append(audio);
        }
    });

    let child_exit_status = tokio::task::spawn_blocking(move || child.wait()).await?;

    input.join().unwrap()?;
    output.join().unwrap()?;
    monitor.abort();

    println!("\nExit Status: {:?}", child_exit_status);

    Ok(())
}

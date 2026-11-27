mod history_manager;

use anyhow::Result;
use crossterm::terminal;
use history_manager::History;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use reqwest::Client;
use rodio::{Decoder, DeviceSinkBuilder, Player};
use std::{
    io::{self, Cursor, Read, Write},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[tokio::main]
async fn main() -> Result<()> {
    let stream = DeviceSinkBuilder::open_default_sink()?;
    let player = Player::connect_new(stream.mixer());

    let client = Client::new();
    let response = client
        .post("http://localhost:8880/v1/audio/speech")
        .json(&serde_json::json!({
            "model": "kokoro",
            "input": "Hello, world! This is a test.",
            "voice": "af_bella(3)+af_jessica(1)",
            "response_format": "wav",
            "speed": 1.22,
        }))
        .send()
        .await?
        .error_for_status()?;
    let audio_bytes = response.bytes().await?;

    let audio = Decoder::try_from(Cursor::new(audio_bytes))?;
    player.append(audio);

    player.sleep_until_end();

    // let (cols, rows) = terminal::size()?;
    // let pair = native_pty_system().openpty(PtySize {
    //     rows,
    //     cols,
    //     pixel_width: 0,
    //     pixel_height: 0,
    // })?;

    // let mut child = pair
    //     .slave
    //     .spawn_command(CommandBuilder::new("powershell"))?;

    // let mut reader = pair.master.try_clone_reader()?;
    // let mut writer = pair.master.take_writer()?;
    // terminal::enable_raw_mode()?;

    // let history = Arc::new(Mutex::new(History::default()));

    // let input = std::thread::spawn(move || -> Result<()> {
    //     let mut stdin = io::stdin().lock();
    //     let mut buffer = [0u8; 4096];
    //     loop {
    //         match stdin.read(&mut buffer) {
    //             Ok(0) => break,
    //             Ok(n) => {
    //                 let data = &buffer[..n];
    //                 writer.write_all(data)?;
    //                 writer.flush()?;
    //             }
    //             Err(e) => return Err(e.into()),
    //         }
    //     }
    //     Ok(())
    // });

    // let history_forout = Arc::clone(&history);
    // let output = std::thread::spawn(move || -> Result<()> {
    //     let mut stdout = io::stdout().lock();
    //     let mut buffer = [0u8; 4096];

    //     loop {
    //         match reader.read(&mut buffer) {
    //             Ok(0) => break,
    //             Ok(n) => {
    //                 let data = &buffer[..n];
    //                 stdout.write_all(data)?;
    //                 stdout.flush()?;

    //                 if let Ok(mut obs) = history_forout.lock() {
    //                     obs.process(data);
    //                 }
    //             }
    //             Err(e) => return Err(e.into()),
    //         }
    //     }
    //     Ok(())
    // });

    // let history_reader = Arc::clone(&history);

    // let monitor = std::thread::spawn(move || {
    //     let mut last_reported = Instant::now();
    //     loop {
    //         std::thread::sleep(Duration::from_millis(500));
    //         if last_reported.elapsed() < Duration::from_secs(10) {
    //             continue;
    //         }

    //         last_reported = Instant::now();

    //         let Ok(history) = history_reader.lock() else {
    //             continue;
    //         };
    //         let Some(last_output) = history.last_output else {
    //             continue;
    //         };
    //         if last_output.elapsed() > Duration::from_secs(5) {
    //             continue;
    //         }

    //         eprintln!("{}", history.snapshot())

    //         // send to ai for commentary
    //     }
    // });

    // let child_exit_status = child.wait()?;

    // terminal::disable_raw_mode()?;
    // input.join().unwrap()?;
    // output.join().unwrap()?;
    // monitor.thread().unpark();

    // println!("\nExit Status: {:?}", child_exit_status);

    Ok(())
}

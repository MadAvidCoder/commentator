use anyhow::Result;
use crossterm::terminal;
use portable_pty::{CommandBuilder, PtySize, PtySystem, native_pty_system};
use std::io::{self, Read, Write};

fn main() -> Result<()> {
    let (cols, rows) = terminal::size()?;
    let mut pair = native_pty_system().openpty(PtySize {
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
    terminal::enable_raw_mode()?;

    let input = std::thread::spawn(move || -> Result<()> {
        let mut stdin = io::stdin().lock();
        let mut buffer = [0u8; 4096];
        loop {
            match stdin.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let data = &buffer[..n];
                    writer.write_all(data)?;
                    writer.flush()?;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    });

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
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    });

    let child_exit_status = child.wait()?;

    terminal::disable_raw_mode()?;
    input.join().unwrap()?;
    output.join().unwrap()?;

    println!("\nExit Status: {:?}", child_exit_status);

    Ok(())
}

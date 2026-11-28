use std::collections::VecDeque;
use std::time::Instant;

use crossterm::event;

#[derive(Default, Debug)]
struct AnsiCleaner {
    state: AnsiState,
}

#[derive(Default, Debug)]
enum AnsiState {
    #[default]
    Normal,
    Escape,
    Csi,
    Osc,
    OscEscape,
    StringControl,
    StringEscape,
}
impl AnsiCleaner {
    fn process(&mut self, buf: &[u8]) -> String {
        let mut out = String::new();
        for &byte in buf {
            match self.state {
                AnsiState::Normal => match byte {
                    0x1b => self.state = AnsiState::Escape,
                    0x9b => self.state = AnsiState::Csi,
                    0x9d => self.state = AnsiState::Osc,
                    0x90 | 0x98 | 0x9e | 0x9f => {
                        self.state = AnsiState::StringControl;
                    }
                    b'\n' | b'\r' | b'\t' => out.push(byte as char),
                    0x20..=0x7e => out.push(byte as char),
                    0xa0..=0xff => out.push(byte as char),
                    _ => {}
                },
                AnsiState::Escape => {
                    self.state = match byte {
                        b'[' => AnsiState::Csi,
                        b']' => AnsiState::Osc,
                        b'P' | b'X' | b'^' | b'_' => AnsiState::StringControl,
                        0x20..=0x2f => AnsiState::Escape,
                        _ => AnsiState::Normal,
                    }
                }
                AnsiState::Csi => {
                    if (0x40..=0x7e).contains(&byte) {
                        self.state = AnsiState::Normal;
                    }
                }
                AnsiState::Osc => match byte {
                    0x07 | 0x9c => {
                        self.state = AnsiState::Normal;
                    }
                    0x1b => {
                        self.state = AnsiState::OscEscape;
                    }
                    _ => {}
                },
                AnsiState::OscEscape => {
                    self.state = if byte == b'\\' {
                        AnsiState::Normal
                    } else {
                        AnsiState::Osc
                    };
                }
                AnsiState::StringControl => match byte {
                    0x9c => self.state = AnsiState::Normal,
                    0x1b => self.state = AnsiState::StringEscape,
                    _ => {}
                },
                AnsiState::StringEscape => {
                    self.state = if byte == b'\\' {
                        AnsiState::Normal
                    } else {
                        AnsiState::StringControl
                    };
                }
            }
        }
        out
    }
}

#[derive(Default, Debug, PartialEq, Clone)]
pub struct TerminalEvent {
    pub command: String,
    pub output: String,
    pub exit_status: Option<i32>,
}

#[derive(Default, Debug)]
pub struct History {
    pub events: VecDeque<TerminalEvent>,
    event_buffer: Option<TerminalEvent>,
    line_buffer: String,
    cleaner: AnsiCleaner,
    discard_next: bool,
    input_escape: bool,
    input_csi: bool,
    command_input_buf: String,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    fn pop_last_word(s: &mut String) -> Option<String> {
        let trimmed_len = s.trim_end().len();
        s.truncate(trimmed_len);

        if s.is_empty() {
            return None;
        }

        match s.rfind(char::is_whitespace) {
            Some(idx) => {
                let word = s.split_off(idx + 1);
                s.truncate(s.trim_end().len());
                Some(word)
            }
            None => Some(std::mem::take(s)),
        }
    }

    pub fn capture_input(&mut self, byte: u8) {
        if self.input_escape {
            self.input_escape = false;
            if byte == b'[' {
                self.input_csi = true;
            }
            return;
        }
        if self.input_csi {
            if (0x40..=0x7e).contains(&byte) {
                self.input_csi = false;
            }
            return;
        }
        match byte {
            0x1b => self.input_escape = true,
            0x08 | 0x7f => {
                Self::pop_last_word(&mut self.command_input_buf);
            }
            b'\n' | b'\r' => {
                let cmd = self.command_input_buf.trim().to_string();
                self.command_input_buf.clear();

                if !cmd.is_empty() {
                    self.start_command(cmd);
                }
            }
            c if c.is_ascii() && !c.is_ascii_control() => {
                self.command_input_buf.push(c as char);
            }
            _ => {}
        }
    }

    pub fn process(&mut self, data: &[u8]) {
        let cleaned = self.cleaner.process(data);

        for c in cleaned.chars() {
            match c {
                '\n' => {
                    let line = std::mem::take(&mut self.line_buffer);
                    self.process_line(line);
                }
                '\r' => {}
                c if !c.is_control() => {
                    self.line_buffer.push(c);
                    if c == '>' && Self::is_powershell_prompt(&self.line_buffer) {
                        self.line_buffer.clear();
                        self.command_completed(None);
                    }
                }
                _ => {}
            }
        }
    }

    fn process_line(&mut self, line: String) {
        let line = line.trim().to_string();
        if Self::is_powershell_prompt(&line) {
            self.command_completed(None);
            return;
        }
        if self.discard_next {
            self.discard_next = false;
            return;
        }
        self.add_output(&line);
    }

    pub fn start_command(&mut self, command: String) {
        self.discard_next = true;
        self.event_buffer = Some(TerminalEvent {
            command,
            output: String::new(),
            exit_status: None,
        });
        self.line_buffer.clear();
    }
    pub fn snapshot(&self) -> String {
        self.events
            .iter()
            .map(|event| format!("$ {}\n{}", event.command, event.output))
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn is_powershell_prompt(line: &str) -> bool {
        let line = line.trim();

        line.starts_with("PS ") && line.ends_with('>') && !line.ends_with(">>")
    }
    fn add_output(&mut self, output: &str) {
        if let Some(event) = &mut self.event_buffer {
            if event.output.is_empty() && output == event.command.trim() {
                return;
            }
            if !event.output.is_empty() {
                event.output.push('\n');
            }
            event.output.push_str(output.get(..500).unwrap_or(output));
        }
    }
    pub fn command_completed(&mut self, exit: Option<i32>) {
        if let Some(mut event) = self.event_buffer.take() {
            event.exit_status = exit;

            if event.output.lines().collect::<Vec<_>>().len() > 10 {
                let lines = event.output.lines().collect::<Vec<_>>();
                let mut shorter = lines[..3].join("\n");
                shorter.push_str("\n...\n");
                shorter.push_str(&lines[lines.len() - 7..].join("\n"));
                event.output = shorter;
            }

            self.events.push_back(event);
            if self.events.len() > 5 {
                self.events.pop_front();
            }
        }
    }
}

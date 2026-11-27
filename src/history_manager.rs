use std::collections::VecDeque;
use std::time::Instant;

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

#[derive(Default, Debug)]
pub struct History {
    pub lines: VecDeque<String>,
    line_buffer: String,
    pub last_output: Option<Instant>,
    pub total_lines: u64,
    cleaner: AnsiCleaner,
}

impl History {
    pub fn process(&mut self, data: &[u8]) {
        let cleaned = self.cleaner.process(data);
        for char in cleaned.chars() {
            match char {
                '\n' => {
                    let line = self.line_buffer.trim().to_string();
                    if !line.is_empty() {
                        self.lines.push_back(line);
                        self.total_lines += 1;
                        if self.lines.len() > 30 {
                            self.lines.pop_front();
                        }
                    }
                    self.line_buffer.clear();
                }
                '\r' => {}
                '\x1b' => {}
                c if !c.is_control() => {
                    self.line_buffer.push(c);
                }
                _ => {}
            }
        }
        self.last_output = Some(Instant::now());
    }

    pub fn repeats(&self) -> usize {
        let mut counter = 0;
        for (i, line) in self.lines.iter().enumerate() {
            if self.lines.iter().take(i).any(|prev| prev == line) {
                counter += 1;
            }
        }
        counter
    }

    pub fn snapshot(&self) -> String {
        self.lines.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

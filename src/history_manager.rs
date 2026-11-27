use std::collections::VecDeque;
use std::time::Instant;

#[derive(Default, Debug)]
pub struct History {
    pub lines: VecDeque<String>,
    line_buffer: String,
    pub last_output: Option<Instant>,
    pub total_lines: u64,
}

impl History {
    pub fn process(&mut self, data: &[u8]) {
        let cleaned = String::from_utf8_lossy(data);
        for char in cleaned.chars() {
            match char {
                '\n' => {
                    let mut line = self.line_buffer.trim().to_string();
                    if line.is_empty() {
                        line = "<BLANK LINE>".to_string();
                    }
                    self.lines.push_back(self.line_buffer.clone());
                    self.line_buffer.clear();
                    self.total_lines += 1;
                    if self.lines.len() > 30 {
                        self.lines.pop_front();
                    }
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

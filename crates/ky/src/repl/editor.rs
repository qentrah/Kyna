use crossterm::{
    cursor::{MoveLeft, MoveToColumn},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute, queue,
    terminal::{self, Clear, ClearType},
};
use std::io::{self, Write};
use unicode_width::UnicodeWidthChar;

struct RawMode;
impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        let _ = terminal::disable_raw_mode();
    }
}
fn width(c: char) -> usize {
    c.width().unwrap_or(0)
}

pub(super) fn read(prompt: &str, history: &[String]) -> io::Result<Option<String>> {
    terminal::enable_raw_mode()?;
    let _mode = RawMode;
    let mut out = io::stdout();
    execute!(out, EnableMouseCapture)?;
    let mut chars = Vec::<char>::new();
    let mut cursor = 0usize;
    let mut position = history.len();
    let mut draft = String::new();
    loop {
        let available = usize::from(terminal::size()?.0).saturating_sub(prompt.len() + 1);
        let mut start = cursor;
        let mut left = 0;
        while start > 0 && left + width(chars[start - 1]) <= available {
            start -= 1;
            left += width(chars[start]);
        }
        let mut used = left;
        let mut end = cursor;
        while end < chars.len() && used + width(chars[end]) <= available {
            used += width(chars[end]);
            end += 1;
        }
        queue!(out, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
        write!(
            out,
            "{prompt}{}",
            chars[start..end].iter().collect::<String>()
        )?;
        if used > left {
            queue!(out, MoveLeft((used - left) as u16))?;
        }
        out.flush()?;
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => match (key.code, key.modifiers)
            {
                (KeyCode::Enter, _) | (KeyCode::Char('j'), KeyModifiers::CONTROL) => {
                    write!(out, "\r\n")?;
                    out.flush()?;
                    return Ok(Some(chars.iter().collect()));
                }
                (KeyCode::Esc, _) | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                    write!(out, "\r\n")?;
                    out.flush()?;
                    return Ok(Some(":cancel".into()));
                }
                (KeyCode::Char('d'), KeyModifiers::CONTROL) if chars.is_empty() => {
                    write!(out, "\r\n")?;
                    out.flush()?;
                    return Ok(None);
                }
                (KeyCode::Char(c), m)
                    if !m.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    chars.insert(cursor, c);
                    cursor += 1;
                }
                (KeyCode::Left, _) => cursor = cursor.saturating_sub(1),
                (KeyCode::Right, _) => cursor = (cursor + 1).min(chars.len()),
                (KeyCode::Tab, _) if chars.first() == Some(&':') => {
                    let prefix: String = chars.iter().collect();
                    let mut matches = super::COMMANDS
                        .iter()
                        .filter(|cmd| cmd.starts_with(&prefix));
                    if let (Some(cmd), None) = (matches.next(), matches.next()) {
                        chars = cmd.chars().collect();
                        cursor = chars.len();
                    }
                }
                (KeyCode::Home, _) => cursor = 0,
                (KeyCode::End, _) => cursor = chars.len(),
                (KeyCode::Backspace, _) if cursor > 0 => {
                    cursor -= 1;
                    chars.remove(cursor);
                }
                (KeyCode::Delete, _) if cursor < chars.len() => {
                    chars.remove(cursor);
                }
                (KeyCode::Up, _) if position > 0 => {
                    if position == history.len() {
                        draft = chars.iter().collect();
                    }
                    position -= 1;
                    chars = history[position].chars().collect();
                    cursor = chars.len();
                }
                (KeyCode::Down, _) if position < history.len() => {
                    position += 1;
                    chars = history.get(position).unwrap_or(&draft).chars().collect();
                    cursor = chars.len();
                }
                _ => (),
            },
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                let target = usize::from(m.column).saturating_sub(prompt.len());
                cursor = start;
                let mut x = 0;
                while cursor < end && x + width(chars[cursor]) <= target {
                    x += width(chars[cursor]);
                    cursor += 1;
                }
            }
            _ => (),
        }
    }
}

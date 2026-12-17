#[derive(Debug)]
pub struct NoteTaker {
    held: String,
    passing: bool,
    at_start: bool,
    after_paren: bool,
}

impl Default for NoteTaker {
    fn default() -> Self {
        Self {
            held: String::new(),
            passing: false,
            at_start: true,
            after_paren: false,
        }
    }
}

impl NoteTaker {
    pub fn push(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            if c.is_alphanumeric() || c == '\'' {
                if self.passing {
                    out.push(c);
                } else {
                    self.held.push(c);
                    let held = self.held.as_str();
                    let could_be_me =
                        "Me".starts_with(held) || (self.after_paren && "me".starts_with(held));
                    if !could_be_me {
                        out.push_str(&self.held);
                        self.held.clear();
                        self.passing = true;
                    }
                }
                continue;
            }
            self.end_word(&mut out, Some(c));
            self.after_paren = c == '(';
            match c {
                '\n' | '.' | '!' | '?' | ':' => self.at_start = true,
                c if c.is_whitespace() || matches!(c, '*' | '-' | '#' | '>') => {}
                _ => self.at_start = false,
            }
            out.push(c);
        }
        out
    }

    pub fn finish(mut self) -> String {
        let mut out = String::new();
        self.end_word(&mut out, None);
        out
    }

    fn end_word(&mut self, out: &mut String, next: Option<char>) {
        if self.held.is_empty() && !self.passing {
            return;
        }
        match self.held.as_str() {
            "Me" if self.at_start => out.push_str("You"),
            "Me" => out.push_str("you"),
            "me" if self.after_paren && next == Some(')') => out.push_str("you"),
            held => out.push_str(held),
        }
        self.held.clear();
        self.passing = false;
        self.at_start = false;
    }
}

pub fn you_for_me(text: &str) -> String {
    let mut note_taker = NoteTaker::default();
    let mut out = note_taker.push(text);
    out.push_str(&note_taker.finish());
    out
}

#[cfg(test)]
mod tests;

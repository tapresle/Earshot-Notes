pub const LABEL: &str = "[IMPORTANT]";

#[derive(Debug, Default)]
pub struct LabelRemover {
    held: String,
    after_label: bool,
}

impl LabelRemover {
    pub fn push(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            if std::mem::take(&mut self.after_label) && c == ' ' {
                continue;
            }
            self.held.push(c);
            if self.held == LABEL {
                self.held.clear();
                self.after_label = true;
            }
            while !LABEL.starts_with(&self.held) {
                out.push(self.held.remove(0));
            }
        }
        out
    }

    pub fn finish(self) -> String {
        self.held
    }
}

pub fn without_label(text: &str) -> String {
    let mut remover = LabelRemover::default();
    let mut out = remover.push(text);
    out.push_str(&remover.finish());
    out
}

#[cfg(test)]
mod tests;

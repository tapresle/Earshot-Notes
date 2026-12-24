pub const LABEL: &str = "[IMPORTANT]";

const FORMS: [&str; 3] = ["**[IMPORTANT]**", "**[IMPORTANT]:**", LABEL];

#[derive(Debug, Default)]
pub struct LabelRemover {
    held: String,
    after_label: bool,
}

impl LabelRemover {
    pub fn push(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            self.held.push(c);
            while !self.held.is_empty() && !self.could_become_label() {
                self.take_from_front(&mut out);
            }
        }
        out
    }

    pub fn finish(mut self) -> String {
        let mut out = String::new();
        while !self.held.is_empty() {
            self.take_from_front(&mut out);
        }
        out
    }

    fn could_become_label(&self) -> bool {
        FORMS
            .iter()
            .any(|form| form.len() > self.held.len() && starts_with(form, &self.held))
    }

    fn take_from_front(&mut self, out: &mut String) {
        if let Some(form) = FORMS.iter().find(|form| starts_with(&self.held, form)) {
            self.held.drain(..form.len());
            self.after_label = true;
            return;
        }
        let first = self.held.remove(0);
        let separates = self.after_label && matches!(first, ':' | ' ');
        self.after_label = separates && first == ':';
        if !separates {
            out.push(first);
        }
    }
}

fn starts_with(text: &str, start: &str) -> bool {
    text.get(..start.len())
        .is_some_and(|front| front.eq_ignore_ascii_case(start))
}

pub fn without_label(text: &str) -> String {
    let mut remover = LabelRemover::default();
    let mut out = remover.push(text);
    out.push_str(&remover.finish());
    out
}

#[cfg(test)]
mod tests;

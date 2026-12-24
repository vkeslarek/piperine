//! The items of the device ABI: the numbered paragraphs of `docs/abi/`, read into the same `SpecInventory` as the rules of the specification.
//!
//! Three forms open an item: a paragraph that starts with its number in bold (`**8.1.3**`, `**2.1 Title.**`), a numbered heading of chapter 8 (`### 8.4`),
//! where the text of the section carries no number of its own, and a row of the table of chapter 10 (`| V3 |`). A paragraph and a section run to the next
//! item or heading, a row to the end of its line. A heading with nothing under it but numbered paragraphs is no item.

use crate::inventory::{ItemId, SpecInventory, SpecItem};

/// Reads the paragraphs of the device ABI.
#[derive(Default)]
pub struct AbiInventory {
    items: Vec<SpecItem>,
    /// Whether the last item's text goes on.
    running: bool,
}

impl AbiInventory {
    /// The paragraphs of the workspace's `docs/abi/`.
    pub fn of_workspace() -> SpecInventory {
        let texts = SpecInventory::texts_under("docs/abi");
        let borrowed: Vec<(&str, &str)> = texts.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
        AbiInventory::of_texts(&borrowed)
    }

    /// The paragraphs of `files`, each `(name, text)`.
    pub fn of_texts(files: &[(&str, &str)]) -> SpecInventory {
        let mut reader = AbiInventory::default();
        for (file, text) in files {
            reader.running = false;
            reader.read(file, text);
        }
        let says_something = |item: &SpecItem| !item.text.starts_with('#') || item.text.lines().skip(1).any(|line| !line.trim().is_empty());
        SpecInventory::of_items(reader.items.into_iter().filter(says_something).collect())
    }

    /// Reads one file. A line of fenced code opens nothing; it belongs to the item it stands in.
    fn read(&mut self, file: &str, text: &str) {
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            let fence = line.trim_start().starts_with("```");
            if fence || fenced {
                fenced ^= fence;
                self.carry(line);
                continue;
            }
            let heading = line.starts_with('#');
            let row = AbiInventory::row(line);
            match AbiInventory::paragraph(line).or_else(|| AbiInventory::section(line)).or(row) {
                Some(id) => {
                    self.running = row.is_none();
                    self.items.push(SpecItem { id: ItemId::new(id), file: file.to_string(), line: index + 1, text: line.to_string() });
                }
                None if heading => self.running = false,
                None => self.carry(line),
            }
        }
    }

    /// Gives `line` to the item whose text goes on.
    fn carry(&mut self, line: &str) {
        if let Some(item) = self.items.last_mut().filter(|_| self.running) {
            item.text.push('\n');
            item.text.push_str(line);
        }
    }

    /// The number a paragraph opens with in bold.
    fn paragraph(line: &str) -> Option<&str> {
        AbiInventory::number(line.strip_prefix("**")?)
    }

    /// The number of a heading of chapter 8.
    fn section(line: &str) -> Option<&str> {
        let title = line.strip_prefix('#')?.trim_start_matches('#').strip_prefix(' ')?;
        AbiInventory::number(title).filter(|number| number.starts_with("8."))
    }

    /// The rule a row of the table of chapter 10 opens with.
    fn row(line: &str) -> Option<&str> {
        let (rule, _) = line.strip_prefix("| ")?.split_once(" |")?;
        let digits = rule.strip_prefix('V')?;
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(rule)
    }

    /// The number of two parts or more `text` starts with: `8.1.3`.
    fn number(text: &str) -> Option<&str> {
        let end = text.find(|letter: char| !letter.is_ascii_digit() && letter != '.').unwrap_or(text.len());
        let number = text[..end].trim_end_matches('.');
        let parts = number.split('.').filter(|part| !part.is_empty()).count();
        (parts >= 2 && parts == number.split('.').count()).then_some(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text with every form, and with what only looks like one.
    const TEXT: &str = "## 8. Code\n**1** no\n**2.1 Title.** a\nb\n```\n**2.2** code\n```\n### 8.1 Common\n\n**8.1.1** c\n### 8.2 `create`\nd\n\n| `V3` | no |\n## 10\n| Rule | When |\n| V3 | e |\ntail\n| V10x | no |\n### 9.1 not of chapter 8\nf\n";

    #[test]
    fn every_form_opens_an_item() {
        let inventory = AbiInventory::of_texts(&[("part.md", TEXT)]);
        let items: Vec<(&str, usize, &str)> = inventory.items().iter().map(|item| (item.id.as_str(), item.line, item.text.as_str())).collect();
        let expected = [
            ("2.1", 3, "**2.1 Title.** a\nb\n```\n**2.2** code\n```"),
            ("8.1.1", 10, "**8.1.1** c"),
            ("8.2", 11, "### 8.2 `create`\nd\n\n| `V3` | no |"),
            ("V3", 17, "| V3 | e |"),
        ];
        assert_eq!(items, expected);
    }

    #[test]
    fn the_abi_holds_the_counted_items() {
        let inventory = AbiInventory::of_workspace();
        let rules = inventory.items().iter().filter(|item| item.id.as_str().starts_with('V')).count();
        assert_eq!((inventory.items().len() - rules, rules), (64, 9));
    }
}

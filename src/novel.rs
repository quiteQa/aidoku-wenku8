//! Ordered novel blocks. Pure helpers are testable without the Aidoku host.
extern crate alloc;
use alloc::{format, string::{String, ToString}, vec::Vec};

#[derive(Debug, PartialEq)]
pub enum Block { Text(String), Image(String) }

#[derive(Default)]
pub struct Builder {
    pending: String,
    blocks: Vec<Block>,
}

impl Builder {
    pub fn text(&mut self, text: &str) { self.pending.push_str(text); }
    pub fn paragraph(&mut self) {
        let text = self.pending.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() { self.blocks.push(Block::Text(text)); }
        self.pending.clear();
    }
    pub fn image(&mut self, url: String) {
        self.paragraph();
        self.blocks.push(Block::Image(url));
    }
    pub fn finish(mut self) -> Vec<Block> {
        self.paragraph();
        self.blocks
    }
}

pub fn images_only(blocks: &[Block]) -> bool {
    !blocks.is_empty() && blocks.iter().all(|b| matches!(b, Block::Image(_)))
}

pub fn markdown(blocks: &[Block]) -> String {
    blocks.iter().map(|block| match block {
        Block::Text(text) => {
            let mut result = String::from("　　");
            for ch in text.chars() {
                if ch.is_ascii_punctuation() { result.push('\\'); }
                result.push(ch);
            }
            result
        }
        Block::Image(url) => {
            let url = url.replace('<', "%3C").replace('>', "%3E")
                .replace(' ', "%20").replace('\n', "%0A").replace('\r', "%0D");
            format!("![](<{url}>)")
        }
    }).collect::<Vec<_>>().join("\n\n")
}

pub fn chapter_title(volume: &str, title: &str) -> String {
    let (volume, title) = (volume.trim(), title.trim());
    if volume.is_empty() || title.starts_with(volume) { title.to_string() }
    else { format!("{volume} · {title}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_content_keeps_original_order() {
        let mut b = Builder::default();
        b.text("插图前"); b.image("https://example.com/1.jpg".into()); b.text("插图后");
        let blocks = b.finish();
        assert!(!images_only(&blocks));
        assert_eq!(markdown(&blocks), "　　插图前\n\n![](<https://example.com/1.jpg>)\n\n　　插图后");
    }
    #[test]
    fn pure_images_and_empty_chapters_are_distinct() {
        assert!(!images_only(&[]));
        let mut b = Builder::default(); b.text(" \n "); b.image("https://example.com/1.jpg".into());
        assert!(images_only(&b.finish()));
    }
    #[test]
    fn inline_text_and_paragraph_breaks() {
        let mut b = Builder::default(); b.text("这是"); b.text("强调"); b.text("文字");
        b.paragraph(); b.paragraph(); b.text("第二段");
        assert_eq!(markdown(&b.finish()), "　　这是强调文字\n\n　　第二段");
    }
    #[test]
    fn prose_cannot_become_markdown_syntax() {
        assert_eq!(markdown(&[Block::Text("1. *正文* [链接]".into())]), "　　1\\. \\*正文\\* \\[链接\\]");
    }
    #[test]
    fn image_destinations_are_delimited() {
        assert_eq!(markdown(&[Block::Image("https://example.com/a (1)>x.jpg".into())]), "![](<https://example.com/a%20(1)%3Ex.jpg>)");
    }
    #[test]
    fn volume_names_disambiguate_chapters_without_duplication() {
        assert_eq!(chapter_title("第一卷", "序章"), "第一卷 · 序章");
        assert_eq!(chapter_title("第二卷", "序章"), "第二卷 · 序章");
        assert_eq!(chapter_title("", "序章"), "序章");
        assert_eq!(chapter_title("第一卷", "第一卷 序章"), "第一卷 序章");
    }
}

use crate::{Wenku8, novel::Builder};
use aidoku::imports::html::{Element, Kind};
use aidoku::{Result, prelude::*};

/// Walk the DOM in order; unlike collecting all images separately, this keeps
/// illustrations between the paragraphs they belong to.
pub fn append(source: &Wenku8, element: &Element, base: &str, out: &mut Builder, depth: usize) -> Result<()> {
    if depth > 128 { bail!("章节 HTML 嵌套过深，已停止解析以避免正文缺失"); }
    let tag = element.tag_name().unwrap_or_default().to_ascii_lowercase();
    if matches!(tag.as_str(), "script" | "style" | "iframe" | "noscript") { return Ok(()); }
    if tag == "img" {
        let src = element.attr("data-src").filter(|v| !v.trim().is_empty())
            .or_else(|| element.attr("src"));
        if let Some(url) = src.and_then(|src| source.resolve_url(&src, base))
            .filter(|url| url.starts_with("https://") || url.starts_with("http://")) {
            out.image(url);
        }
        return Ok(());
    }
    let block = matches!(tag.as_str(), "p" | "div" | "section" | "blockquote" | "h1" | "h2" | "h3" | "li" | "figure");
    if tag == "br" || tag == "hr" { out.paragraph(); return Ok(()); }
    if block { out.paragraph(); }
    let mut children = element.children();
    for node in element.child_nodes() {
        match node.kind() {
            Kind::TextNode => { if let Some(text) = node.text() { out.text(&text); } }
            Kind::Element => { if let Some(child) = children.next() { append(source, &child, base, out, depth + 1)?; } }
            _ => {}
        }
    }
    if block { out.paragraph(); }
    Ok(())
}

use crate::{network_policy, Wenku8};
use aidoku::{
    alloc::{format, string::String, vec::Vec},
    imports::{html::Element, net::Request, std::current_date},
    ImageRequestProvider,
};

const IMAGE_CHECK_LIMIT: usize = 4;
const CHECK_TIMEOUT: f64 = 3.0;

impl Wenku8 {
    pub(crate) fn landscape_illustration(
        &self,
        book_key: &str,
        frame_ratio: f32,
        deadline: i64,
    ) -> Option<String> {
        let catalog = self.banner_document(&self.reader_url(book_key), deadline)?;
        let links = catalog.select("td.ccss a[href]")?;
        let chapter_urls = links.filter_map(|link| {
            let label = link.text()?;
            if !["彩页", "彩頁", "彩插", "插画", "插畫", "插图", "插圖", "彩图", "彩圖"]
                .iter().any(|word| label.contains(word))
            {
                return None;
            }
            let url = link.attr("abs:href")?;
            (self.is_selected_site_url(&url) && network_policy::is_book_chapter(&url, book_key))
                .then_some(url)
        });

        // Limit the work on refresh even when a novel has a long gallery.
        let mut images_checked = 0;
        let mut seen = Vec::new();
        let mut best: Option<(f32, String)> = None;
        for address in chapter_urls.take(2) {
            let Some(chapter) = self.banner_document(&address, deadline) else { continue; };
            let Some(container) = chapter.select_first("#acontent").or_else(|| chapter.select_first("#content")) else {
                continue;
            };
            let Some(images) = container.select("img[data-src], img[src]") else { continue; };
            for image in images {
                if images_checked >= IMAGE_CHECK_LIMIT || current_date() >= deadline {
                    return best.map(|(_, url)| url);
                }
                let Some(url) = illustration_url(&image, book_key) else { continue; };
                if seen.contains(&url) { continue; }
                seen.push(url.clone());
                images_checked += 1;
                let Some(score) = self.image_banner_fit(&url, frame_ratio, deadline) else { continue; };
                // A near-perfect ratio needs no further image requests.
                if score >= 0.94 { return Some(url); }
                if best.as_ref().is_none_or(|(previous, _)| score > *previous) {
                    best = Some((score, url));
                }
            }
        }
        best.map(|(_, url)| url)
    }

    fn banner_document(&self, url: &str, deadline: i64) -> Option<aidoku::imports::html::Document> {
        let timeout = illustration_timeout(deadline)?;
        let request = Request::get(url).ok()?;
        self.send_html_with_timeout(request, url, timeout).ok()
    }

    fn image_banner_fit(&self, url: &str, frame_ratio: f32, deadline: i64) -> Option<f32> {
        let timeout = illustration_timeout(deadline)?;
        let response = self.get_image_request(url.into(), None).ok()?.timeout(timeout).send().ok()?;
        if !(200..300).contains(&response.status_code()) { return None; }
        let image = response.get_image().ok()?;
        network_policy::banner_fit(image.width(), image.height(), frame_ratio)
    }
}

fn illustration_timeout(deadline: i64) -> Option<f64> {
    let remaining = deadline.saturating_sub(current_date());
    (remaining > 0).then(|| (remaining as f64).min(CHECK_TIMEOUT))
}

fn illustration_url(image: &Element, book_key: &str) -> Option<String> {
    for attribute in ["data-src", "src"] {
        let Some(value) = image.attr(attribute) else { continue; };
        let value = value.trim();
        let url = if value.starts_with("//") {
            format!("https:{value}")
        } else if let Some(path) = value.strip_prefix("http://") {
            format!("https://{path}")
        } else if value.starts_with("/pictures/") {
            format!("https://pic.wenku8.com{value}")
        } else {
            String::from(value)
        };
        if network_policy::is_book_illustration(&url, book_key) { return Some(url); }
    }
    None
}

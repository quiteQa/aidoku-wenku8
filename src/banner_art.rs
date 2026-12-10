use crate::{network_policy, Wenku8};
use aidoku::{
    alloc::{format, string::String, vec::Vec},
    imports::{html::Element, net::{Request, Response}, std::current_date},
    ImageRequestProvider,
};

const IMAGE_CHECKS_PER_CHAPTER: usize = 6;
const IMAGE_CHECKS_PER_BOOK: usize = 9;
const IMAGE_BATCH_SIZE: usize = 3;
const CHECK_TIMEOUT: f64 = 3.0;

impl Wenku8 {
    pub(crate) fn landscape_illustrations(
        &self,
        book_key: &str,
        frame_ratio: f32,
        deadline: i64,
    ) -> Vec<String> {
        let mut matches = self.find_landscapes(book_key, frame_ratio, deadline);
        matches.sort_by(|(left, _), (right, _)| right.total_cmp(left));
        matches.into_iter().map(|(_, url)| url).collect()
    }

    fn find_landscapes(&self, book_key: &str, frame_ratio: f32, deadline: i64) -> Vec<(f32, String)> {
        let Some(catalog) = self.banner_document(&self.reader_url(book_key), deadline) else {
            return Vec::new();
        };
        let Some(links) = catalog.select("td.ccss a[href], .ccss a[href]") else {
            return Vec::new();
        };
        let mut galleries = Vec::new();
        let mut opening_chapter = None;
        for link in links {
            let Some(url) = link.attr("abs:href") else { continue; };
            if !self.is_selected_site_url(&url) || !network_policy::is_book_chapter(&url, book_key) {
                continue;
            }
            if link.text().is_some_and(|label| network_policy::is_illustration_chapter(&label)) {
                if galleries.len() < 2 && !galleries.contains(&url) {
                    galleries.push(url);
                }
            } else if opening_chapter.is_none() {
                opening_chapter = Some(url);
            }
            if galleries.len() >= 2 && opening_chapter.is_some() { break; }
        }

        let mut matches = Vec::new();
        let mut seen = Vec::new();
        // Some works include color art at the start without a separate gallery.
        for address in galleries.into_iter().chain(opening_chapter) {
            let Some(chapter) = self.banner_document(&address, deadline) else { continue; };
            let Some(images) = chapter.select("#acontent img, #content img") else { continue; };
            let limit = IMAGE_CHECKS_PER_CHAPTER.min(IMAGE_CHECKS_PER_BOOK.saturating_sub(seen.len()));
            let mut candidates = Vec::new();
            for url in images.filter_map(|image| illustration_url(&image, book_key)) {
                if candidates.len() == limit { break; }
                if !seen.contains(&url) && !candidates.contains(&url) {
                    candidates.push(url);
                }
            }

            for batch in candidates.chunks(IMAGE_BATCH_SIZE) {
                let Some(timeout) = illustration_timeout(deadline) else { return matches; };
                let (urls, requests): (Vec<_>, Vec<_>) = batch.iter().filter_map(|url| {
                    let request = self.get_image_request(url.clone(), None).ok()?.timeout(timeout);
                    Some((url, request))
                }).unzip();
                if requests.is_empty() { continue; }
                for (url, response) in urls.into_iter().zip(Request::send_all(requests)) {
                    seen.push(url.clone());
                    if let Some(score) = response.ok().and_then(|response| image_banner_fit(&response, frame_ratio)) {
                        matches.push((score, url.clone()));
                    }
                }
                if matches.len() >= 2 { return matches; }
            }
            if seen.len() >= IMAGE_CHECKS_PER_BOOK { break; }
        }
        matches
    }

    fn banner_document(&self, url: &str, deadline: i64) -> Option<aidoku::imports::html::Document> {
        let timeout = illustration_timeout(deadline)?;
        let request = Request::get(url).ok()?;
        self.send_html_with_timeout(request, url, timeout).ok()
    }
}

fn image_banner_fit(response: &Response, frame_ratio: f32) -> Option<f32> {
    if !(200..300).contains(&response.status_code()) { return None; }
    let image = response.get_image().ok()?;
    network_policy::banner_fit(image.width(), image.height(), frame_ratio)
}

fn illustration_timeout(deadline: i64) -> Option<f64> {
    let remaining = deadline.saturating_sub(current_date());
    (remaining > 0).then(|| (remaining as f64).min(CHECK_TIMEOUT))
}

fn illustration_url(image: &Element, book_key: &str) -> Option<String> {
    for attribute in ["data-original", "data-src", "data-lazy-src", "src"] {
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

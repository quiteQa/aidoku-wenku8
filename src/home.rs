use crate::Wenku8;
use crate::network_policy::book_detail_key;
use aidoku::{
    alloc::{format, string::String, vec, Vec},
    imports::{error::AidokuError, html::Document, std::{current_date, send_partial_result}},
    Home, HomeComponent, HomeComponentValue, HomeLayout, HomePartialResult, Link, LinkValue, Listing,
    ListingProvider, Manga, Result,
};

const SHELF_LIMIT: usize = 12;
const CAROUSEL_LIMIT: usize = 5;
const BANNER_WIDTH: i32 = 300;
const BANNER_HEIGHT: i32 = 121;
const ART_CHECK_SECONDS: i64 = 16;
const ART_SECONDS_PER_BOOK: i64 = 6;
const ART_BOOK_LIMIT: usize = 8;

fn listing(id: &str, name: &str) -> Listing {
    Listing {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    }
}

impl Home for Wenku8 {
    fn get_home(&self) -> Result<HomeLayout> {
        let homepage = self.request_html(&format!("{}/index.php", self.base_url())).ok();
        let mut banners = homepage
            .as_ref()
            .map(|html| self.home_banners(html))
            .unwrap_or_default();
        let featured = homepage
            .as_ref()
            .map(|html| self.home_recommendations(html))
            .unwrap_or_default();
        let new = listing("postdate", "最新入库");
        let completed = listing("completed", "人气完本");
        let ranking = listing("monthvisit", "排行榜");
        let load = |target: &Listing| self.get_manga_list(target.clone(), 1).map(|page| page.entries);
        let new_books = load(&new);
        let completed_books = load(&completed);
        let popular = load(&ranking);

        let shelves = [&popular, &new_books, &completed_books]
            .map(|result| result.as_deref().unwrap_or_default());
        let candidates = (0..SHELF_LIMIT).flat_map(|index| {
            [featured.as_slice(), shelves[0], shelves[1], shelves[2]]
                .into_iter()
                .filter_map(move |books| books.get(index))
        });
        let mut art_candidates: Vec<Manga> = Vec::new();
        for book in candidates {
            if art_candidates.len() == ART_BOOK_LIMIT {
                break;
            }
            if !has_banner(&banners, book) && !art_candidates.iter().any(|entry| entry.key == book.key) {
                art_candidates.push(book.clone());
            }
        }

        let mut components = Vec::new();
        if featured.is_empty() {
            if let Ok(books) = &popular {
                if !books.is_empty() {
                    components.push(shelf("人气精选", books.iter().take(SHELF_LIMIT).cloned().collect(), Some(ranking.clone())));
                }
            }
        } else {
            components.push(shelf("文库精选", featured, None));
        }

        components.push(shelf_or_retry("新书抢鲜", new_books, new));
        components.push(shelf_or_retry("人气完本", completed_books, completed));
        components.push(shelf_or_retry("排行榜", popular, ranking));

        if banners.len() < CAROUSEL_LIMIT && !art_candidates.is_empty() {
            let mut initial = components.clone();
            initial.insert(0, carousel(banners.clone()));
            send_partial_result(&HomePartialResult::Layout(HomeLayout { components: initial }));

            let deadline = current_date().saturating_add(ART_CHECK_SECONDS);
            let frame_ratio = BANNER_WIDTH as f32 / BANNER_HEIGHT as f32;
            let mut extra_art = Vec::new();
            for book in &art_candidates {
                let now = current_date();
                if banners.len() == CAROUSEL_LIMIT || now >= deadline { break; }
                let book_deadline = deadline.min(now.saturating_add(ART_SECONDS_PER_BOOK));
                let mut illustrations = self.landscape_illustrations(&book.key, frame_ratio, book_deadline).into_iter();
                if let Some(url) = illustrations.next() {
                    add_banner(&mut banners, book, &url);
                }
                extra_art.extend(illustrations.map(|url| (book, url)));
            }
            for (book, url) in extra_art {
                if banners.len() == CAROUSEL_LIMIT { break; }
                add_banner(&mut banners, book, &url);
            }
        }

        if !banners.is_empty() {
            components.insert(0, carousel(banners));
        }
        Ok(HomeLayout { components })
    }
}

impl Wenku8 {
    fn home_banners(&self, html: &Document) -> Vec<Link> {
        let mut links = Vec::new();
        let Some(anchors) = html.select("a[href*='/book/']") else {
            return links;
        };
        for anchor in anchors {
            let Some(image) = anchor.select_first("img[width][height]") else {
                continue;
            };
            let width = image.attr("width").and_then(|value| value.parse::<u32>().ok());
            let height = image.attr("height").and_then(|value| value.parse::<u32>().ok());
            let Some((width, height)) = width.zip(height) else {
                continue;
            };
            if width < 300 || height == 0 || width / height < 2 {
                continue;
            }
            let Some(url) = anchor.attr("abs:href").filter(|url| self.is_selected_site_url(url)) else {
                continue;
            };
            let Some(key) = book_detail_key(&url) else {
                continue;
            };
            let Some(image_url) = image.attr("abs:src").filter(|value| value.starts_with("https://")) else {
                continue;
            };
            let title = anchor.attr("title").or_else(|| image.attr("alt")).unwrap_or_default();
            let book = Manga {
                key: key.into(),
                title,
                cover: Some(Self::cover_url(key)),
                url: Some(url),
                ..Default::default()
            };
            if !has_banner(&links, &book) {
                add_banner(&mut links, &book, &image_url);
            }
            if links.len() == CAROUSEL_LIMIT {
                break;
            }
        }
        links
    }

    fn home_recommendations(&self, html: &Document) -> Vec<Manga> {
        let mut books: Vec<Manga> = Vec::new();
        if let Some(blocks) = html.select("#centers .block") {
            for block in blocks {
                let Some(title) = block.select_first(".blocktitle").and_then(|title| title.text()) else {
                    continue;
                };
                if !["抢先", "新番", "会员推荐"].iter().any(|label| title.contains(label)) {
                    continue;
                }
                let links = block.select(".blockcontent a[href*='/book/'], .blockcontent a[href*='articleinfo.php?id=']");
                for book in self.parse_book_links(links) {
                    if !books.iter().any(|entry| entry.key == book.key) {
                        books.push(book);
                    }
                    if books.len() == SHELF_LIMIT {
                        return books;
                    }
                }
            }
        }
        books
    }
}

fn add_banner(links: &mut Vec<Link>, book: &Manga, image_url: &str) {
    if links.iter().any(|link| link.image_url.as_deref() == Some(image_url)) {
        return;
    }
    links.push(Link {
        title: book.title.clone(),
        image_url: Some(image_url.into()),
        value: Some(LinkValue::Manga(book.clone())),
        ..Default::default()
    });
}

fn has_banner(links: &[Link], book: &Manga) -> bool {
    links.iter().any(|link| matches!(&link.value, Some(LinkValue::Manga(entry)) if entry.key == book.key))
}

fn carousel(links: Vec<Link>) -> HomeComponent {
    HomeComponent {
        value: HomeComponentValue::ImageScroller {
            auto_scroll_interval: (links.len() > 1).then_some(5.0),
            links,
            width: Some(BANNER_WIDTH),
            height: Some(BANNER_HEIGHT),
        },
        ..Default::default()
    }
}

fn shelf(title: &str, books: Vec<Manga>, listing: Option<Listing>) -> HomeComponent {
    HomeComponent {
        title: Some(title.into()),
        subtitle: None,
        value: HomeComponentValue::Scroller {
            entries: books.into_iter().take(SHELF_LIMIT).map(Link::from).collect(),
            listing,
        },
    }
}

fn shelf_or_retry(title: &str, books: Result<Vec<Manga>>, target: Listing) -> HomeComponent {
    let subtitle: String = match books {
        Ok(books) if !books.is_empty() => return shelf(title, books, Some(target)),
        Err(AidokuError::Message(message)) => message,
        _ => "暂时无法加载，请打开分类重试".into(),
    };
    HomeComponent {
        title: Some(title.into()),
        subtitle: Some(subtitle),
        value: HomeComponentValue::Links(vec![Link {
            title: "打开分类重试".into(),
            value: Some(LinkValue::Listing(target)),
            ..Default::default()
        }]),
    }
}

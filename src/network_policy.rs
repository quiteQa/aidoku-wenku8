//! Pure request-policy helpers, also tested without the Aidoku/WASM runtime.

pub const SEARCH_COOLDOWN_SECONDS: i64 = 6;

pub fn search_wait(now: i64, last: i64) -> i64 {
    // A clock correction or stale preference must not lock search indefinitely.
    if last <= 0 || last > now {
        return 0;
    }
    SEARCH_COOLDOWN_SECONDS.saturating_sub(now.saturating_sub(last)).max(0)
}

pub fn url_path(url: &str) -> &str {
    let url = url.split(['?', '#']).next().unwrap_or("");
    match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map(|index| &rest[index..]).unwrap_or("/"),
        None => url,
    }
}

pub fn is_search_url(url: &str) -> bool {
    matches!(url_path(url), "/so.php" | "/modules/article/search.php")
}

pub fn is_login_url(url: &str) -> bool {
    url_path(url) == "/login.php"
}

/// Only a real detail URL may use the single-search-result shortcut.
/// List pages also contain add-to-bookshelf links, so those are not evidence.
pub fn single_search_book_key(is_search: bool, url: &str) -> Option<&str> {
    if is_search { book_detail_key(url) } else { None }
}

pub fn book_detail_key(url: &str) -> Option<&str> {
    let key = url_path(url).strip_prefix("/book/")?.strip_suffix(".htm")?;
    if key.is_empty() || !key.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(key)
}

pub fn is_book_chapter(url: &str, book_key: &str) -> bool {
    let is_id = |value: &str| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    let path = url_path(url);
    if path == "/modules/article/reader.php" {
        let query = url.split_once('#').map_or(url, |(before, _)| before)
            .split_once('?').map_or("", |(_, query)| query);
        let mut aid = None;
        let mut cid = None;
        for (key, value) in query.split('&').filter_map(|part| part.split_once('=')) {
            match key {
                "aid" if aid.is_none() => aid = Some(value),
                "cid" if cid.is_none() => cid = Some(value),
                "aid" | "cid" => return false,
                _ => {}
            }
        }
        return aid == Some(book_key) && cid.is_some_and(is_id);
    }

    let Some(path) = path.strip_prefix("/novel/").and_then(|path| path.strip_suffix(".htm")) else {
        return false;
    };
    let mut segments = path.split('/');
    matches!((segments.next(), segments.next(), segments.next(), segments.next()),
        (Some(bucket), Some(aid), Some(cid), None) if is_id(bucket) && aid == book_key && is_id(cid))
}

pub fn is_book_illustration(url: &str, book_key: &str) -> bool {
    let Some((host, path)) = url.strip_prefix("https://").and_then(|url| url.split_once('/')) else {
        return false;
    };
    if !matches!(host, "pic.wenku8.com" | "pic.777743.xyz") {
        return false;
    }
    let mut segments = path.split(['?', '#']).next().unwrap_or_default().split('/');
    matches!((segments.next(), segments.next(), segments.next(), segments.next(), segments.next(), segments.next()),
        (Some("pictures"), Some(bucket), Some(aid), Some(volume), Some(file), None)
            if !bucket.is_empty() && bucket.bytes().all(|byte| byte.is_ascii_digit())
                && aid == book_key && !volume.is_empty() && !file.is_empty())
}

/// Fraction of the original image retained by a proportionally filled banner.
pub fn banner_fit(width: f32, height: f32, frame_ratio: f32) -> Option<f32> {
    if !width.is_finite() || !height.is_finite() || width < 300.0 || height < 121.0 {
        return None;
    }
    let ratio = width / height;
    if ratio < 4.0 / 3.0 {
        return None;
    }
    Some((ratio / frame_ratio).min(frame_ratio / ratio))
}

pub fn is_illustration_chapter(title: &str) -> bool {
    ["彩页", "彩頁", "彩插", "插画", "插畫", "插图", "插圖", "彩图", "彩圖", "卷首彩", "图集", "圖集"]
        .iter()
        .any(|word| title.contains(word))
}

pub fn is_challenge_header(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("challenge")
}

pub fn is_challenge_title(title: &str) -> bool {
    let title = title.trim();
    title.eq_ignore_ascii_case("just a moment...")
        || title.eq_ignore_ascii_case("just a moment…")
        || title.eq_ignore_ascii_case("attention required! | cloudflare")
        || title.eq_ignore_ascii_case("checking your browser...")
}

pub fn is_search_throttled(message: &str) -> bool {
    message.contains("间隔时间不得少于") || message.contains("間隔時間不得少於")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_candidates_belong_to_the_book() {
        let base = "https://www.wenku8.net";
        assert!(is_book_chapter("https://www.wenku8.net/novel/0/471/3213.htm", "471"));
        assert!(is_book_chapter("https://www.wenku8.cc/modules/article/reader.php?cid=3213&aid=471", "471"));
        assert!(!is_book_chapter("/novel/0/471/index.htm", "471"));
        assert!(!is_book_chapter("/novel/0/471/3213.htm", "47"));
        assert!(!is_book_chapter("/modules/article/reader.php?aid=471&cid=3213&aid=47", "471"));
        assert!(!is_book_chapter(base, "471"));
        assert!(is_book_illustration("https://pic.wenku8.com/pictures/0/471/17513/3213.jpg", "471"));
        assert!(!is_book_illustration("https://pic.wenku8.com/pictures/0/471/17513/3213.jpg", "47"));
        assert!(!is_book_illustration("https://pic.wenku8.com.example.org/pictures/0/471/17513/3213.jpg", "471"));
    }

    #[test]
    fn banner_favors_wide_images_that_need_less_cropping() {
        let frame_ratio = 300.0 / 121.0;
        assert_eq!(banner_fit(900.0, 363.0, frame_ratio), Some(1.0));
        assert!(banner_fit(800.0, 400.0, frame_ratio) > banner_fit(640.0, 400.0, frame_ratio));
        assert!(banner_fit(800.0, 600.0, frame_ratio).is_some());
        assert_eq!(banner_fit(600.0, 600.0, frame_ratio), None);
        assert_eq!(banner_fit(600.0, 900.0, frame_ratio), None);
        assert_eq!(banner_fit(200.0, 60.0, frame_ratio), None);
    }

    #[test]
    fn recognizes_gallery_labels_in_catalogs() {
        assert!(is_illustration_chapter("第一卷 卷首彩页"));
        assert!(is_illustration_chapter("第三卷 圖集"));
        assert!(!is_illustration_chapter("序章"));
    }

    #[test]
    fn cooldown_boundaries() {
        assert_eq!(search_wait(100, 100), 6);
        assert_eq!(search_wait(105, 100), 1);
        assert_eq!(search_wait(106, 100), 0);
        assert_eq!(search_wait(200, 100), 0);
    }

    #[test]
    fn clock_changes_and_missing_state_do_not_lock_search() {
        assert_eq!(search_wait(100, 101), 0);
        assert_eq!(search_wait(100, 0), 0);
        assert_eq!(search_wait(i64::MAX, 1), 0);
    }

    #[test]
    fn search_includes_post_and_pagination_not_categories() {
        assert!(is_search_url("https://www.wenku8.net/so.php"));
        assert!(is_search_url("https://www.wenku8.cc/modules/article/search.php?page=2"));
        assert!(!is_search_url("https://www.wenku8.net/modules/article/toplist.php"));
    }

    #[test]
    fn only_actual_login_path_is_login() {
        assert!(is_login_url("https://www.wenku8.net/login.php?jumpurl=abc"));
        assert!(!is_login_url("https://www.wenku8.net/book/1.htm?next=/login.php"));
        assert!(!is_login_url("https://www.wenku8.net?next=/login.php"));
        assert!(!is_login_url("https://www.wenku8.net/login.php.fake"));
    }

    #[test]
    fn challenge_detection_is_specific() {
        assert!(is_challenge_header(" Challenge "));
        assert!(!is_challenge_header("not-a-challenge"));
        assert!(is_challenge_title("Just a moment..."));
        assert!(!is_challenge_title("小说：Cloudflare 的故事"));
        assert!(!is_challenge_title("Just a moment in my life"));
    }

    #[test]
    fn recognizes_site_search_limits() {
        assert!(is_search_throttled("两次搜索间隔时间不得少于 5 秒"));
        assert!(is_search_throttled("間隔時間不得少於"));
        assert!(!is_search_throttled("没有搜索结果"));
    }

    #[test]
    fn categories_never_use_single_book_shortcut() {
        for url in [
            "https://www.wenku8.net/modules/article/articlelist.php?page=1",
            "https://www.wenku8.net/modules/article/toplist.php?sort=allvisit",
            "https://www.wenku8.net/modules/article/tags.php?t=test",
            "https://www.wenku8.net/book/123.htm",
        ] {
            assert_eq!(single_search_book_key(false, url), None);
        }
    }

    #[test]
    fn only_search_redirect_to_numeric_detail_is_single_book() {
        assert_eq!(single_search_book_key(true, "https://www.wenku8.net/book/123.htm"), Some("123"));
        assert_eq!(single_search_book_key(true, "https://www.wenku8.cc/book/123.htm?from=search"), Some("123"));
        for url in [
            "https://www.wenku8.net/modules/article/search.php?searchkey=test",
            "https://www.wenku8.net/modules/article/articlelist.php?page=1",
            "https://www.wenku8.net/so.php?next=/book/123.htm",
            "https://www.wenku8.net/book/.htm",
            "https://www.wenku8.net/book/not-a-book.htm",
            "https://www.wenku8.net/book/123/4.htm",
        ] {
            assert_eq!(single_search_book_key(true, url), None);
        }
    }
}

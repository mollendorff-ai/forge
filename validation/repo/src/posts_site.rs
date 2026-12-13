//! The blog posts of `docs/posts/` build into a site that links to itself.
//!
//! `scripts/posts-site.sh` (pandoc) turns the posts into an index, a page for
//! each post and a sitemap, which the Pages workflow publishes under Forge
//! Studio's site. Here the script runs on the real posts and the pages it
//! writes are read as a crawler does: every link between posts leads to a page
//! that exists, a link to a file of the repository leads to it on GitHub, and
//! the sitemap names each page once.

use std::collections::BTreeSet;
use std::path::Path;

/// The `href` values of a page, in order.
#[must_use]
pub fn hrefs(html: &str) -> Vec<String> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

/// The links of a page that point at a page of the site that is not in `dir`:
/// a relative target other than an anchor, a scheme or a file of the site.
#[must_use]
pub fn dead_links(dir: &Path, html: &str) -> Vec<String> {
    hrefs(html)
        .into_iter()
        .filter(|href| !href.contains("://") && !href.starts_with('#'))
        .filter(|href| {
            !dir.join(href.split('#').next().unwrap_or_default())
                .exists()
        })
        .collect()
}

/// The page each post file of `names` becomes: `a.md` is `a.html`, the folder's
/// `README.md` is the index and no other kind of file is a post.
#[must_use]
pub fn pages(names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter_map(|n| n.strip_suffix(".md"))
        .filter(|stem| *stem != "README")
        .map(|stem| format!("{stem}.html"))
        .collect()
}

/// The `<loc>` URLs of a sitemap.
#[must_use]
pub fn sitemap_urls(xml: &str) -> BTreeSet<String> {
    xml.split("<loc>")
        .skip(1)
        .filter_map(|rest| rest.split("</loc>").next())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{dead_links, hrefs, pages, sitemap_urls};
    use crate::root;
    use std::collections::BTreeSet;
    use std::process::Command;

    const BASE: &str = "https://example.org/blog";

    /// The site built from the real posts into a folder of its own
    fn built() -> (tempfile::TempDir, std::process::Output) {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let out = Command::new("bash")
            .arg(root().join("scripts/posts-site.sh"))
            .arg(dir.path().join("site"))
            .arg(format!("{BASE}/"))
            .output()
            .expect("bash runs the script");
        (dir, out)
    }

    #[test]
    fn links_are_read_from_a_page() {
        let html =
            "<a href=\"a.html\">a</a> <a href=\"https://x.org/y\">y</a> <a href=\"#top\">t</a>";
        assert_eq!(hrefs(html), ["a.html", "https://x.org/y", "#top"]);
        assert_eq!(hrefs("no links"), Vec::<String>::new());
    }

    #[test]
    fn a_link_to_a_page_that_is_not_there_is_dead() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(dir.path().join("here.html"), "x").expect("a page");
        let html = "<a href=\"here.html#part\">h</a> <a href=\"gone.html\">g</a> \
                    <a href=\"https://x.org/a\">e</a> <a href=\"#top\">t</a>";
        assert_eq!(dead_links(dir.path(), html), ["gone.html"]);
    }

    #[test]
    fn a_post_file_becomes_a_page_and_nothing_else_does() {
        let names: Vec<String> = ["a.md", "README.md", "notes.txt", "b-c.md"]
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(pages(&names), ["a.html", "b-c.html"]);
    }

    #[test]
    fn a_sitemap_gives_its_urls() {
        let xml = "<urlset><url><loc>https://a/</loc></url><url><loc>https://a/b.html</loc></url></urlset>";
        let urls: Vec<String> = sitemap_urls(xml).into_iter().collect();
        assert_eq!(urls, ["https://a/", "https://a/b.html"]);
        assert!(sitemap_urls("").is_empty());
    }

    #[test]
    fn the_posts_build_into_a_site_of_pages_that_link_to_each_other() {
        let (dir, out) = built();
        assert!(
            out.status.success(),
            "the script failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let site = dir.path().join("site");
        let names: Vec<String> = std::fs::read_dir(root().join("docs/posts"))
            .expect("the posts folder")
            .map(|e| {
                e.expect("a directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let posts = pages(&names);
        assert!(posts.len() >= 9, "the posts are {posts:?}");
        let mut pages = posts.clone();
        pages.push("index.html".to_string());
        for page in &pages {
            let html = std::fs::read_to_string(site.join(page)).unwrap_or_default();
            assert!(html.contains("<title>"), "{page} has a title");
            assert!(html.contains("<h1"), "{page} has a heading");
            assert_eq!(dead_links(&site, &html), Vec::<String>::new(), "{page}");
            for href in hrefs(&html).iter().filter(|h| !h.contains("://")) {
                assert!(!href.contains(".md"), "{page}: {href} still names Markdown");
                assert!(!href.starts_with("../"), "{page}: {href} leaves the site");
            }
        }
        let index = std::fs::read_to_string(site.join("index.html")).unwrap_or_default();
        for post in &posts {
            assert!(
                index.contains(&format!("href=\"{post}\"")),
                "the index links {post}"
            );
        }
        // a link to a file of the repository goes to it on GitHub
        let price = std::fs::read_to_string(site.join("bagel-price.html")).unwrap_or_default();
        assert!(price.contains(
            "href=\"https://github.com/mollendorff-ai/forge/blob/main/examples/bagel/bagel.yaml\""
        ));
        assert!(index.contains(
            "href=\"https://github.com/mollendorff-ai/forge/blob/main/examples/bagel/README.md\""
        ));
        // the sitemap names the index and each page once
        let sitemap = std::fs::read_to_string(site.join("sitemap.xml")).unwrap_or_default();
        let mut want: BTreeSet<String> = posts.iter().map(|p| format!("{BASE}/{p}")).collect();
        want.insert(format!("{BASE}/"));
        assert_eq!(sitemap_urls(&sitemap), want);
        assert_eq!(sitemap.matches("<loc>").count(), want.len());
    }
}

### Added

- **The blog posts of `docs/posts/` are published under `/blog/` of Forge Studio's site.** `scripts/posts-site.sh` builds an index, a page for each post and a sitemap with pandoc; `pages.yml` adds them to Studio's deployment (a second Pages deployment would have replaced Studio), and `posts.yml` publishes the site again, with the latest release's Studio, when a post changes on `main`. `validation/repo` builds the real posts in every run and reads each link and the sitemap as a crawler does.

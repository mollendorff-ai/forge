#!/usr/bin/env bash
# Build the blog posts of docs/posts/ as a small static site.
#
#   scripts/posts-site.sh OUT_DIR [BASE_URL]
#
# OUT_DIR gets index.html (from docs/posts/README.md), one page for each post
# and sitemap.xml (a crawler reads robots.txt only at a site's root, so the
# workflow that publishes the site points to the sitemap from there). Links between posts point at the pages, and links
# to the repository's files point at them on GitHub (scripts/posts-site.lua).
# BASE_URL is where OUT_DIR is served, for the sitemap; the default is the blog
# of Forge Studio's Pages site. Needs pandoc.
set -euo pipefail

out="${1:?usage: posts-site.sh OUT_DIR [BASE_URL]}"
base="${2:-https://forge.mollendorff.ai/blog}"
base="${base%/}"
here="$(cd "$(dirname "$0")/.." && pwd)"
posts="$here/docs/posts"

rm -rf "$out"
mkdir -p "$out"

style='body{font:18px/1.6 system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem;color:#222}pre{overflow-x:auto;background:#f5f5f5;padding:.8rem;font-size:15px}code{font-size:.95em}table{border-collapse:collapse}td,th{border:1px solid #ccc;padding:.3rem .6rem}a{color:#0b5cad}nav{font-size:15px;margin-bottom:2rem}'
header="$out/.header.html"
printf '<style>%s</style>\n<nav><a href="index.html">Forge: questions answered</a> · <a href="https://forge.mollendorff.ai/">Forge Studio</a> · <a href="https://github.com/mollendorff-ai/forge">The repository</a></nav>\n' "$style" > "$header"

page() { # source.md target.html
  local title
  title="$(sed -n '/^# /{s/^# //;p;q;}' "$1")"
  POSTS_REPO_URL="${POSTS_REPO_URL:-https://github.com/mollendorff-ai/forge}" \
    pandoc --from gfm --to html5 --standalone --lua-filter "$here/scripts/posts-site.lua" \
    --include-in-header "$header" --metadata lang=en --metadata pagetitle="$title" "$1" -o "$2"
}

page "$posts/README.md" "$out/index.html"
urls="$base/"
for md in "$posts"/*.md; do
  name="$(basename "$md" .md)"
  [ "$name" = README ] && continue
  page "$md" "$out/$name.html"
  urls="$urls"$'\n'"$base/$name.html"
done
rm -f "$header"

{
  echo '<?xml version="1.0" encoding="UTF-8"?>'
  echo '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
  while IFS= read -r url; do echo "  <url><loc>$url</loc></url>"; done <<<"$urls"
  echo '</urlset>'
} > "$out/sitemap.xml"
echo "$(ls "$out"/*.html | wc -l) pages in $out"

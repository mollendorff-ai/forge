-- Links of docs/posts/ for a site of its own (scripts/posts-site.sh):
--   post.md        -> post.html        (README.md is the index)
--   ../../path     -> that path of the repository on GitHub
local repo = os.getenv("POSTS_REPO_URL") or "https://github.com/mollendorff-ai/forge"

function Link(el)
  local target = el.target
  local anchor = ""
  local path, rest = target:match("^([^#]*)(#.*)$")
  if path then
    target, anchor = path, rest
  end
  if target:match("^%.%./%.%./") then
    local inside = target:gsub("^%.%./%.%./", "")
    local kind = inside:match("/$") and "tree" or "blob"
    el.target = repo .. "/" .. kind .. "/main/" .. inside .. anchor
  elseif target:match("^[%w_%-]+%.md$") then
    local name = target:gsub("%.md$", "")
    if name == "README" then name = "index" end
    el.target = name .. ".html" .. anchor
  end
  return el
end

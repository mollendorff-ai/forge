### Fixed

- **`forge serve` refuses a request from a web page whose origin `--cors-origin` does not list, on every route.** A browser names a page's origin in the `Origin` header; before, a page open in the user's browser could reach the tool endpoints (`POST /api/v1/<tool>`) on this machine with a `text/plain` body, which needs no CORS preflight, and so run `forge_edit` on a model the user can write. Programs other than browsers send no `Origin` and are not affected. Giving `forge serve` a token, or `--root`, limited this before the fix.

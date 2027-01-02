### Changed

- **The REST server's tests no longer fail by chance.** Each served on a port
  it had found free and let go, which a test running beside it could take. It
  now serves on the port it holds. Nothing a user sees changes.

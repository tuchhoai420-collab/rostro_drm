# Validation / migration scope

Upstream snapshot: norta92/rostro_drm at c62a3f8a0d202492427b759f5f343bb2d29ed290.
The direct clone was blocked by the environment TLS trust chain. All tracked
source files were retrieved by commit-pinned GitHub API requests, compared
against the tree's blob IDs, and stored in a local reconstructed repository.

- Python native adapter + original context tests: 8 tests passed.
- Python bytecode compilation: passed.
- Rust toolchain unavailable in this environment: Rust source and newly added
  tests are not compiled or executed here.
- Unix sockets are blocked in the current test sandbox; voice/DRM integration
  cannot be verified here. No GitHub changes were pushed.
- CI is configured for Rust tests, clippy, Python tests without external models,
  and a headless smoke test on Linux; it has not run yet.
- This is an incremental implementation, not the full production roadmap.

## Second iteration

- Python context/native tests: 9 passed locally, including silent emotion demo.
- New Rust tests cover distinctions between anger and sadness, emotional continuity,
  speech refresh, personality reset, bounded deterministic long runs and geometry.
- Rust and Clippy require GitHub Actions or the target machine: no local Rust
  toolchain is available in the editing environment.
- Previous CI failed on a new Clippy pixel-chunk lint; the pixel loop now uses
  fixed-size array chunks (Rust 1.88+).
- Physical DRM rendering, perceived expressiveness and performance improvements
  must be measured on the target machine. No resource usage benchmark claimed.

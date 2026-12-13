# Contributing to FOS

Thank you for your interest in contributing to FOS! We welcome contributions from everyone.

## 🛡️ Branch Protection & Workflow

We have protected the `main` branch to ensure stability. Here is how you can contribute:

1.  **Fork** the repository to your own GitHub account.
2.  **Clone** your fork to your local machine.
3.  **Create a Branch** for your feature or fix:
    ```bash
    git checkout -b feature/amazing-feature
    ```
4.  **Commit** your changes with clear messages.
5.  **Push** to your fork.
6.  **Open a Pull Request (PR)** to the `main` branch of this repository.

> **Note:** Direct pushes to `main` are disabled. All changes must go through a Pull Request and require review.

## 🧪 Testing

FOS is a pure Rust Cargo workspace. Ensure your changes do not break anything:
```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## 🎨 Code Style

-   Keep code clean and documented (`///` rustdoc on public items).
-   Follow the existing crate layout under `crates/`; add new capabilities as
    workspace members rather than top-level files.
-   No JavaScript/Node sources in the repo — everything builds through Cargo.
    (The only external runtime dependency is the Playwright driver, installed
    separately per the README.)
-   Run `cargo fmt` before committing.

We look forward to your contributions! 🚀

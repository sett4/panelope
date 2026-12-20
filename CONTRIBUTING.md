# Contributing to Panelope

## Documentation and communication

English is the primary language for the repository's public documentation, issues, pull requests, and source code comments. Contributions in Japanese are welcome.

Use the following conventions when updating documentation.

- Write the primary document in English.
- A Japanese translation uses the same file name with the `.ja.md` suffix, for example, `README.ja.md`.
- Link the language versions to each other.

The existing design, research, and validation documents have English and Japanese versions. Update both when a change affects a translated document.

## Development

Follow the [build instructions](README.md#development) to set up Panelope. Before submitting a pull request, run the following commands.

```sh
cargo fmt --all -- --check
cargo test --locked
```

Use Conventional Commits for commit messages. Describe the motivation and verification steps in the pull request.

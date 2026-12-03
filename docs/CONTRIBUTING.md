# Contributing

❤ Contributions of this project are always welcome!

## GitHub steps

Follow this simple steps to start the adventure:

- [Create a GitHub issue first][new-issue] for new features, changes, bugs,
  doubts, questions or issues.

- Do you want to get your hands dirty? Fork the main branch of the project,
  create a new branch, hack your changes and create a pull request.
    - [Fork a repo][fork-a-repo].
    - [Make a pull request][about-pull-requests].
    - [General information][contribute-github].

- Check the [Read Me file][read-me] and the [To-Do's list][to-do] to get more
  familiar with the project idea, and structure.

- Optional, we can have a Google meeting to discuss the changes, also we can
  share the screen.

## Versions and pull requests

- This project has no releases: use the `main` branch.
- Fork the project and open the pull request against `main`.

## Contact

It will be a good idea to create a Slack channel or use other platform, but
this project is very small. My personal email is `israel.alberto.rv@gmail.com`.

## Build the application

It needs Rust and the `libpcap` development files.

```bash
git clone https://github.com/airvzxf/manaplus-game-sniparinject.git
cd manaplus-game-sniparinject || exit 123
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

[new-issue]: https://github.com/airvzxf/manaplus-game-sniparinject/issues/new

[fork-a-repo]: https://help.github.com/articles/fork-a-repo/

[about-pull-requests]: https://help.github.com/articles/about-pull-requests/

[contribute-github]: https://docs.github.com/en/github/collaborating-with-pull-requests

[read-me]: ../README.md

[to-do]: ../TODO.md

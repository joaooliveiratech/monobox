# Contributing to MonoBox

First off, thank you for considering contributing to MonoBox!

## How Can I Contribute?

### Reporting Bugs
- Check the existing issues to see if the bug has already been reported.
- If not, open a new issue with a clear title, description, steps to reproduce, and your OS / container engine (`docker` or `podman`).

### Pull Requests
1. Fork the repository.
2. Create a new branch: `git checkout -b feat/your-feature` or `fix/your-fix`.
3. Make your changes and add tests for new behavior.
4. Ensure all checks pass before submitting:
   ```bash
   go vet ./...
   go test -race -count=1 ./...
   go build -buildvcs=false -o monobox ./cmd/monobox
   ```
5. Commit your changes following [Conventional Commits](https://www.conventionalcommits.org/).
6. Push to your fork and open a Pull Request.

## Prerequisites
- Go 1.25+
- Docker or Podman (optional for running unit tests; required for live container integration)

## License
By contributing to MonoBox, you agree that your contributions will be licensed under the project's [MIT License](LICENSE).

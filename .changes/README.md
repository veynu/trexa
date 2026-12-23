# Release changes

Add a Markdown file here for each user-facing change. List only the affected packages in the front matter. Use both entries when a change applies to both implementations.

```md
---
"trexa": patch:perf
"trexa-go": patch:perf
---

Improve slot reuse performance.
```

Choose `major`, `minor`, or `patch` according to [Semantic Versioning](https://semver.org/). The optional suffix selects a changelog section from `changeTags` in [config.json](config.json).

| Package | Version source | Release tag |
| --- | --- | --- |
| `trexa` | `pkg/rust/Cargo.toml` | `pkg/rust/vX.Y.Z` |
| `trexa-go` | `pkg/go/VERSION` | `pkg/go/vX.Y.Z` |

[Covector](https://github.com/jbolda/covector) consumes the change files in the release PR and updates each affected package's version and `CHANGELOG.md`. The `go` directive in `pkg/go/go.mod` specifies the minimum Go toolchain version.

After the release PR merges, the workflow publishes Rust to crates.io and runs the Go tests before creating the Go module tag through GitHub Releases. Existing Go tags are checked by exact version.

# NeeView research

English | [日本語](README.ja.md)

A record of research into NeeView's interaction experience, features, data model, and loading process for the development of Panelope, a comic reader for Ubuntu.

## Research subject

| Item | Details |
| --- | --- |
| Repository | [neelabo/NeeView](https://github.com/neelabo/NeeView) |
| Version | v46.3 |
| Commit | [686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa](https://github.com/neelabo/NeeView/commit/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa) |
| Commit date | 2026-08-09 |
| Research date | 2026-12-20 (Japan time) |
| Research method | Static analysis of the public repository's source, project definitions, bundled user guide, and tests |
| Scope | Comic reading, archives, page composition, rendering, asynchronous processing, settings, and history |

This research did not include interaction on a physical Windows machine, builds, or performance measurements. Implementation details are based on the source at the commit above.

## Documents

| Document | Purpose |
| --- | --- |
| [01-features.md](01-features.md) | Reference for current features and consideration of which features to adopt |
| [02-architecture.md](02-architecture.md) | Internal design, classes, and process tracing |

For requirements, technology choices, and the implementation plan for the new application, see the [design documents](../design/README.md).

## License

The project under study is licensed under the MIT License, as recorded in its [LICENSE.md](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/LICENSE.md). When distributing reused source code or substantial portions of it, include the original copyright and permission notices. Dependencies have their own terms, so review each license before adopting a dependency.

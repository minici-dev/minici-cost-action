# JEV runtime: ollaya provenance

## Binary on this Mac
- Path: `/usr/local/bin/ollaya`
- sha256: `e0f51a120fd76951f72d7c903ed5c8e84b5a74f8b2b81c7995c95c11f976b2a3`
- Owner: root (mode 755), file modified 2026-10-25 18:36:24
- Version: v0.18.0. Verified by hash: the darwin-arm64 release archive of v0.18.0 (`ollaya-darwin-arm64.tgz`, sha256 `d6d57437…d5912`) contains `bin/ollaya` with sha256 `e0f51a12…76b2a3`, the same as the installed file.

## Source
- Source: https://github.com/ollaya-dev/ollaya (default branch `main`, last push 2026-12-18)
- Latest release seen: v0.18.0, published 2026-10-25
- Licence: Apache-2.0. Verified from the LICENSE file in the repository (GitHub licence API).
- Founder confirmation: not needed for the record. The agent resolved licence and version from the source above. Founder may still sign off.

## Ollama dependency

Result: NOT PROVEN. No evidence that ollaya calls Ollama.

- Sampling: while one classifier request ran (`POST http://127.0.0.1:11435/v1/systemone`, HTTP 200, 1.2 s), `lsof -nP -a -p 68784 -iTCP` was sampled 60 times. No socket went to `127.0.0.1:11434`. Only the listener on 11435 and an internal loopback pair appeared.
- Binary: the strings in `/usr/local/bin/ollaya` include `OLLAYA_HOST`, `OLLAYA_MODELS`, `OLLAYA_DEVICE` and similar settings, but no upstream setting for Ollama.
- Stop test: NOT RUN. The Ollama process (PID 3170, 127.0.0.1:11434) is not one this work started, so it was not stopped.
- Side finding: the sample request returned `choice=developer_wait_and_flake_drag` with confidence 0.7874. The CLI threshold is 0.80, so the CLI would reject that answer and fall back to the deterministic rules.

Conclusion: not proven. To settle it fully, stop Ollama in a window you choose, then re-run the same request and confirm it still answers.

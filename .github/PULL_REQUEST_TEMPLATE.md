## What does this change?

<!-- A short description of the change and why it's needed. -->

Closes #

## Type of change

- [ ] 🐛 Bug fix
- [ ] ✨ New feature or API
- [ ] 📐 Change to the Entity standard (needs an approved **Standard change** issue)
- [ ] 🌍 New language implementation
- [ ] ⚡ Performance
- [ ] 📝 Docs, CI or tooling

## Languages affected

- [ ] Python
- [ ] Node / TypeScript
- [ ] Go
- [ ] Rust
- [ ] C++
- [ ] Java
- [ ] C#
- [ ] Ruby
- [ ] PHP
- [ ] Spec / vectors

## Checklist

- [ ] I have read [CONTRIBUTING.md](../CONTRIBUTING.md) and the change conforms to the Entity standard.
- [ ] Tests are added or updated, and the test command passes locally for every language I touched.
- [ ] `spec/vectors.json` passes unmodified, or it was regenerated with `python3 spec/generate_vectors.py` as part of a standard change.
- [ ] Public API changes are mirrored in every language, or a tracking issue exists for the others.
- [ ] No new runtime dependencies.
- [ ] Error messages do not include the ID being parsed.
- [ ] Docs and READMEs are updated.

## Benchmarks (performance changes only)

<!-- Before/after numbers and the machine they were measured on. -->

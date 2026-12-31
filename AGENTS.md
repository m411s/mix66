# Working on scarlett-rs

Use English for code and documentation. Keep device access in scarlett-rs-core
and desktop code in scarlett-rs-egui. Preserve read-only startup and probe behaviour.
Keep hardware tests separate from the default test suite. Do not commit
local device dumps or identifiers unique to a unit.

Run the development checks listed in README.md. Document user-facing
changes in CHANGELOG.md. Use Conventional Commits and keep the product
version in the workspace manifest.

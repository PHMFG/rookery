---
name: rookery
description: Builds Rust apps for macOS with Rookery, the base with window, interface components, mosaic, file library, search, command line, and updates. Use it when the project depends on the `rookery` package, or when asked for an app, a screen, or a CLI made with Rookery.
---

# Build an app with Rookery

Rookery is a Rust library, for macOS only, built on GPUI. Components and functions have English names: `Button`, `TextField`, `on_click`.

This skill is for version {{version}} of Rookery. If the app uses another one, follow the guides that come with its dependency.

## How to work

1. Create the files from "Start an app", further down, and run `cargo check`. The first time takes a few minutes.
2. Find the guides folder. The guides come with the dependency, at the same version the app uses:

   ```bash
   cargo metadata --format-version 1 | grep -o '[^"]*/rookery/Cargo.toml' | head -1 | sed 's|rookery/Cargo.toml|{{folder}}|'
   ```

3. Read all of `example.md`. It is a complete app, with reading and writing off the screen thread, search, mosaic, preview, and Trash. Start from it when the request is similar.
4. Before you use a part, read all of its guide, in the table below.
5. To check a name, a type, or the variants of an `enum`, open the file in `{{reference}}/` with the same name as the guide, such as `{{reference}}/ui.md`. It is generated from the code and lists the public names with their types. Do not invent function names.
6. Run `cargo check` after each finished part, not only at the end.
7. Test what the person does on screen, and look at a picture of each screen, in light and dark. Compiling does not prove that the screen is right. The `testing.md` guide has the code ready.

Without the downloaded dependency, read the same guides at {{address}}.

## The guides

{{guides}}

In the guides, each package appears under its own name. In the app, everything comes through `rookery`: `rookery_ui::Button` becomes `rookery::ui::Button`, and `rookery_store::Library` becomes `rookery::store::Library`.

In the examples, a line that starts with `# ` is part of the code. When you copy it, remove the `# `.

## The `rookery` package

{{start}}

# dprint-plugin-ini

[![](https://img.shields.io/crates/v/dprint-plugin-ini.svg)](https://crates.io/crates/dprint-plugin-ini) [![npm version](https://img.shields.io/npm/v/@dprint/ini.svg)](https://www.npmjs.com/package/@dprint/ini) [![CI](https://github.com/dprint/dprint-plugin-ini/workflows/CI/badge.svg)](https://github.com/dprint/dprint-plugin-ini/actions?query=workflow%3ACI)

INI formatting plugin for [dprint](https://github.com/dprint/dprint), with its own INI parser.

It formats files with these extensions:

- `.ini`, `.cnf`, `.editorconfig`, `.gitconfig` and `.lektorproject`

And files with these names:

- `.coveragerc`, `.editorconfig`, `.flake8`, `.gitconfig`, `.gitmodules`, `.npmrc`, `.pylintrc`, `.shellcheckrc`, `buildozer.spec`, `gitconfig`, `pylintrc`, `setup.cfg` and `vlcrc`

## Install

[Install](https://dprint.dev/install/) and [setup](https://dprint.dev/setup/) dprint.

Then in your project's directory with a dprint.json file, run:

```shellsession
dprint add ini
```

## Configuration

To add configuration, specify an `"ini"` key in your dprint.json:

```jsonc
{
  "ini": {
    "indentEntries": "always",
    "alignEntries": true,
  },
  "plugins": [
    // ...etc...
  ],
}
```

| Option                      | Default    | Description                                                                                                                                              |
| --------------------------- | ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `indentWidth`               | `2`        | The number of spaces for an indent.                                                                                                                      |
| `useTabs`                   | `false`    | Whether to indent with tabs. Files written by git (ex. `.gitconfig`) default to `true`, like git writes them, even when the global `useTabs` is `false`. |
| `newLineKind`               | `lf`       | The kind of newline: `auto`, `crlf` or `lf`.                                                                                                             |
| `indentEntries`             | `maintain` | Whether to indent the entries of a section: `maintain` (when its first entry was written indented), `always` or `never`.                                 |
| `spaceSurroundingEquals`    | `true`     | Whether to write a space on either side of the `=` of an entry (`key = value` or `key=value`).                                                           |
| `alignEntries`              | `false`    | Whether to line up the `=` of consecutive entries. A blank line or a section header ends a run of them.                                                  |
| `comment.forceLeadingSpace` | `false`    | Whether to add a space after the `;` or `#` that starts a comment. A comment starting with more than one (ex. a `;;;;` banner) is left as written.       |

A file whose first comments include a `; dprint-ignore-file` (or `# dprint-ignore-file`) comment is left as it is.

A `; dprint-ignore` (or `# dprint-ignore`) comment leaves the entry or comment below it as it is, including the lines of its value. Above a section header, it leaves the whole section as it is, including its blank lines:

```ini
[server]
host = 0.0.0.0
; dprint-ignore
port    = 8080

; dprint-ignore
[aligned]
name    = app
version = 1.0
```

Either comment can be followed by a reason (ex. `; dprint-ignore lined up with the docs`).

To format other files that are written in INI (ex. `.cfg` files or systemd units), add them to `"associations"`:

```jsonc
{
  "ini": {
    "associations": ["**/*.cfg", "**/*.service"],
  },
}
```

## What it formats

INI has no specification, and the programs that read it disagree on the details, so the plugin only changes what they agree doesn't matter. It:

- Removes the indentation of section headers and the whitespace at the end of lines.
- Indents the entries and comments of a section (see `indentEntries`). A comment written at the margin directly above a section header stays there, since it describes the section below it.
- Writes the `=` of an entry with a space on either side, or none (see `spaceSurroundingEquals`).
- Collapses runs of blank lines into one, and removes the ones at the start and end of the file.

It keeps:

- The text of keys, values and section headers, including quotes and anything that looks like an inline comment (ex. `key = value ; comment`), since readers disagree about both.
- Lines without an `=` (ex. `skip-networking` or `!include file.ini`) and lines with a `:` instead (ex. `key: value`).
- A line whose key has a `:` in it (ex. `group:key=value`), since readers like `configparser` split it there instead.
- A line with an operator like `+=`, `:=` or `==`, which a space would split.
- A line whose value starts with a `;` or `#` right after its `=` (ex. `color=#ff0000`), since readers like inih (for a `;`) or Python's `configparser` with inline comments (as Pylint reads its config) read one after a space as the start of an inline comment. For the same reason, a space before such a value is kept when `spaceSurroundingEquals` is `false`.
- A line whose key has a space in it and no spaces around its `=`, which is more likely a list of `name=value` pairs (ex. an Ansible inventory's `web1 ansible_host=10.0.0.1`) than a key and a value. A quoted key (ex. `"Install Dir"="C:\\App"` in a registry file) is still formatted.
- The lines of a value written over multiple lines. A line indented further than the entry above it is part of its value for readers like Python's `configparser`, so it stays indented a level further than the entry, keeping how far its lines are indented compared to each other.
- The line after one ending in a backslash, exactly as written, since readers like Git and systemd join the two. When indenting the entries around such a line would make readers like `configparser` (which don't join them) read a different line as part of a value, as with a Windows path ending in a backslash, that section keeps its indentation.

A section header without a `]` is reported as an error.

## JS Formatting API

- [JS Formatter](https://github.com/dprint/js-formatter) - Browser/Deno and Node
- [npm package](https://www.npmjs.com/package/@dprint/ini)

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

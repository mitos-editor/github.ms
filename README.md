# GitHub for Mitos

Install Git and the [GitHub CLI](https://cli.github.com/) and sign in with
`gh auth login`. Make sure `gh` is on your `PATH`.

## Install

This version requires the experimental Mitos plugin API 0.2. Check
`ms --health --summary` before installing. The v0.1.0 release uses the
older API.

Download the `plugin` artifact from a successful [CI run](https://github.com/mitos-editor/github.ms/actions/workflows/ci.yml)
for this revision. Unzip it and run this command in the directory
containing `github.tar.gz`.

```sh
ms --install-plugin github.tar.gz
```

If Mitos is open, run `:plugin-reload github`. Repeat the installation to update.

## Browse issues and pull requests

Open a saved file in a project you trust. Run `:workspace-trust` if Mitos
asks for permission to run external commands.

- `:github.issues` and `:github.pull-requests` list open items. Add a
  repository to browse another project, e.g. `:github.issues neovim/neovim`.
- Type a search like `label:bug` or `is:closed` to include closed items.
  Press Enter to open the result or Alt-a to show its URL.
- `:github.checks` shows checks for the current branch's pull request,
  with failures first. Press Enter to open a check on GitHub.
- `:github.review` previews the first comment in each unresolved thread.
  Press Enter to jump to the line if you have the PR commit checked out
  and the file is unchanged. Otherwise the thread opens on GitHub.
  Press Ctrl-q to send local locations to the quicklist.

Both `:github.checks` and `:github.review` accept a PR number, e.g.
`:github.review 1371`. Each shows up to 100 results.

## Follow references in Markdown

Place the cursor on `mitos-editor/mitos#1371` or `#1371`. Short references
use the configured repository or the workspace's GitHub origin, read when
you open a Markdown file in a trusted workspace. On the first file, you
may need to edit or reopen it before `gf` sees the origin. A full reference
works immediately.

| Keys | Action |
| --- | --- |
| `gf` | Open the issue or pull request on GitHub |
| Space k | Show the reference, plus its title and state if they were in the latest picker results |
| `mii` | Select the number |
| `mai` | Select the whole reference |

Hovering never contacts GitHub.

## Share a selection

- `:github.permalink` links the main selection to the current commit.
  Commit any changes to the file first. Press Enter to open the link or
  Alt-a to show the URL.
- `:github.create-issue` uses the selected text as the issue body.
  Enter a title and check the destination before confirming. Press Esc
  to cancel. Multiple selections are separated by a blank line.

## Configure GitHub

By default, both pickers ask GitHub for up to 50 results from the current
repository. To change either setting, add it to your Mitos `config.toml`
and run `:config-reload`.

```toml
[plugins.github.config]
repository = "mitos-editor/mitos"
limit = 25
```

Use a positive integer for `limit`. The repository also applies to short
references, new issues and PR commands with an explicit number. Leave it
out to use the current project. A repository passed to a picker overrides
the default for that search.

## Develop

Install [rustup](https://rustup.rs/) and run `cargo test --locked` in this
checkout. The toolchain file selects Rust and the WebAssembly target.
After reviewing the code, trust the checkout with `:workspace-trust`.
Run `:plugin-dev .` from its root in Mitos to try your changes for this session.

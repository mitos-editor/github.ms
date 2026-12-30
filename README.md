# GitHub for Mitos

Install Git and the [GitHub CLI](https://cli.github.com/) and sign in with
`gh auth login`. Make sure `gh` is on your `PATH`.

## Install

Check that `ms --health --summary` shows plugin API 0.4, then run

```fish
ms --install-plugin mitos-editor/github.ms
```

For older editors, pin a release in your [Mitos config](https://github.com/mitos-editor/mitos/blob/main/book/src/plugins.md#keep-your-plugin-list-in-configtoml).
Use [v0.3.0](https://github.com/mitos-editor/github.ms/releases/tag/v0.3.0) for API 0.3 and [v0.2.0](https://github.com/mitos-editor/github.ms/releases/tag/v0.2.0) for API 0.2.

## Browse issues and pull requests

Open a saved file in a project you trust. Run `:workspace-trust` if Mitos
asks for permission to run external commands.

- `:github.issues` and `:github.pull-requests` list open items. Add a
  repository to browse another project, e.g. `:github.issues neovim/neovim`.
- Type a search like `label:bug` or `is:closed` to include closed items.
  Press Enter to open the result or Alt-a to copy its URL.
- `:github.checks` shows checks for the current branch's pull request,
  with failures first. Press Enter to open a check on GitHub.
  Add `"plugins"` to your status line to see the last check summary.
- `:github.review` previews the first comment in each unresolved thread.
  Press Enter to jump to the line if you have the PR commit checked out
  and the file is unchanged. Otherwise the thread opens on GitHub.
  Press Ctrl-q to send local locations to the quicklist.

Both `:github.checks` and `:github.review` accept a PR number, e.g.
`:github.review 1371`. Each shows up to 100 results.

## Follow references in Markdown

Place the cursor on `mitos-editor/mitos#1371` or `#1371`. Short references
use the configured repository or the GitHub origin of the trusted workspace.
Mitos refreshes links as soon as the repository is known. A full reference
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
  Alt-a to copy the URL.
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

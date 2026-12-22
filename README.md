# GitHub pickers for Mitos

Install the [GitHub CLI](https://cli.github.com/) and sign in with
`gh auth login`. Make sure `gh` is on your `PATH`.

## Install

Plugin support in [Mitos](https://mitos.computer/) is experimental.
If your build supports GitHub installs, run

```sh
ms --install-plugin mitos-editor/github.ms
```

On builds that only accept local archives, download
[`github.tar.gz`](https://github.com/mitos-editor/github.ms/releases/latest/download/github.tar.gz)
and run `ms --install-plugin github.tar.gz` in the download directory.

If Mitos is open, run `:plugin-reload github`. Repeat the installation to update.

## Use

Open a saved file in a GitHub repository you trust.

- `:github.issues` opens the issues picker.
- `:github.pull-requests` opens the pull request picker.

Both commands accept a repository, for example `:github.issues neovim/neovim`.
Completion suggests the last repository you entered in this workspace and
your configured default. The picker shows the author and a short preview.
Press Alt-a to show the URL without opening the browser.

The picker starts with up to 50 open items. Type to search open and closed
items on GitHub. Try `label:bug` or `is:closed`. Press Enter to open the
selected item in your browser.

Pull requests show draft status, review decisions and check results when
available. The check summary includes optional checks.

Run `:workspace-trust` if Mitos asks for permission to run external commands.
Only trust projects you have reviewed.

## Configure the pickers

By default, both pickers ask GitHub for up to 50 results from the current
repository. To change either setting, add it to your Mitos `config.toml`
and run `:config-reload`.

```toml
[plugins.github.config]
repository = "mitos-editor/mitos"
limit = 25
```

Use a positive integer for `limit`. A repository on the command line,
such as `:github.issues neovim/neovim`, overrides `repository` for that
picker.

## Develop

Install [rustup](https://rustup.rs/) and run `cargo test --locked` in this
checkout. The toolchain file selects Rust and the WebAssembly target.
Trust the checkout in Mitos and run `:plugin-dev .` to load your changes
for this session. On builds that require an explicit name, use
`:plugin-dev . github`.

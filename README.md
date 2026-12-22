# GitHub pickers for Mitos

Install the [GitHub CLI](https://cli.github.com/) and sign in with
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
After reviewing the code, trust the checkout with `:workspace-trust`.
Run `:plugin-dev .` from its root in Mitos to try your changes for this session.

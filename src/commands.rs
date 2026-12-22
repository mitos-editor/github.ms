//! Commands that need a saved file and a trusted workspace.
use crate::{Settings, references::valid_repo};
use mitos_plugin::{CommandContext, PickerAction, PickerItem, Plugin, Result};
use serde::{Deserialize, Serialize};

pub(super) fn register(editor: &mut Plugin) {
    editor
        .command(
            "permalink",
            "Open a link to the current lines at HEAD",
            |ctx, _| permalink(ctx),
        )
        .code_action("Link to these lines on GitHub");

    let submit = editor.response(|ctx, data| {
        let issue: Issue = serde_json::from_str(data).map_err(|e| e.to_string())?;
        let url = run(ctx, &issue.arguments())?;
        ctx.ui().message(&format!("Created {}", url.trim()))
    });
    editor
        .command(
            "create-issue",
            "Create a GitHub issue from selected text",
            move |ctx, args| {
                let title = args.get("title").unwrap_or("").trim();
                if title.is_empty() || title.len() > 256 || title.contains(char::is_control) {
                    return Err("Enter a single-line issue title (up to 256 bytes)".into());
                }
                let repo = match ctx.settings::<Settings>()?.repository {
                    Some(repo) => repo,
                    None => run(
                        ctx,
                        &[
                            "gh",
                            "repo",
                            "view",
                            "--json",
                            "nameWithOwner",
                            "--jq",
                            ".nameWithOwner",
                        ],
                    )?
                    .trim()
                    .to_owned(),
                };
                if !valid_repo(&repo) {
                    return Err("Expected a GitHub repository such as owner/name".into());
                }
                let body = ctx.selection().texts()?.join("\n\n");
                if body.trim().is_empty() || body.len() > 16 * 1024 || body.contains('\0') {
                    return Err("Select nonempty text up to 16 KiB for the issue body".into());
                }
                let label = format!("Post {} selected bytes to {repo} as “{title}”?", body.len());
                let data = serde_json::to_string(&Issue {
                    repo,
                    title: title.into(),
                    body,
                })
                .map_err(|e| e.to_string())?;
                ctx.ui().confirm(&label, submit, &data)
            },
        )
        .optional("title")
        .prompt("Issue title")
        .requires_selection()
        .code_action("Create a GitHub issue from selection");
}

#[derive(Serialize, Deserialize)]
struct Issue {
    repo: String,
    title: String,
    body: String,
}

impl Issue {
    // Bind the destination and text to the exact values that the user approved.
    fn arguments(&self) -> Vec<String> {
        vec![
            "gh".into(),
            "issue".into(),
            "create".into(),
            format!("--repo={}", self.repo),
            format!("--title={}", self.title),
            format!("--body={}", self.body),
        ]
    }
}

pub(super) fn run(ctx: &CommandContext, args: &[impl AsRef<str>]) -> Result<String> {
    let out = ctx.process().run(args)?;
    if out.exit_code != Some(0) {
        return Err(error(&out.stderr));
    }
    Ok(out.stdout)
}

pub(super) fn error(stderr: &str) -> String {
    stderr
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("Command failed")
        .chars()
        .filter(|c| !c.is_control())
        .take(500)
        .collect()
}

fn permalink(ctx: &CommandContext) -> Result {
    let doc = ctx.document();
    let info = doc.info().ok_or("Open a saved file first")?;
    let file = info.file_name.ok_or("Save the file first")?;
    let file = format!("./{file}");
    let status = run(
        ctx,
        &[
            "git",
            "--literal-pathspecs",
            "status",
            "--porcelain",
            "--",
            &file,
        ],
    )?;
    if info.modified || !status.is_empty() {
        return Err("Commit changes to this file before linking to its lines".into());
    }
    run(
        ctx,
        &[
            "git",
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            &file,
        ],
    )?;
    let sha = run(ctx, &["git", "rev-parse", "HEAD"])?;
    let selection = ctx.selection().get()?;
    let primary = &selection.ranges[selection.primary as usize];
    let start = primary.anchor.min(primary.head);
    let end = primary
        .anchor
        .max(primary.head)
        .saturating_sub(1)
        .max(start);
    let first = doc.position(start)?.line + 1;
    let last = doc.position(end)?.line + 1;
    let path = if first == last {
        format!("{file}:{first}")
    } else {
        format!("{file}:{first}-{last}")
    };
    let url = run(
        ctx,
        &[
            "gh",
            "browse",
            "--no-browser",
            &format!("--commit={}", sha.trim()),
            "--",
            &path,
        ],
    )?;
    let url = url.trim();
    if !url.starts_with("https://") || !url.contains(&format!("/blob/{}/", sha.trim())) {
        return Err("Could not resolve a GitHub permalink to HEAD".into());
    }
    ctx.ui().pick(
        "GitHub permalink",
        [(
            PickerItem::new("link", url)
                .preview(url)
                .action("Show URL", PickerAction::Message(url.into())),
            PickerAction::OpenUrl(url.into()),
        )],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_is_one_literal_argument() {
        let issue = Issue {
            repo: "org/repo".into(),
            title: "--web".into(),
            body: "a\n--label=bug".into(),
        };
        assert_eq!(
            &issue.arguments()[3..],
            ["--repo=org/repo", "--title=--web", "--body=a\n--label=bug"]
        );
    }
}

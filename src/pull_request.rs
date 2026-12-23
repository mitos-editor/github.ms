//! Fetch checks and unresolved review conversations on demand.
use crate::{
    Settings,
    commands::{error, run},
    references::valid_repo,
};
use mitos_plugin::{
    Arg, Args, CommandContext, PickerAction, PickerItem, PickerTone, Plugin, Result,
};
use serde::Deserialize;

pub(super) fn register(editor: &mut Plugin) {
    editor
        .command("checks", "Browse checks for a pull request", checks)
        .optional(Arg::new("number").integer());
    editor
        .command("review", "Browse unresolved pull request comments", review)
        .optional(Arg::new("number").integer());
}

fn pr_args(ctx: &CommandContext, command: &str, args: &Args) -> Result<Vec<String>> {
    let mut argv = vec!["gh".into(), "pr".into(), command.into()];
    if let Some(number) = args.integer("number")? {
        if number <= 0 {
            return Err("Enter a positive pull request number".into());
        }
        argv.push(number.to_string());
        if let Some(repo) = ctx.settings::<Settings>()?.repository {
            argv.push(format!("--repo={repo}"));
        }
    }
    Ok(argv)
}

#[derive(Deserialize)]
struct Check {
    name: String,
    bucket: String,
    state: String,
    workflow: Option<String>,
    description: Option<String>,
    link: Option<String>,
}

fn clean(s: &str, limit: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(limit).collect()
}

fn checks(ctx: &CommandContext, args: &Args) -> Result {
    let mut argv = pr_args(ctx, "checks", args)?;
    argv.push("--json=name,workflow,bucket,state,description,link".into());
    let out = ctx.process().run(&argv)?;
    // gh also returns JSON for failing (1) and pending (8) checks.
    let mut checks: Vec<Check> =
        serde_json::from_str(&out.stdout).map_err(|_| error(&out.stderr))?;
    let passed = checks.iter().filter(|check| check.bucket == "pass").count();
    let failed = checks.iter().filter(|check| check.bucket == "fail").count();
    ctx.set_statusline(&if checks.is_empty() {
        String::new()
    } else {
        format!(
            "PR checks {passed}/{} passed, {failed} failed",
            checks.len()
        )
    })?;
    if checks.is_empty() {
        return ctx.ui().message("No checks reported");
    }
    checks.sort_by_key(|check| match check.bucket.as_str() {
        "fail" => 0,
        "cancel" => 1,
        "pending" => 2,
        _ => 3,
    });
    let choices = checks.into_iter().take(100).enumerate().map(|(i, check)| {
        let workflow = clean(check.workflow.as_deref().unwrap_or_default(), 60);
        let name = clean(&check.name, 120);
        let label = if workflow.is_empty() {
            name
        } else {
            format!("{workflow} / {name}")
        };
        let tone = match check.bucket.as_str() {
            "pass" => PickerTone::Success,
            "fail" => PickerTone::Error,
            "pending" | "cancel" => PickerTone::Warning,
            _ => PickerTone::Neutral,
        };
        let details = clean(check.description.as_deref().unwrap_or_default(), 350);
        let mut row = PickerItem::new(i.to_string(), &label)
            .detail(&check.state, tone)
            .preview(format!("{label}\n{}\n\n{details}", check.state));
        let action = match check
            .link
            .filter(|s| s.starts_with("https://") && s.len() <= 500)
        {
            Some(url) => {
                row = row.action("Copy URL", PickerAction::Copy(url.clone()));
                PickerAction::OpenUrl(url)
            }
            None => PickerAction::Message(format!("{label} · {} {details}", check.state)),
        };
        (row, action)
    });
    ctx.ui().pick("Pull request checks", choices)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pull {
    number: u64,
    url: String,
    head_ref_oid: String,
}

#[derive(Deserialize)]
struct Thread {
    path: String,
    line: Option<u32>,
    side: String,
    outdated: bool,
    author: String,
    url: String,
    body: String,
}

const THREADS: &str = r#"query($owner:String!, $repo:String!, $number:Int!, $endCursor:String) {
  repository(owner:$owner, name:$repo) {
    pullRequest(number:$number) {
      reviewThreads(first:50, after:$endCursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          isResolved isOutdated path line diffSide
          comments(first:1) { nodes { author { login } body url } }
        }
      }
    }
  }
}"#;
const UNRESOLVED: &str = r#".data.repository.pullRequest.reviewThreads.nodes[]
 | select(.isResolved == false) | .comments.nodes[0] as $c | select($c.url)
 | {path,line,side:.diffSide,outdated:.isOutdated,author:($c.author.login // "ghost"),url:$c.url,body:($c.body[:500])}"#;

fn review(ctx: &CommandContext, args: &Args) -> Result {
    let mut argv = pr_args(ctx, "view", args)?;
    argv.push("--json=number,url,headRefOid".into());
    let pr: Pull = serde_json::from_str(&run(ctx, &argv)?).map_err(|e| e.to_string())?;
    let repo = pr
        .url
        .strip_prefix("https://github.com/")
        .and_then(|s| s.split_once("/pull/"))
        .map(|(s, _)| s)
        .filter(|s| valid_repo(s))
        .ok_or("Expected a GitHub.com pull request")?;
    let (owner, name) = repo.split_once('/').unwrap();
    ctx.process()
        .progress("Loading unresolved review comments")?;
    let raw = run(
        ctx,
        &[
            "gh",
            "api",
            "graphql",
            "--paginate",
            "-f",
            &format!("query={THREADS}"),
            "-f",
            &format!("owner={owner}"),
            "-f",
            &format!("repo={name}"),
            "-F",
            &format!("number={}", pr.number),
            "--jq",
            UNRESOLVED,
        ],
    )?;
    let threads = serde_json::Deserializer::from_str(&raw)
        .into_iter::<Thread>()
        .take(100)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if threads.is_empty() {
        return ctx.ui().message("No unresolved review threads");
    }
    let checkout = checkout(ctx, &pr.head_ref_oid);
    let choices = threads
        .into_iter()
        .enumerate()
        .map(|(i, t)| t.choice(i, checkout.as_ref()));
    ctx.ui().pick(
        &format!("Unresolved comments on #{num}", num = pr.number),
        choices,
    )
}

// GitHub's right-side line numbers refer to the PR head, not arbitrary local files.
struct Checkout {
    root: String,
    workspace: String,
    changed: String,
}
fn checkout(ctx: &CommandContext, head: &str) -> Option<Checkout> {
    if run(ctx, &["git", "rev-parse", "HEAD"]).ok()?.trim() != head {
        return None;
    }
    Some(Checkout {
        root: run(ctx, &["git", "rev-parse", "--show-toplevel"])
            .ok()?
            .trim_end()
            .to_owned(),
        workspace: ctx.workspace_root().ok()?,
        changed: run(
            ctx,
            &["git", "diff", "--no-ext-diff", "--name-only", "-z", "HEAD"],
        )
        .ok()?,
    })
}

impl Thread {
    fn target(&self, local: Option<&Checkout>) -> Option<(String, u32)> {
        let local = local?;
        let line = self.line.filter(|n| *n > 0)?;
        if self.outdated
            || self.side != "RIGHT"
            || local.changed.split('\0').any(|p| p == self.path)
        {
            return None;
        }
        let full = format!("{}/{}", local.root, self.path);
        let path = full.strip_prefix(&local.workspace)?.strip_prefix('/')?;
        if path.len() > 400
            || path.contains(char::is_control)
            || path.contains('\\')
            || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return None;
        }
        Some((path.to_owned(), line))
    }

    fn choice(self, index: usize, local: Option<&Checkout>) -> (PickerItem, PickerAction) {
        let location = match self.line {
            Some(line) => format!("{}:{line}", clean(&self.path, 140)),
            None => clean(&self.path, 140),
        };
        let body: String = self
            .body
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        let body = &body[..body.floor_char_boundary(600)];
        let mut row = PickerItem::new(index.to_string(), location)
            .detail(format!("@{}", self.author), PickerTone::Info)
            .preview(body);
        let open = PickerAction::OpenUrl(self.url.clone());
        if let Some((path, line)) = self.target(local) {
            row = row
                .location(&path, Some(line))
                .action("View thread on GitHub", open);
            (row, PickerAction::open_file(path, Some(line)))
        } else {
            let label = if self.outdated { "Outdated" } else { "GitHub" };
            (row.detail(label, PickerTone::Neutral), open)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_jump_to_current_unchanged_files_inside_the_workspace() {
        let local = Checkout {
            root: "/work".into(),
            workspace: "/work/src".into(),
            changed: "src/dirty.go\0".into(),
        };
        let mut t = Thread {
            path: "src/lib.go".into(),
            line: Some(4),
            side: "RIGHT".into(),
            outdated: false,
            author: String::new(),
            url: String::new(),
            body: String::new(),
        };
        assert_eq!(t.target(Some(&local)), Some(("lib.go".into(), 4)));
        assert!(t.target(None).is_none());
        t.outdated = true;
        assert!(t.target(Some(&local)).is_none());
        t.outdated = false;
        t.side = "LEFT".into();
        assert!(t.target(Some(&local)).is_none());
        t.side = "RIGHT".into();
        for path in ["src/dirty.go", "src/../other.go", "src2/private.go"] {
            t.path = path.into();
            assert!(t.target(Some(&local)).is_none());
        }
    }
}

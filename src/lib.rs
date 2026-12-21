mod status;

use std::num::NonZeroU32;

use mitos_plugin::{PickerAction, PickerContext, PickerItem, Plugin, Result};
use serde::Deserialize;

use status::{CHECK_COUNTS, Status};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    repository: Option<String>,
    limit: Option<NonZeroU32>,
}

impl Settings {
    fn list_options(&self, args: &[String]) -> Vec<String> {
        let limit = self.limit.map_or(50, NonZeroU32::get);
        let mut options = vec![format!("--limit={limit}")];
        if let Some(repo) = args.first().or(self.repository.as_ref()) {
            options.push(format!("--repo={repo}"));
        }
        options
    }
}

fn setup(editor: &mut Plugin) {
    let issues = editor.picker(
        "issues",
        |ctx, args, query| search(ctx, "issue", args, query),
        open_in_browser,
    );
    editor
        .command("issues", "Browse GitHub issues", move |ctx, args| {
            ctx.open_picker(&issues, "GitHub Issues", args)
        })
        .optional("repository");

    let pull_requests = editor.picker(
        "pull-requests",
        |ctx, args, query| search(ctx, "pr", args, query),
        open_in_browser,
    );
    editor
        .command(
            "pull-requests",
            "Browse GitHub pull requests",
            move |ctx, args| ctx.open_picker(&pull_requests, "GitHub Pull Requests", args),
        )
        .optional("repository");
}

mitos_plugin::export!(setup);

fn search(
    ctx: &PickerContext,
    kind: &str,
    args: &[String],
    query: &str,
) -> Result<Vec<PickerItem>> {
    let query = query.trim();
    let search = format!("--search={query}");
    let options = ctx.settings::<Settings>()?.list_options(args);
    let mut argv = vec!["gh", kind, "list"];
    argv.extend(options.iter().map(String::as_str));
    if kind == "pr" {
        argv.extend([
            "--json=number,title,state,url,isDraft,statusCheckRollup,reviewDecision",
            "--jq",
            CHECK_COUNTS,
        ]);
    } else {
        argv.push("--json=number,title,state,url");
    }
    if !query.is_empty() {
        argv.extend(["--state=all", &search]);
    }

    let output = ctx.run_process(&argv)?;
    if output.exit_code != Some(0) {
        let detail = output.stderr.lines().find(|line| !line.trim().is_empty());
        return Err(detail
            .unwrap_or("GitHub CLI failed to list results")
            .to_owned());
    }
    let records: Vec<GitHubItem> = serde_json::from_str(&output.stdout)
        .map_err(|error| format!("reading GitHub results: {error}"))?;
    Ok(records.into_iter().map(GitHubItem::into_row).collect())
}

fn open_in_browser(_: &PickerContext, _: &[String], url: &str) -> Result<Option<PickerAction>> {
    Ok(Some(PickerAction::OpenUrl(url.to_owned())))
}

#[derive(Deserialize)]
struct GitHubItem {
    number: u64,
    title: String,
    state: String,
    url: String,
    #[serde(flatten)]
    status: Status,
}

impl GitHubItem {
    fn into_row(self) -> PickerItem {
        let title = self.title.split_whitespace().collect::<Vec<_>>().join(" ");
        PickerItem {
            id: self.url,
            label: format!("#{} {title}", self.number),
            details: self.status.details(&self.state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_fifty_results_in_the_current_repository() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.list_options(&[]), ["--limit=50"]);
    }

    #[test]
    fn explicit_repository_overrides_the_configured_default() {
        let settings: Settings =
            serde_json::from_str(r#"{"repository":"mitos-editor/mitos","limit":25}"#).unwrap();
        assert_eq!(
            settings.list_options(&[]),
            ["--limit=25", "--repo=mitos-editor/mitos"]
        );
        assert_eq!(
            settings.list_options(&["owner/other".into()]),
            ["--limit=25", "--repo=owner/other"]
        );
    }

    #[test]
    fn limit_must_be_a_positive_integer() {
        for value in ["0", "-1", "2.5"] {
            assert!(serde_json::from_str::<Settings>(&format!(r#"{{"limit":{value}}}"#)).is_err());
        }
    }
}

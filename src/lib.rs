mod commands;
mod pull_request;
mod references;
mod status;

use std::num::NonZeroU32;

use mitos_plugin::{
    Arg, Page, PickerAction, PickerContext, PickerItem, PickerOptions, PickerSelection, Plugin,
    Preview, Result,
};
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
    references::register(editor);
    commands::register(editor);
    pull_request::register(editor);
    let repositories = editor.completer("repositories", |ctx, _| {
        let default = ctx.settings::<Settings>()?.repository;
        let last = ctx.storage().workspace().get::<String>("last-repository")?;
        Ok(suggestions(default, last))
    });
    for (name, kind, title) in [
        ("issues", "issue", "GitHub Issues"),
        ("pull-requests", "pr", "GitHub Pull Requests"),
    ] {
        let picker = editor
            .picker(
                name,
                move |ctx, args, query| search(ctx, kind, args, query.text),
                open_in_browser,
            )
            .columns(["author"]);
        editor
            .command(name, &format!("Browse {title}"), move |ctx, args| {
                if let Some(repo) = args.get("repository") {
                    ctx.storage().workspace().set("last-repository", repo)?;
                }
                ctx.ui().open_picker(
                    &picker,
                    PickerOptions::new(title).preview(Preview::Syntax("markdown".into())),
                    args.positionals(),
                )
            })
            .optional(Arg::new("repository").complete(&repositories));
    }
}

fn suggestions(default: Option<String>, last: Option<String>) -> Vec<String> {
    let mut repos: Vec<_> = last.into_iter().chain(default).collect();
    repos.dedup();
    repos
}

mitos_plugin::export!(setup);

fn search(ctx: &PickerContext, kind: &str, args: &[String], query: &str) -> Result<Page> {
    if !ctx.process().executable_exists("gh")? {
        return Err("Install the GitHub CLI and sign in with gh auth login".into());
    }
    let query = query.trim();
    let search = format!("--search={query}");
    let options = ctx.settings::<Settings>()?.list_options(args);
    let mut argv = vec!["gh", kind, "list"];
    argv.extend(options.iter().map(String::as_str));
    let fields = "--json=number,title,state,url,author,body";
    // Trim descriptions before they cross the process output limit.
    let preview = r#"map(.body = ((.body // "")[:400]))"#;
    let pr_fields = format!("{fields},isDraft,statusCheckRollup,reviewDecision");
    let pr_filter = format!("{preview} | {CHECK_COUNTS}");
    if kind == "pr" {
        argv.extend([pr_fields.as_str(), "--jq", pr_filter.as_str()]);
    } else {
        argv.extend([fields, "--jq", preview]);
    }
    if !query.is_empty() {
        argv.extend(["--state=all", &search]);
    }

    let output = ctx.process().run(&argv)?;
    if output.exit_code != Some(0) {
        let detail = output.stderr.lines().find(|line| !line.trim().is_empty());
        return Err(detail
            .unwrap_or("GitHub CLI failed to list results")
            .to_owned());
    }
    let records: Vec<GitHubItem> = serde_json::from_str(&output.stdout)
        .map_err(|error| format!("reading GitHub results: {error}"))?;
    // A missing session cache must not prevent the picker from opening.
    let _ = references::remember(ctx, &records);
    Ok(Page::new(records.into_iter().map(GitHubItem::into_row)))
}

fn open_in_browser(_: &PickerContext, row: &PickerSelection) -> Result<Option<PickerAction>> {
    Ok(Some(PickerAction::OpenUrl(row.id.clone())))
}

#[derive(Deserialize)]
struct GitHubItem {
    number: u64,
    title: String,
    state: String,
    url: String,
    author: Option<Author>,
    body: String,
    #[serde(flatten)]
    status: Status,
}

#[derive(Deserialize)]
struct Author {
    login: String,
}

impl GitHubItem {
    fn into_row(self) -> PickerItem {
        let title = self.title.split_whitespace().collect::<Vec<_>>().join(" ");
        let author = self.author.map(|a| a.login).unwrap_or_default();
        let body = self.body.replace(
            |c: char| c.is_control() && !matches!(c, '\n' | '\t' | '\r'),
            "",
        );
        let mut row = PickerItem::new(&self.url, format!("#{} {title}", self.number))
            .column(author)
            .preview(body)
            .action("Copy URL", PickerAction::Copy(self.url));
        row.details = self.status.details(&self.state);
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_the_last_repository_first_without_repeating_the_default() {
        let repo = || Some("owner/repo".to_owned());
        assert_eq!(suggestions(repo(), repo()), ["owner/repo"]);
        assert_eq!(
            suggestions(repo(), Some("other/repo".into())),
            ["other/repo", "owner/repo"]
        );
    }

    #[test]
    fn builds_a_complete_row_even_for_a_deleted_author() {
        let item: GitHubItem = serde_json::from_str(
            r#"{
            "number": 123, "url": "https://github.com/owner/repo/issues/123",
            "title": "Multi\nline", "state": "OPEN", "author": null, "body": "Hello\u0000\nworld"
        }"#,
        )
        .unwrap();
        let row = item.into_row();
        assert_eq!(row.label, "#123 Multi line");
        assert_eq!(row.cells, [""]);
        assert_eq!(row.preview.as_deref(), Some("Hello\nworld"));
        assert_eq!(row.actions[0].0, "Copy URL");
        assert!(!row.details.is_empty());
    }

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

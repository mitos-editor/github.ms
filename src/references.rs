use super::{GitHubItem, Settings};
use mitos_plugin::{
    DocumentLink, Event, PickerContext, Plugin, ProviderContext, Result, TextObject,
};
use std::collections::BTreeMap;
use std::ops::Range;

struct Reference {
    span: Range<u32>,
    digits: Range<u32>,
    repository: Option<String>,
    number: u64,
}

impl Reference {
    fn url(&self) -> Option<String> {
        let repo = self.repository.as_ref()?;
        Some(format!("https://github.com/{repo}/issues/{}", self.number))
    }
}

pub(super) fn valid_repo(s: &str) -> bool {
    let Some((owner, repo)) = s.split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && owner.len() <= 39
        && owner
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && !matches!(repo, "" | "." | "..")
        && repo.len() <= 100
        && repo
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
}

// Scan Markdown prose. Mitos positions count characters, not UTF-8 bytes.
fn references(text: &str, default: Option<&str>) -> Vec<Reference> {
    let mut result = Vec::new();
    let mut offset = 0;
    let mut fence = None;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.chars().count() as u32;
        let trimmed = line.trim_start();
        if let Some(marker) = ["```", "~~~"].into_iter().find(|x| trimmed.starts_with(x)) {
            if fence.is_none() {
                fence = Some(marker);
            } else if fence == Some(marker) {
                fence = None;
            }
            continue;
        }
        if fence.is_some() || line.starts_with("    ") {
            continue;
        }
        let mut token = 0;
        let mut in_code = false;
        for (pos, (i, c)) in (start..).zip(line.char_indices()) {
            if c == '`' {
                in_code = !in_code;
            }
            if c == '#' && !in_code {
                let left = &line[token..i];
                let rest = &line[i + 1..];
                let len = rest.bytes().take_while(u8::is_ascii_digit).count();
                if (left.is_empty() || valid_repo(left))
                    && !rest[len..].starts_with(|ch: char| ch.is_alphanumeric() || ch == '_')
                    && let Ok(number) = rest[..len].parse::<u64>()
                    && number > 0
                {
                    let end = pos + 1 + len as u32;
                    result.push(Reference {
                        span: pos - left.len() as u32..end,
                        digits: pos + 1..end,
                        // Selection needs only the spans, even while Git is resolving the origin.
                        repository: if left.is_empty() {
                            default.filter(|repo| valid_repo(repo)).map(str::to_owned)
                        } else {
                            Some(left.to_owned())
                        },
                        number,
                    });
                    if result.len() == 1024 {
                        return result;
                    }
                }
            }
            if c.is_whitespace() || "([>{\"'*,;:".contains(c) {
                token = i + c.len_utf8();
            }
        }
    }
    result
}

fn github_origin(url: &str) -> Option<&str> {
    let url = url.trim().trim_end_matches('/');
    let path = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .into_iter()
    .find_map(|prefix| url.strip_prefix(prefix))?;
    let repo = path.strip_suffix(".git").unwrap_or(path);
    valid_repo(repo).then_some(repo)
}

fn document_refs(ctx: &ProviderContext) -> Result<Vec<Reference>> {
    let settings = ctx.settings::<Settings>()?;
    let Ok(text) = ctx.document().contents() else {
        return Ok(vec![]);
    };
    let repo = match settings.repository {
        Some(repo) => Some(repo),
        None => {
            let root = ctx.workspace_root()?;
            ctx.storage()
                .session()
                .get::<(String, Option<String>)>("origin")?
                .filter(|(dir, _)| *dir == root)
                .and_then(|(_, repo)| repo)
        }
    };
    Ok(references(&text, repo.as_deref()))
}

type Titles = BTreeMap<String, String>;

// Keep only recent picker results in memory. Hovers never run gh or contact GitHub.
pub(super) fn remember(ctx: &PickerContext, records: &[GitHubItem]) -> Result<()> {
    let mut titles = Titles::new();
    for row in records.iter().take(40) {
        let Some(path) = row.url.strip_prefix("https://github.com/") else {
            continue;
        };
        let Some((repo, _)) = path
            .rsplit_once("/pull/")
            .or_else(|| path.rsplit_once("/issues/"))
        else {
            continue;
        };
        if !valid_repo(repo) {
            continue;
        }
        let title: String = row
            .title
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        let key = format!("{}#{}", repo.to_ascii_lowercase(), row.number);
        titles.insert(key, format!("{} · {title}", row.state));
    }
    ctx.storage()
        .session()
        .set("recent-titles", &(ctx.workspace_root()?, titles))
}

pub(super) fn register(editor: &mut Plugin) {
    // Providers only read cached values. Resolve short references locally
    // when a Markdown document opens, without running a process on hover.
    editor
        .on(Event::DocumentOpen, |ctx, _| {
            if ctx.settings::<Settings>()?.repository.is_some() {
                return Ok(());
            }
            let root = ctx.workspace_root()?;
            let repo = ctx
                .process()
                .and_then(|p| {
                    p.run(&["git", "-C", &root, "remote", "get-url", "origin"])
                        .ok()
                })
                .filter(|output| output.exit_code == Some(0))
                .and_then(|output| github_origin(&output.stdout).map(str::to_owned));
            ctx.storage().session().set("origin", &(root, repo))
        })
        .name("repository")
        .language("markdown");

    editor.document_links("markdown", |ctx| {
        Ok(document_refs(ctx)?
            .into_iter()
            .filter_map(|r| Some(DocumentLink::new(r.span.clone(), r.url()?)))
            .collect())
    });
    editor.text_object("markdown", 'i', |ctx| {
        Ok(document_refs(ctx)?
            .into_iter()
            .map(|r| TextObject::new(r.digits, r.span))
            .collect())
    });
    editor.hover("markdown", |ctx, pos| {
        let at = ctx.document().offset(pos)?;
        let Some(r) = document_refs(ctx)?
            .into_iter()
            .find(|r| r.span.contains(&at))
        else {
            return Ok(None);
        };
        let Some(repository) = r.repository else {
            return Ok(None);
        };
        let label = format!("{repository}#{}", r.number);
        let mut message = label.clone();
        if let Some((workspace, titles)) = ctx
            .storage()
            .session()
            .get::<(String, Titles)>("recent-titles")?
            && workspace == ctx.workspace_root()?
            && let Some(title) = titles.get(&label.to_ascii_lowercase())
        {
            message.push_str(&format!("\n{title}"));
        }
        Ok(Some(format!(
            "{message}\ngf opens GitHub · mii selects the number · mai selects the reference"
        )))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_remembers_github_repository_names() {
        for url in [
            "https://github.com/org/repo.git\n",
            "git@github.com:org/repo.git",
            "ssh://git@github.com/org/repo",
        ] {
            assert_eq!(github_origin(url), Some("org/repo"));
        }
        for url in [
            "https://other.example/org/repo",
            "https://github.com/org/../repo",
            "https://user@github.com/org/repo.git",
        ] {
            assert_eq!(github_origin(url), None);
        }
    }

    #[test]
    fn unicode_crlf_and_qualified_references() {
        let text = "é 🌱 #42\r\nSee (org/x.y#9).";
        let refs = references(text, Some("team/project"));
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].span, 4..7);
        assert_eq!(refs[0].digits, 5..7);
        assert_eq!(refs[1].span, 14..23);
        assert_eq!(
            refs[1].url().unwrap(),
            "https://github.com/org/x.y/issues/9"
        );
    }
    #[test]
    fn short_references_are_selectable_before_the_origin_is_known() {
        let refs = references("See #123", None);
        assert_eq!(refs[0].span, 4..8);
        assert_eq!(refs[0].digits, 5..8);
        assert!(refs[0].url().is_none());
        let refs = references("See #123", Some("org/repo"));
        assert_eq!(
            refs[0].url().unwrap(),
            "https://github.com/org/repo/issues/123"
        );
    }

    #[test]
    fn ignores_code_and_unrelated_hashes() {
        assert!(references("`repo/name#2`\n```\nx/y#1\n```\n", None).is_empty());
        assert!(
            references(
                "#0 bad#32 #12abc \\#13 a/../b#4 https://x/y#3",
                Some("org/repo")
            )
            .is_empty()
        );
    }
}

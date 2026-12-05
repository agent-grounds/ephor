//! A refresh narrowed below its projects, to one source or to one capability
//! of one source (§FS-011-command-line.9.2), or to one branch's pull requests
//! (§FS-011-command-line.9.2.1).
//!
//! Everything here is decided **before any data call**: which binding each
//! selected project asks, and every refusal — the flags on their own, a source
//! nothing binds, a source with nothing finer to ask, a site binding, and a
//! capability no block declares. The last needs each block's `capabilities`
//! probe, which is not a data call, and the probes are kept so the fetch that
//! follows asks each block once.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::{registry_error, Result};
use crate::feed::config::{ProjectFeedConfig, StatusConfig};
use crate::feed::refresh::Ask;
use crate::forge::{Capabilities, FETCHES};

/// Where one selected project's narrowed refresh is answered from
/// (§FS-001-forge-interface.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    /// The project binds the source itself.
    Own,
    /// It does not, and the site does: asked once, placed everywhere.
    Site,
    /// Neither does: the project is skipped, and named.
    Unbound,
}

/// What a narrowed run asks, resolved for every selected project.
#[derive(Debug, Default)]
pub struct Narrowing {
    pub source: String,
    /// The one capability, under `--only`.
    pub only: Option<&'static str>,
    /// Each selected project, in the order selected, and where it is asked.
    pub projects: Vec<(String, Binding)>,
    /// Under `--only` or `--branch`, each project's own blocks of the source
    /// or sources asked, probed: the declaration, or why it could not be read.
    pub probes: BTreeMap<String, Vec<std::result::Result<Capabilities, String>>>,
    /// Under `--branch`, the head whose pull requests are asked
    /// (§FS-011-command-line.9.2.1).
    pub head: Option<String>,
    /// Under `--branch`, the forges asked: the one `--source` names, or each
    /// the project binds itself that declared `pull_requests_by_head`.
    pub sources: Vec<String>,
    /// Under `--branch` without `--source`, each forge the project binds
    /// that did not declare it, named and not asked.
    pub unasked: Vec<String>,
}

impl Narrowing {
    /// Whether the site's binding of the source is asked.
    pub fn asks_the_site(&self) -> bool {
        self.projects
            .iter()
            .any(|(_, binding)| *binding == Binding::Site)
    }

    /// The selected projects neither binding reaches.
    pub fn skipped(&self) -> Vec<&str> {
        self.projects
            .iter()
            .filter(|(_, binding)| *binding == Binding::Unbound)
            .map(|(project, _)| project.as_str())
            .collect()
    }

    pub fn binding(&self, project: &str) -> Binding {
        self.projects
            .iter()
            .find(|(selected, _)| selected == project)
            .map(|(_, binding)| *binding)
            .unwrap_or(Binding::Unbound)
    }

    /// What a project that binds the source itself is asked: the source
    /// whole, or its one capability with the declarations already probed.
    /// None where the project is asked through the site's binding, or skipped
    /// (§FS-011-command-line.9.2). The command line and the feed screen both
    /// ask through this, so one request reads the same from either.
    pub fn ask(&self, project: &str) -> Option<Ask<'_>> {
        if self.binding(project) != Binding::Own {
            return None;
        }
        let probes = self
            .probes
            .get(project)
            .map(Vec::as_slice)
            .unwrap_or_default();
        Some(match (&self.head, self.only) {
            (Some(head), _) => Ask::Head {
                sources: &self.sources,
                head,
                probes,
            },
            (None, None) => Ask::Source(&self.source),
            (None, Some(capability)) => Ask::Capability {
                source: &self.source,
                capability,
                probes,
            },
        })
    }
}

/// The capability `--only` names, refused unless it is one of the five fetch
/// subcommands (§FS-011-command-line.9.2 refusals 1 and 2).
pub fn only(source: Option<&str>, only: Option<&str>) -> Result<Option<&'static str>> {
    let Some(only) = only else {
        return Ok(None);
    };
    if source.is_none() {
        return Err(registry_error(format!(
            "`--only {only}` narrows one source and needs `--source NAME` to say which."
        )));
    }
    FETCHES
        .into_iter()
        .find(|fetch| *fetch == only)
        .map(Some)
        .ok_or_else(|| {
            registry_error(format!(
                "`--only {only}` names no fetch capability; `--only` takes one of {}.",
                FETCHES.join(", ")
            ))
        })
}

/// Resolve `--source` (and `--only`) for every selected project, refusing
/// before any data call (§FS-011-command-line.9.2).
pub fn resolve(
    config: &StatusConfig,
    selected: &[(&String, &ProjectFeedConfig)],
    source: &str,
    only: Option<&'static str>,
) -> Result<Narrowing> {
    // Discovered stores are read by plain refresh (§FS-011-command-line.9.2).
    if crate::seams::tasks::Kind::parse(source).is_some() {
        return Err(registry_error(format!(
            "'{source}' is a task store, discovered rather than bound; it cannot be selected \
             by `--source`, with or without `--only`. A plain `ephor refresh` reads it."
        )));
    }
    // Refusal 6, by name: nothing binds ephor's own reading of the monitors
    // (§FS-021-monitors.17.4).
    if source == crate::monitors::watch::SLOT {
        return Err(registry_error(format!(
            "'{source}' is ephor's own reading of each project's monitors, and nothing binds \
             it; `--source` cannot name it. A plain `ephor refresh` reads the due monitors, \
             and `ephor refresh --monitors-now` reads every one now."
        )));
    }
    // Refusal 3, by name: ephor's own providers have one
    // history, their whole answer.
    if let Some(only) = only {
        if crate::feed::providers::built_in(source) {
            return Err(registry_error(format!(
                "`--only {only}` asks one capability of a forge reached out of process; \
                 '{source}' is a native provider, whose answer is one history with nothing \
                 finer to ask. `--source {source}` alone refreshes it."
            )));
        }
    }
    let projects: Vec<(String, Binding)> = selected
        .iter()
        .map(|(project, project_config)| {
            let sources = crate::feed::providers::Sources {
                project: (*project).clone(),
                own: project_config.providers.clone(),
                site: config.sources.clone(),
            };
            let binding = match sources.find(source) {
                Some((_, "")) => Binding::Site,
                Some(_) => Binding::Own,
                None => Binding::Unbound,
            };
            ((*project).clone(), binding)
        })
        .collect();
    // Refusal 6.
    if projects
        .iter()
        .all(|(_, binding)| *binding == Binding::Unbound)
    {
        return Err(registry_error(format!(
            "No selected project and not the site binds a source named '{source}'."
        )));
    }
    let mut narrowing = Narrowing {
        source: source.to_string(),
        only,
        projects,
        ..Narrowing::default()
    };
    let Some(only) = only else {
        return Ok(narrowing);
    };
    // Refusal 4: a site source is placed on the combined evidence of every
    // capability's reports, so one capability alone could misplace a subject.
    if let Some((project, _)) = narrowing
        .projects
        .iter()
        .find(|(_, binding)| *binding == Binding::Site)
    {
        return Err(registry_error(format!(
            "'{source}' reaches '{project}' through the site's binding, which is placed on the \
             evidence of its whole answer; `--only {only}` is refused there. \
             `--source {source}` alone refreshes it whole."
        )));
    }
    // Refusal 5 needs the declarations: every own block probed, at once.
    let owned: Vec<(&String, Vec<&Value>)> = selected
        .iter()
        .filter(|(project, _)| narrowing.binding(project) == Binding::Own)
        .map(|(project, project_config)| {
            let blocks = project_config
                .providers
                .iter()
                .filter(|block| block.get("provider").and_then(Value::as_str) == Some(source))
                .collect();
            (*project, blocks)
        })
        .collect();
    narrowing.probes = probe_all(&owned);
    let mut probes = narrowing.probes.values().flatten();
    let read: Vec<&Capabilities> = narrowing
        .probes
        .values()
        .flatten()
        .filter_map(|probe| probe.as_ref().ok())
        .collect();
    // A probe that failed is a fetch failure, not a refusal: whether that
    // block declares the capability is not known.
    if probes.all(|probe| probe.is_ok()) && !read.iter().any(|caps| caps.fetches().contains(&only))
    {
        return Err(registry_error(format!(
            "'{source}' declares no {only}: none of its blocks answers `{only}` \
             (it declares {}).",
            match read.first().map(|caps| caps.fetches()) {
                Some(fetches) if !fetches.is_empty() => fetches.join(", "),
                _ => "no fetch capability".to_string(),
            }
        )));
    }
    Ok(narrowing)
}

/// Every block of each project probed at once, in the order given.
fn probe_all(
    owned: &[(&String, Vec<&Value>)],
) -> BTreeMap<String, Vec<std::result::Result<Capabilities, String>>> {
    std::thread::scope(|scope| {
        let jobs: Vec<_> = owned
            .iter()
            .map(|(project, blocks)| {
                let probes: Vec<_> = blocks
                    .iter()
                    .map(|block| scope.spawn(move || probe(block)))
                    .collect();
                ((*project).clone(), probes)
            })
            .collect();
        jobs.into_iter()
            .map(|(project, probes)| {
                let probed = probes
                    .into_iter()
                    .map(|job| {
                        job.join()
                            .unwrap_or_else(|_| Err("the probe panicked".to_string()))
                    })
                    .collect();
                (project, probed)
            })
            .collect()
    })
}

/// What `--branch` cannot stand beside, refused before anything is read
/// (§FS-011-command-line.9.2.1 refusal 2): `--only`, since `--branch`
/// already names the one capability it asks, and `--monitors-now`, since a
/// narrowed run reads no monitor.
pub fn branch_flags(head: Option<&str>, only: Option<&str>, monitors_now: bool) -> Result<()> {
    let Some(head) = head else {
        return Ok(());
    };
    if let Some(only) = only {
        return Err(registry_error(format!(
            "`--only {only}` beside `--branch {head}`: `--branch` already asks the one \
             capability it can, {head}'s pull requests, their threads and gate. Drop `--only`."
        )));
    }
    if monitors_now {
        return Err(registry_error(format!(
            "`--monitors-now` beside `--branch {head}`: a refresh of {head}'s pull requests, \
             their threads and gate reads no monitor. Drop one or the other."
        )));
    }
    Ok(())
}

/// Whether a forge's blocks, as probed, may be asked one head's pull
/// requests: no block read to answer `pull-requests` without declaring
/// `pull_requests_by_head`, and some block declaring it, or probed and failed —
/// a probe that failed is a fetch failure, not a refusal
/// (§FS-011-command-line.9.2.1 refusal 5).
fn by_head(probes: &[&std::result::Result<Capabilities, String>]) -> bool {
    let read = probes.iter().filter_map(|probe| probe.as_ref().ok());
    read.clone()
        .all(|caps| !caps.pull_requests || caps.pull_requests_by_head)
        && (read.clone().any(|caps| caps.pull_requests_by_head)
            || probes.iter().any(|probe| probe.is_err()))
}

/// Resolve `--branch` for the one selected project: which forges are asked
/// one head's pull requests, each block probed, refusing before any data call
/// (§FS-011-command-line.9.2.1). `all` is a run that named no project, which
/// selects every configured one rather than one.
pub fn branch(
    config: &StatusConfig,
    selected: &[(&String, &ProjectFeedConfig)],
    all: bool,
    source: Option<&str>,
    head: &str,
) -> Result<Narrowing> {
    let asks = format!("{head}'s pull requests, their threads and gate");
    // Refusal 1.
    let [(project, project_config)] = selected else {
        return Err(registry_error(format!(
            "`--branch {head}` asks one project's {asks}; the run selects {}. Name one \
             project: `ephor refresh <project> --branch {head}`.",
            match selected.len() {
                0 => "no project".to_string(),
                count => format!("{count} projects"),
            }
        )));
    };
    if all {
        return Err(registry_error(format!(
            "`--branch {head}` asks one project's {asks}, and the run named none, which selects \
             every configured project. Name one project: `ephor refresh {project} --branch {head}`."
        )));
    }
    let forge = |name: &str| {
        !crate::feed::providers::built_in(name)
            && crate::seams::tasks::Kind::parse(name).is_none()
            && name != crate::monitors::watch::SLOT
    };
    let mut narrowing = match source {
        Some(source) => {
            // Refusal 4, a native provider; a task store and ephor's own
            // monitor reading are refused by `resolve`, by name.
            if crate::feed::providers::built_in(source) && source != crate::monitors::watch::SLOT {
                return Err(registry_error(format!(
                    "'{source}' is a native provider; `--branch {head}` asks {asks} only of a \
                     forge reached out of process that declared `pull_requests_by_head`. \
                     `--source {source}` alone refreshes it."
                )));
            }
            let narrowing = resolve(config, selected, source, None)?;
            // Refusal 3.
            if narrowing.binding(project) == Binding::Site {
                return Err(registry_error(format!(
                    "'{source}' reaches '{project}' through the site's binding, which is asked \
                     once for every project and placed on its whole answer; `--branch {head}` \
                     asks {asks} only of a forge the project binds itself."
                )));
            }
            narrowing
        }
        None => Narrowing {
            projects: vec![((*project).clone(), Binding::Own)],
            ..Narrowing::default()
        },
    };
    let names: Vec<&str> = match source {
        Some(source) => vec![source],
        None => crate::feed::age::bound(project_config)
            .into_iter()
            .filter(|name| forge(name))
            .collect(),
    };
    let blocks: Vec<&Value> = project_config
        .providers
        .iter()
        .filter(|block| {
            block
                .get("provider")
                .and_then(Value::as_str)
                .is_some_and(|name| names.contains(&name))
        })
        .collect();
    let probed = probe_all(&[(*project, blocks.clone())])
        .remove(*project)
        .unwrap_or_default();
    let of = |name: &str| -> Vec<&std::result::Result<Capabilities, String>> {
        blocks
            .iter()
            .zip(&probed)
            .filter(|(block, _)| block.get("provider").and_then(Value::as_str) == Some(name))
            .map(|(_, probe)| probe)
            .collect()
    };
    let (asked, unasked): (Vec<&str>, Vec<&str>) =
        names.iter().partition(|name| by_head(&of(name)));
    if let (Some(source), []) = (source, asked.as_slice()) {
        // Refusal 5.
        let declared: Vec<String> = of(source)
            .into_iter()
            .filter_map(|probe| probe.as_ref().ok())
            .map(|caps| caps.fetches().join(", "))
            .collect();
        return Err(registry_error(format!(
            "'{source}' cannot be asked {asks} alone: it has a block that answers \
             `pull-requests` without declaring `pull_requests_by_head` (its blocks declare {}). \
             Only a forge every block of which filters by head is asked one branch's pull \
             requests.",
            declared
                .iter()
                .map(|fetches| format!("[{fetches}]"))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    if asked.is_empty() {
        // Refusal 6.
        return Err(registry_error(format!(
            "No forge '{project}' binds itself declares `pull_requests_by_head`, so none can be \
             asked {asks}{}.",
            match names.is_empty() {
                true => " (it binds no forge reached out of process)".to_string(),
                false => format!(" (it binds {})", names.join(", ")),
            }
        )));
    }
    narrowing.head = Some(head.to_string());
    narrowing.source = source.unwrap_or_default().to_string();
    narrowing.sources = asked.iter().map(|name| name.to_string()).collect();
    narrowing.unasked = unasked.iter().map(|name| name.to_string()).collect();
    narrowing.probes = BTreeMap::from([(
        (*project).clone(),
        blocks
            .iter()
            .zip(probed)
            .filter(|(block, _)| {
                block
                    .get("provider")
                    .and_then(Value::as_str)
                    .is_some_and(|name| asked.contains(&name))
            })
            .map(|(_, probe)| probe)
            .collect(),
    )]);
    Ok(narrowing)
}

/// One block's `capabilities` probe, the way a fetch would make it: a
/// declaration of nothing is the failure a fetch reads it as.
fn probe(block: &Value) -> std::result::Result<Capabilities, String> {
    let provider =
        crate::feed::providers::forge::ForgeProvider::external(block).map_err(|err| err.0)?;
    match provider.probe().map_err(|err| err.0)? {
        nothing if nothing == Capabilities::default() => Err(format!(
            "{source} declared no capabilities — is it answering `capabilities` with JSON?",
            source = block.get("provider").and_then(Value::as_str).unwrap_or("")
        )),
        declared => Ok(declared),
    }
}

#[cfg(test)]
#[path = "narrow_tests.rs"]
mod tests;

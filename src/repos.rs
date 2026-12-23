//! The list of build projects the launcher knows: two built in, plus any the user adds from Discover.
//! Kept as a small global so worker threads can look a project up by index.

use std::sync::{Arc, OnceLock, RwLock};

pub struct Repo {
    pub id: String,
    pub owner: String,
    pub repo: String,
    pub title: String,
    pub tagline: String,
    /// Program names to look for after an install. Empty means "the biggest .exe it ships".
    pub exes: Vec<String>,
    pub builtin: bool,
}

/// Where a project lives. The config keeps GitHub owners as plain names and the others as "gitlab:name" or
/// "codeberg:name". Only these three public hosts exist: each has its own takedown process.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Host {
    GitHub,
    GitLab,
    Codeberg,
}

impl Host {
    pub fn name(self) -> &'static str {
        match self {
            Host::GitHub => "GitHub",
            Host::GitLab => "GitLab",
            Host::Codeberg => "Codeberg",
        }
    }

    pub fn domain(self) -> &'static str {
        match self {
            Host::GitHub => "github.com",
            Host::GitLab => "gitlab.com",
            Host::Codeberg => "codeberg.org",
        }
    }
}

pub fn split_owner(owner: &str) -> (Host, &str) {
    match owner.split_once(':') {
        Some(("gitlab", n)) => (Host::GitLab, n),
        Some(("codeberg", n)) => (Host::Codeberg, n),
        _ => (Host::GitHub, owner),
    }
}

impl Repo {
    pub fn host(&self) -> Host {
        split_owner(&self.owner).0
    }

    pub fn web_url(&self) -> String {
        let (h, o) = split_owner(&self.owner);
        format!("https://{}/{o}/{}", h.domain(), self.repo)
    }
}

/// A pasted project link ("https://codeberg.org/name/project") as the (owner, repo) pair the launcher stores.
pub fn parse_link(link: &str) -> Option<(String, String)> {
    let l = link.trim();
    let l = l.strip_prefix("https://").unwrap_or(l);
    let l = l.strip_prefix("www.").unwrap_or(l);
    let mut parts = l.split(['?', '#']).next()?.trim_end_matches('/').split('/');
    let (domain, owner, repo) = (parts.next()?.to_lowercase(), parts.next()?, parts.next()?);
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    let plain = |s: &str| safe_part(s) && !s.starts_with('-') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if !plain(owner) || !plain(repo) {
        return None;
    }
    let owner = match domain.as_str() {
        "github.com" => owner.to_string(),
        "gitlab.com" => format!("gitlab:{owner}"),
        "codeberg.org" => format!("codeberg:{owner}"),
        _ => return None,
    };
    Some((owner, repo.to_string()))
}

static LIST: OnceLock<RwLock<Vec<Arc<Repo>>>> = OnceLock::new();

/// Projects the user deleted this session. The list keeps its order (worker threads refer to it by index);
/// after a restart they are simply not loaded again.
static HIDDEN: RwLock<Vec<usize>> = RwLock::new(Vec::new());

pub fn hide(i: usize) {
    if let Ok(mut h) = HIDDEN.write() {
        h.push(i);
    }
}

pub fn hidden(i: usize) -> bool {
    HIDDEN.read().map(|h| h.contains(&i)).unwrap_or(false)
}

fn defaults() -> Vec<Arc<Repo>> {
    vec![
        Arc::new(Repo {
            id: "foxhound".into(),
            owner: "readmet3xt-lab".into(),
            repo: "foxhound".into(),
            title: "Foxhound".into(),
            tagline: "VIctory fork for NVIDIA RTX. DLSS Super Resolution, Frame Generation, native 1440p.".into(),
            exes: vec!["Foxhound.exe".into()],
            builtin: true,
        }),
        Arc::new(Repo {
            id: "victory-nvidia".into(),
            owner: "trustno1-coder".into(),
            repo: "VIctory-NVIDIA".into(),
            title: "VIctory NVIDIA".into(),
            tagline: "VIctory tuned for RTX. DLSS, frame generation 2x-6x, F1 settings menu, F3 stats.".into(),
            exes: vec!["victory.exe".into()],
            builtin: true,
        }),
    ]
}

fn list() -> &'static RwLock<Vec<Arc<Repo>>> {
    LIST.get_or_init(|| RwLock::new(defaults()))
}

pub fn len() -> usize {
    list().read().map(|l| l.len()).unwrap_or(0)
}

pub fn get(i: usize) -> Arc<Repo> {
    list().read().expect("repo list")[i].clone()
}

pub fn all() -> Vec<Arc<Repo>> {
    list().read().map(|l| l.clone()).unwrap_or_default()
}

pub fn index_of_id(id: &str) -> Option<usize> {
    list().read().ok()?.iter().enumerate()
        .position(|(i, r)| r.id == id && !hidden(i))
}

/// "owner/name", case-insensitive.
pub fn index_of_repo(owner_repo: &str) -> Option<usize> {
    let want = owner_repo.to_lowercase();
    list()
        .read()
        .ok()?
        .iter()
        .enumerate()
        .position(|(i, r)| !hidden(i) && format!("{}/{}", r.owner, r.repo).to_lowercase() == want)
}

/// A project needs a real "owner/name": its id and folders come from the name.
pub fn valid(owner: &str, repo: &str) -> bool {
    [owner, repo].iter().all(|s| safe_part(s.trim()) && !s.contains(['/', '\\']))
}

/// Whether `s` names one folder. An empty name would point at the folder that holds every project.
pub fn safe_part(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nameless_projects_are_refused() {
        assert!(!valid("", ""));
        assert!(!valid("owner", ""));
        assert!(!valid("owner", ".."));
        assert!(valid("owner", "name"));
        assert!(!safe_part(""));
        assert!(crate::extras::build_folders("").is_empty());
        assert_eq!(crate::extras::build_folders("larp").len(), 2);
    }

    #[test]
    fn links_from_the_three_hosts_only() {
        let p = |l| parse_link(l).map(|(o, r)| format!("{o}/{r}"));
        assert_eq!(p("https://github.com/a/b").as_deref(), Some("a/b"));
        assert_eq!(p("https://codeberg.org/a/b.git").as_deref(), Some("codeberg:a/b"));
        assert_eq!(p("gitlab.com/a/b/-/releases").as_deref(), Some("gitlab:a/b"));
        assert_eq!(p("https://git.example.org/a/b"), None);
        assert_eq!(p("https://gitlab.com.example.org/a/b"), None);
        assert_eq!(p("http://github.com/a/b"), None);
        assert_eq!(p("https://github.com/a/.."), None);
        assert_eq!(p("https://github.com/a"), None);
        assert_eq!(split_owner("codeberg:a"), (Host::Codeberg, "a"));
    }

    #[test]
    fn same_repository_name_gets_its_own_id() {
        let a = add("gamingwithhomie", "larp", "CNF", "");
        let b = add("larpcity", "larp", "LarpCity", "");
        assert_ne!(a, b);
        assert_ne!(get(a).id, get(b).id);
        assert_eq!(index_of_id(&get(b).id), Some(b));
    }
}

fn make_id(repo: &str) -> String {
    repo.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Adds a project (or returns the existing one) and gives back its index.
pub fn add(owner: &str, repo: &str, title: &str, tagline: &str) -> usize {
    if let Some(i) = index_of_repo(&format!("{owner}/{repo}")) {
        return i;
    }
    // added again after being deleted: bring the old entry back
    let want = format!("{owner}/{repo}").to_lowercase();
    if let Some(i) = all().iter().position(|r| format!("{}/{}", r.owner, r.repo).to_lowercase() == want) {
        if let Ok(mut h) = HIDDEN.write() {
            h.retain(|x| *x != i);
        }
        return i;
    }
    let mut l = list().write().expect("repo list");
    // two owners can publish a repository with the same name; each project needs its own folders and its own selection
    let mut id = make_id(repo);
    if l.iter().any(|r| r.id == id) {
        id = make_id(&format!("{owner}-{repo}"));
    }
    l.push(Arc::new(Repo {
        id,
        owner: owner.into(),
        repo: repo.into(),
        title: title.into(),
        tagline: tagline.chars().take(160).collect(),
        exes: Vec::new(),
        builtin: false,
    }));
    l.len() - 1
}

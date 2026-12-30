use crate::folder_picker::separators;
use crate::{FolderChoice, FolderName};

pub(crate) fn whole(path: &str) -> &str {
    let whole = path.trim_end_matches(separators(path));
    if whole.is_empty() { path } else { whole }
}

pub(crate) fn name_of(path: &str) -> &str {
    let whole = whole(path);
    let last = whole.rsplit(separators(path)).next();
    last.filter(|name| !name.is_empty()).unwrap_or(whole)
}

pub(crate) fn folder_of(path: &str) -> &str {
    let whole = whole(path);
    let above = &whole[..whole.len() - name_of(whole).len()];
    let cut = above.trim_end_matches(separators(path));
    let is_top = cut.is_empty() || (cut.ends_with(':') && cut.len() == 2);
    if is_top { above } else { cut }
}

pub(crate) fn inside(folder: &str, name: &str) -> String {
    let separators = separators(folder);
    if folder.ends_with(separators) {
        format!("{folder}{name}")
    } else {
        format!("{folder}{}{name}", separators[0])
    }
}

pub(crate) fn is_within(path: &str, folder: &str) -> bool {
    let (path, folder) = (whole(path), whole(folder));
    let separators = separators(folder);
    path.strip_prefix(folder).is_some_and(|below| {
        below.is_empty() || folder.ends_with(separators) || below.starts_with(separators)
    })
}

pub(crate) fn trail_from(root: &FolderChoice, path: &str) -> Vec<FolderChoice> {
    let mut trail = vec![root.clone()];
    let below = whole(path).strip_prefix(whole(&root.path));
    let names = below.unwrap_or_default().split(separators(path));
    for name in names.filter(|name| !name.is_empty()) {
        let above = trail.last().map_or("", |folder| folder.path.as_str());
        trail.push(FolderChoice {
            path: inside(above, name),
            name: FolderName::Named(name.to_owned()),
        });
    }
    trail
}

pub(crate) fn numbered(name: &str, number: u32) -> String {
    if number == 0 {
        return name.to_owned();
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => {
            format!("{} ({number}){}", &name[..dot], &name[dot..])
        }
        _ => format!("{name} ({number})"),
    }
}

pub(crate) fn unused(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut names = (0..).map(|number| numbered(name, number));
    names.find(|name| !is_taken(name)).unwrap_or_default()
}

pub(crate) fn from_home(path: &str, home: Option<&str>) -> String {
    match home {
        Some(home) if is_within(path, home) => {
            format!("~{}", &whole(path)[whole(home).len()..])
        }
        _ => path.to_owned(),
    }
}

pub(crate) fn is_file_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\\'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_taken_apart_the_way_its_host_writes_it() {
        for (path, folder, name) in [
            ("/home/ada/notes.md", "/home/ada", "notes.md"),
            ("/home/ada/", "/home", "ada"),
            ("/home", "/", "home"),
            (r"C:\work\a.txt", r"C:\work", "a.txt"),
            (r"C:\work", r"C:\", "work"),
        ] {
            assert_eq!((folder_of(path), name_of(path)), (folder, name));
            assert_eq!(inside(folder, name), whole(path));
        }
    }

    #[test]
    fn a_folder_with_a_similar_name_is_not_inside() {
        assert!(is_within("/home/ada/a", "/home/ada"));
        assert!(is_within("/home/ada", "/home/ada/"));
        assert!(is_within("/home", "/"));
        assert!(!is_within("/home/adam", "/home/ada"));
    }

    #[test]
    fn a_second_one_is_numbered_the_way_hosts_do() {
        let is_taken = |name: &str| ["a.tar.gz", "a.tar (1).gz", ".env"].contains(&name);
        assert_eq!(unused("a.tar.gz", is_taken), "a.tar (2).gz");
        assert_eq!(unused(".env", is_taken), ".env (1)");
        assert_eq!(unused("b", is_taken), "b");
    }
}

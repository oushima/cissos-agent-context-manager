//! Public-repo hygiene: every tracked-style text file in the workspace must
//! pass the same secret / local-home-path scanner that `cissos check` uses.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use cissos_core::checks::SecretScanner;
use cissos_core::schema::manifest::SecretsConfig;

const TEXT_EXTENSIONS: [&str; 8] = ["rs", "toml", "md", "sh", "json", "yml", "yaml", "txt"];
const SKIP_DIRS: [&str; 4] = ["target", ".git", "node_modules", "dist"];

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ft = entry.file_type().unwrap();
        if ft.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                collect(&path, out);
            }
        } else if ft.is_file()
            && (path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| TEXT_EXTENSIONS.contains(&e))
                || name.starts_with('.')
                || name == "pre-commit")
        {
            out.push(path);
        }
    }
}

#[test]
fn repository_contains_no_secrets_or_personal_paths() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = dunce::canonicalize(root).unwrap();
    let mut files = Vec::new();
    collect(&root, &mut files);
    assert!(files.len() > 10, "workspace scan found too few files");
    let scanner = SecretScanner::new(&SecretsConfig::default()).unwrap();
    let mut problems = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for hit in scanner.scan(&text) {
            problems.push(format!(
                "{}:{} {}",
                file.strip_prefix(&root).unwrap().display(),
                hit.line,
                hit.code
            ));
        }
    }
    assert_eq!(problems, Vec::<String>::new());
}

use crate::config::GlobalConfig;
use crate::repl::REPL_COMMANDS;

use fuzzy_matcher::{skim::SkimMatcherV2, FuzzyMatcher};
use ignore::WalkBuilder;
use reedline::{Completer, Span, Suggestion};
use std::{path::Path, sync::Arc};

/// A completer for REPL commands like `.help`, `.role`
#[derive(Clone)]
pub struct ReplCompleter {
    config: GlobalConfig,
}

impl ReplCompleter {
    pub fn new(config: &GlobalConfig) -> Self {
        Self {
            config: config.clone(),
        }
    }
}

impl Completer for ReplCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let state_flags = self.config.read().state();
        REPL_COMMANDS
            .iter()
            .filter(|cmd| cmd.name.starts_with(line) && cmd.is_valid(state_flags))
            .map(|cmd| Suggestion {
                value: cmd.name.to_string(),
                description: Some(cmd.description.to_string()),
                extra: None,
                style: Default::default(),
                span: Span::new(0, pos),
                append_whitespace: true,
            })
            .collect()
    }
}

/// A completer for project files, triggered by `@`.
#[derive(Clone)]
pub struct ProjectFileCompleter {
    paths: Arc<Vec<String>>,
}

impl ProjectFileCompleter {
    /// Creates a new `ProjectFileCompleter` by scanning the given root directory.
    pub fn new(root: &Path) -> Self {
        let paths = Arc::new(Self::build_paths(root));
        Self { paths }
    }

    /// Scans the directory and builds a list of file paths.
    fn build_paths(root: &Path) -> Vec<String> {
        let mut paths = Vec::new();
        let walker = WalkBuilder::new(root).build();
        for result in walker.filter_map(|e| e.ok()) {
            let ft = match result.file_type() {
                Some(ft) => ft,
                None => continue,
            };

            if ft.is_dir() || ft.is_file() {
                if let Ok(path) = result.path().strip_prefix(root) {
                    // Skip the root directory itself, which has an empty path
                    if path.as_os_str().is_empty() {
                        continue;
                    }
                    let mut path_str = path.to_string_lossy().to_string();
                    if ft.is_dir() {
                        path_str.push('/');
                    }
                    paths.push(path_str);
                }
            }
        }
        paths
    }
}

impl Completer for ProjectFileCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let (start, word) = find_word_at_cursor(line, pos);

        if !word.starts_with('@') {
            return vec![];
        }

        let pattern = &word[1..];
        let matcher = SkimMatcherV2::default();

        let mut matches: Vec<_> = self
            .paths
            .iter()
            .filter_map(|path| {
                matcher
                    .fuzzy_match(path, pattern)
                    .map(|score| (score, path))
            })
            .collect();

        // Sort by score, descending
        matches.sort_by(|(score1, _), (score2, _)| score2.cmp(score1));

        matches
            .into_iter()
            .take(50) // Limit to a reasonable number of suggestions
            .map(|(_, path)| Suggestion {
                value: format!("@{}", path),
                description: None,
                extra: None,
                style: Default::default(),
                span: Span::new(start, pos),
                append_whitespace: true,
            })
            .collect()
    }
}

/// Find the word at the cursor position, along with its starting index.
/// A word is a sequence of non-whitespace characters.
fn find_word_at_cursor(line: &str, pos: usize) -> (usize, &str) {
    let line_to_cursor = &line[..pos];
    let mut start = 0;
    for (i, ch) in line_to_cursor.char_indices().rev() {
        if ch.is_whitespace() {
            start = i + 1;
            break;
        }
    }
    (start, &line[start..pos])
}

// New ChainCompleter
pub struct ChainCompleter {
    completers: Vec<Box<dyn Completer>>,
}

impl ChainCompleter {
    pub fn new(completers: Vec<Box<dyn Completer>>) -> Self {
        Self { completers }
    }
}

impl Completer for ChainCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        self.completers
            .iter_mut()
            .flat_map(|c| c.complete(line, pos))
            .collect()
    }
}
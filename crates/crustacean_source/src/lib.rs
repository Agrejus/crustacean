use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceLocation {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceSpan {
    pub start: SourceLocation,
    pub end: SourceLocation,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    path: PathBuf,
    text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn load(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let text = fs::read_to_string(&path)?;
        Ok(Self::new(path, text))
    }

    pub fn new(path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        let path = path.into();
        let text = text.into();
        let line_starts = compute_line_starts(&text);
        Self {
            path,
            text,
            line_starts,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_number_at(&self, byte_offset: usize) -> usize {
        match self.line_starts.binary_search(&byte_offset) {
            Ok(index) => index + 1,
            Err(index) => index.max(1),
        }
    }

    pub fn line_column_at(&self, byte_offset: usize) -> (usize, usize) {
        let line = self.line_number_at(byte_offset);
        let line_start = self.line_starts[line.saturating_sub(1)];
        let slice = &self.text[line_start..byte_offset.min(self.text.len())];
        let column = slice.chars().count() + 1;
        (line, column)
    }

    pub fn location_at(&self, byte_offset: usize) -> SourceLocation {
        let (line, column) = self.line_column_at(byte_offset);
        SourceLocation {
            offset: byte_offset.min(self.text.len()),
            line,
            column,
        }
    }

    pub fn span_for_range(&self, start: usize, end: usize) -> SourceSpan {
        let start = start.min(self.text.len());
        let end = end.min(self.text.len()).max(start);
        SourceSpan {
            start: self.location_at(start),
            end: self.location_at(end),
        }
    }
}

fn compute_line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            starts.push(index + ch.len_utf8());
        }
    }
    starts
}

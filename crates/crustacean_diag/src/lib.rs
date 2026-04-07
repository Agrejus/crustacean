use std::fmt;

use crustacean_source::SourceSpan;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub end_line: Option<usize>,
    pub end_column: Option<usize>,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            line: None,
            column: None,
            end_line: None,
            end_column: None,
        }
    }

    pub fn at_line(message: impl Into<String>, line: usize) -> Self {
        Self {
            message: message.into(),
            line: Some(line),
            column: None,
            end_line: Some(line),
            end_column: None,
        }
    }

    pub fn at_location(message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            message: message.into(),
            line: Some(line),
            column: Some(column),
            end_line: Some(line),
            end_column: Some(column),
        }
    }

    pub fn at_span(message: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            message: message.into(),
            line: Some(span.start.line),
            column: Some(span.start.column),
            end_line: Some(span.end.line),
            end_column: Some(span.end.column),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.column, self.end_line, self.end_column) {
            (Some(line), Some(column), Some(end_line), Some(end_column))
                if line == end_line && column == end_column =>
            {
                write!(f, "line {}, column {}: {}", line, column, self.message)
            }
            (Some(line), Some(column), Some(end_line), Some(end_column)) if line == end_line => {
                write!(f, "line {}, columns {}-{}: {}", line, column, end_column, self.message)
            }
            (Some(line), Some(column), Some(end_line), Some(end_column)) => write!(
                f,
                "line {}, column {} to line {}, column {}: {}",
                line, column, end_line, end_column, self.message
            ),
            (Some(line), None, _, _) => write!(f, "line {}: {}", line, self.message),
            (None, _, _, _) => write!(f, "{}", self.message),
            (Some(line), Some(column), _, _) => {
                write!(f, "line {}, column {}: {}", line, column, self.message)
            }
        }
    }
}

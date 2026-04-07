use crustacean_source::{SourceFile, SourceSpan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Word(String),
    Integer(String),
    Decimal(String),
    Text(String),
    Operator(&'static str),
    Newline,
    Symbol(char),
    Eof,
}

pub fn lex(source: &SourceFile) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = source.text().char_indices().peekable();

    while let Some((start, ch)) = chars.next() {
        if ch == '\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                span: source.span_for_range(start, start + ch.len_utf8()),
            });
            continue;
        }

        if ch.is_whitespace() {
            continue;
        }

        if ch == '"' {
            let mut end = start + ch.len_utf8();
            let mut value = String::new();

            for (next_index, next_ch) in chars.by_ref() {
                end = next_index + next_ch.len_utf8();
                if next_ch == '"' {
                    break;
                }
                value.push(next_ch);
            }

            tokens.push(Token {
                kind: TokenKind::Text(value),
                span: source.span_for_range(start, end),
            });
            continue;
        }

        if ch.is_ascii_digit() {
            let mut end = start + ch.len_utf8();
            let mut value = String::from(ch);
            let mut saw_decimal = false;

            while let Some((next_index, next_ch)) = chars.peek().copied() {
                if next_ch.is_ascii_digit() {
                    value.push(next_ch);
                    end = next_index + next_ch.len_utf8();
                    chars.next();
                    continue;
                }

                if next_ch == '.' && !saw_decimal {
                    let mut lookahead = chars.clone();
                    lookahead.next();
                    if let Some((_, digit)) = lookahead.peek().copied() {
                        if digit.is_ascii_digit() {
                            saw_decimal = true;
                            value.push(next_ch);
                            end = next_index + next_ch.len_utf8();
                            chars.next();
                            continue;
                        }
                    }
                }

                break;
            }

            tokens.push(Token {
                kind: if saw_decimal {
                    TokenKind::Decimal(value)
                } else {
                    TokenKind::Integer(value)
                },
                span: source.span_for_range(start, end),
            });
            continue;
        }

        if is_word_start(ch) {
            let mut end = start + ch.len_utf8();
            let mut value = String::from(ch);

            while let Some((next_index, next_ch)) = chars.peek().copied() {
                if is_word_continue(next_ch) {
                    value.push(next_ch);
                    end = next_index + next_ch.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }

            tokens.push(Token {
                kind: TokenKind::Word(value),
                span: source.span_for_range(start, end),
            });
            continue;
        }

        if let Some((operator, width)) = match_operator(ch, chars.peek().copied().map(|(_, next)| next)) {
            if width == 2 {
                chars.next();
            }
            tokens.push(Token {
                kind: TokenKind::Operator(operator),
                span: source.span_for_range(start, start + width),
            });
            continue;
        }

        tokens.push(Token {
            kind: TokenKind::Symbol(ch),
            span: source.span_for_range(start, start + ch.len_utf8()),
        });
    }

    let eof = source.text().len();
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: source.span_for_range(eof, eof),
    });

    tokens
}

fn is_word_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_word_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn match_operator(ch: char, next: Option<char>) -> Option<(&'static str, usize)> {
    match (ch, next) {
        ('=', Some('=')) => Some(("==", 2)),
        ('!', Some('=')) => Some(("!=", 2)),
        ('<', Some('=')) => Some(("<=", 2)),
        ('>', Some('=')) => Some((">=", 2)),
        ('+', _) => Some(("+", 1)),
        ('-', _) => Some(("-", 1)),
        ('*', _) => Some(("*", 1)),
        ('/', _) => Some(("/", 1)),
        ('=', _) => Some(("=", 1)),
        ('<', _) => Some(("<", 1)),
        ('>', _) => Some((">", 1)),
        _ => None,
    }
}

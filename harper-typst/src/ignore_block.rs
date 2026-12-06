use harper_core::Span;

/// Directives, found inside a Typst line comment, that mark the enclosing content
/// block as ignored.
const IGNORE_DIRECTIVES: [&str; 2] = ["harper: ignore-block", "harper:ignore-block"];

/// Returns the spans of the interior of every content block that contains an
/// ignore directive comment. The brackets themselves are kept so the surrounding
/// Typst stays syntactically valid.
pub fn ignored_block_spans(source: &[char]) -> Vec<Span<usize>> {
    let mut spans: Vec<Span<usize>> = Vec::new();

    for directive in IGNORE_DIRECTIVES {
        let needle: Vec<char> = directive.chars().collect();
        if source.len() < needle.len() {
            continue;
        }
        for start in 0..=source.len() - needle.len() {
            if source[start..start + needle.len()] != needle[..] {
                continue;
            }
            if !is_line_comment(source, start) {
                continue;
            }
            let Some(open) = enclosing_open_bracket(source, start) else {
                continue;
            };
            let Some(close) = matching_close_bracket(source, open) else {
                continue;
            };
            spans.push(Span::new(open + 1, close));
        }
    }

    spans.sort_by_key(|span| span.start);
    merge(spans)
}

/// Replaces the interior of ignored content blocks with spaces, keeping newlines
/// and the length of the source intact so spans stay aligned.
pub fn mask_ignored_blocks(source: &[char]) -> Vec<char> {
    let mut masked = source.to_vec();
    for span in ignored_block_spans(source) {
        for c in &mut masked[span.start..span.end] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    }
    masked
}

fn merge(spans: Vec<Span<usize>>) -> Vec<Span<usize>> {
    let mut merged: Vec<Span<usize>> = Vec::new();
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.start <= last.end => last.end = last.end.max(span.end),
            _ => merged.push(span),
        }
    }
    merged
}

/// Whether `index` sits after a `//` on the same line, i.e. inside a line comment.
fn is_line_comment(source: &[char], index: usize) -> bool {
    let mut i = index;
    while i > 0 {
        i -= 1;
        match source[i] {
            '\n' => return false,
            '/' if i > 0 && source[i - 1] == '/' => return true,
            _ => {}
        }
    }
    false
}

/// The innermost `[` opened before `index` and not closed yet.
fn enclosing_open_bracket(source: &[char], index: usize) -> Option<usize> {
    let mut stack: Vec<usize> = Vec::new();
    let mut in_string = false;
    for (i, c) in source.iter().enumerate().take(index) {
        if in_string {
            if *c == '"' && source.get(i.wrapping_sub(1)) != Some(&'\\') {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => stack.push(i),
            ']' => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.pop()
}

/// The `]` matching the `[` at `open`, skipping brackets inside strings.
fn matching_close_bracket(source: &[char], open: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut in_string = false;
    for i in open + 1..source.len() {
        let c = source[i];
        if in_string {
            if c == '"' && source[i - 1] != '\\' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(source: &str) -> Vec<Span<usize>> {
        ignored_block_spans(&source.chars().collect::<Vec<_>>())
    }

    #[test]
    fn masks_the_interior_of_the_enclosing_block() {
        let source = "Before\n[\n// harper: ignore-block\nIgnored.\n]\nAfter";
        assert_eq!(spans(source), vec![Span::new(8, 42)]);
    }

    #[test]
    fn accepts_the_spaceless_variant() {
        let source = "[\n// harper:ignore-block\nIgnored.\n]";
        assert_eq!(spans(source), vec![Span::new(1, 34)]);
    }

    #[test]
    fn ignores_directive_outside_a_block() {
        assert!(spans("Text\n// harper: ignore-block\nMore text").is_empty());
    }

    #[test]
    fn ignores_directive_without_a_closing_bracket() {
        assert!(spans("[\n// harper: ignore-block\nNever closed").is_empty());
    }

    #[test]
    fn ignores_directive_that_is_not_in_a_comment() {
        assert!(spans("[\nharper: ignore-block\n]").is_empty());
    }

    #[test]
    fn masks_the_innermost_block() {
        let source = "[\nouter\n[\n// harper: ignore-block\ninner\n]\n]";
        assert_eq!(spans(source), vec![Span::new(9, 40)]);
    }

    #[test]
    fn brackets_in_strings_do_not_confuse_matching() {
        let source = "[\n// harper: ignore-block\n\"]\"\n]\ntail";
        let spans = spans(source);
        assert_eq!(spans, vec![Span::new(1, 30)]);
        assert_eq!(source.chars().nth(30), Some(']'));
    }

    #[test]
    fn masking_keeps_length_and_newlines() {
        let source = "[\n// harper: ignore-block\nIgnored.\n]\nAfter";
        let chars: Vec<char> = source.chars().collect();
        let spans = ignored_block_spans(&chars);
        assert_eq!(spans.len(), 1);

        let masked = mask_ignored_blocks(&chars);
        assert_eq!(masked.len(), chars.len());
        assert_eq!(
            masked.iter().filter(|c| **c == '\n').count(),
            chars.iter().filter(|c| **c == '\n').count()
        );
        for c in &masked[spans[0].start..spans[0].end] {
            assert!(*c == ' ' || *c == '\n', "unmasked character {c:?}");
        }
    }
}

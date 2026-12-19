//! Small text fixes for descriptions loaded from the database.

/// Turns the line-break markers some sourcebook text uses into real line
/// breaks: a literal backslash-n, and `/n` unless it sits between two
/// letters or digits (so "and/not" and "w/new" keep their slash, while
/// "end./nNext", "end /n next" and "/n/n" break).
pub fn fix_newlines(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let after = chars.get(i + 2).copied();
        let marker = match (c, next) {
            ('\\', Some('n')) => true,
            // a slash between two letters or digits ("and/not") is a slash;
            // anywhere else "/n" is a break. The text before is what has been
            // written out so far, so "/n/n" gives two breaks.
            ('/', Some('n')) => {
                let before_word = out.chars().last().map(|b| b.is_alphanumeric()).unwrap_or(false);
                let after_word = after.map(|a| a.is_alphanumeric()).unwrap_or(false);
                !(before_word && after_word)
            }
            _ => false,
        };
        if marker {
            // swallow spaces around a break
            while out.ends_with(' ') {
                out.pop();
            }
            out.push('\n');
            i += 2;
            while chars.get(i) == Some(&' ') {
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_n_becomes_a_line_break() {
        assert_eq!(fix_newlines("one/ntwo"), "one/ntwo"); // followed by a letter: left alone
        assert_eq!(fix_newlines("one /n two"), "one\ntwo");
        assert_eq!(fix_newlines("one/n"), "one\n");
        assert_eq!(fix_newlines("one/n/ntwo"), "one\n\ntwo");
        assert_eq!(fix_newlines("a\\nb"), "a\nb");
        assert_eq!(fix_newlines("The end./nNext part"), "The end.\nNext part");
    }

    #[test]
    fn ordinary_slashes_are_kept() {
        assert_eq!(fix_newlines("and/or 1/2 w/o"), "and/or 1/2 w/o");
        assert_eq!(fix_newlines(""), "");
        assert_eq!(fix_newlines("café/n tea"), "café\ntea");
    }
}

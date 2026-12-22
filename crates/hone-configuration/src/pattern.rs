use std::fmt::Write as _;

const CATEGORIES: [&str; 36] = [
    "L", "Ll", "Lm", "Lo", "Lt", "Lu", "M", "Mc", "Me", "Mn", "N", "Nd", "Nl", "No", "P", "Pc",
    "Pd", "Pe", "Pf", "Pi", "Po", "Ps", "Z", "Zl", "Zp", "Zs", "S", "Sc", "Sk", "Sm", "So", "C",
    "Cc", "Cf", "Cn", "Co",
];

/// Translates a pattern of the profile (`spec/data.md`, rule 22.5) into a regular expression that
/// ECMA-262 and the `regex` crate both read with the meaning of I-Regexp (RFC 9485).
///
/// # Errors
///
/// Returns why the pattern is outside the profile.
pub(crate) fn translate(pattern: &str) -> Result<String, String> {
    let (start, rest) = match pattern.strip_prefix('^') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let (body, end) = match rest.strip_suffix('$') {
        Some(body) => (body, true),
        None => (rest, false),
    };
    let mut parser = Parser {
        chars: body.chars().collect(),
        at: 0,
        out: String::new(),
    };
    let branches = parser.expression()?;
    if let Some(found) = parser.peek() {
        return Err(format!("`{found}` is not I-Regexp here"));
    }
    if (start || end) && branches > 1 {
        return Err("an anchor with `|` outside parentheses".to_owned());
    }
    Ok(format!(
        "{}{}{}",
        if start { "^" } else { "" },
        parser.out,
        if end { "$" } else { "" }
    ))
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    out: String,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn peek_second(&self) -> Option<char> {
        self.chars.get(self.at + 1).copied()
    }

    fn next(&mut self) -> Option<char> {
        let found = self.peek();
        self.at += 1;
        found
    }

    fn eat(&mut self, expected: char) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.at += 1;
        }
        found
    }

    /// Returns the number of branches at this level.
    fn expression(&mut self) -> Result<usize, String> {
        let mut branches = 1;
        self.branch()?;
        while self.eat('|') {
            self.out.push('|');
            self.branch()?;
            branches += 1;
        }
        Ok(branches)
    }

    fn branch(&mut self) -> Result<(), String> {
        while let Some(found) = self.peek() {
            if found == '|' || found == ')' {
                break;
            }
            self.atom()?;
            self.quantifier()?;
        }
        Ok(())
    }

    fn atom(&mut self) -> Result<(), String> {
        match self.next() {
            Some('(') => {
                self.out.push('(');
                self.expression()?;
                if !self.eat(')') {
                    return Err("a group without `)`".to_owned());
                }
                self.out.push(')');
            }
            // ECMA-262 also leaves out U+2028 and U+2029.
            Some('.') => self.out.push_str("[^\\n\\r]"),
            Some('\\') => {
                if matches!(self.peek(), Some('p' | 'P')) {
                    self.category()?;
                } else {
                    let escaped = self.single_escape()?;
                    self.literal(escaped);
                }
            }
            Some('[') => self.class()?,
            Some(found) if is_normal(found) => self.out.push(found),
            Some(found) => return Err(format!("`{found}` is not I-Regexp here")),
            None => return Err("the pattern ends early".to_owned()),
        }
        Ok(())
    }

    fn quantifier(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(found @ ('*' | '+' | '?')) => {
                self.at += 1;
                self.out.push(found);
            }
            Some('{') => {
                self.at += 1;
                let least = self.number()?;
                let comma = self.eat(',');
                let most = match (comma, self.peek()) {
                    (false, _) => Some(least),
                    (true, Some('}')) => None,
                    (true, _) => Some(self.number()?),
                };
                if !self.eat('}') {
                    return Err("a quantifier without `}`".to_owned());
                }
                match (comma, most) {
                    (false, _) => write!(self.out, "{{{least}}}"),
                    (true, None) => write!(self.out, "{{{least},}}"),
                    (true, Some(most)) if most < least => {
                        return Err("a quantifier whose maximum is below its minimum".to_owned());
                    }
                    (true, Some(most)) => write!(self.out, "{{{least},{most}}}"),
                }
                .expect("a String");
            }
            _ => {}
        }
        Ok(())
    }

    fn number(&mut self) -> Result<u32, String> {
        let start = self.at;
        while self.peek().is_some_and(|found| found.is_ascii_digit()) {
            self.at += 1;
        }
        let digits: String = self.chars[start..self.at].iter().collect();
        digits
            .parse()
            .map_err(|_| format!("`{digits}` is no count of a quantifier"))
    }

    fn category(&mut self) -> Result<(), String> {
        let sign = self.next().expect("`p` or `P` was seen");
        if !self.eat('{') {
            return Err("a category without `{`".to_owned());
        }
        let start = self.at;
        while self.peek().is_some_and(|found| found != '}') {
            self.at += 1;
        }
        let name: String = self.chars[start..self.at].iter().collect();
        if !self.eat('}') {
            return Err("a category without `}`".to_owned());
        }
        if !CATEGORIES.contains(&name.as_str()) {
            return Err(format!("`{name}` is no category of I-Regexp"));
        }
        write!(self.out, "\\{sign}{{{name}}}").expect("a String");
        Ok(())
    }

    fn single_escape(&mut self) -> Result<char, String> {
        match self.next() {
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some(
                found @ ('(' | ')' | '*' | '+' | '-' | '.' | '?' | '[' | '\\' | ']' | '^' | '{'
                | '|' | '}'),
            ) => Ok(found),
            Some(found) => Err(format!("`\\{found}` is no escape of I-Regexp")),
            None => Err("the pattern ends in `\\`".to_owned()),
        }
    }

    fn class(&mut self) -> Result<(), String> {
        self.out.push('[');
        if self.eat('^') {
            self.out.push('^');
        }
        if self.eat('-') {
            self.literal('-');
        } else {
            self.class_entry()?;
        }
        loop {
            if self.eat(']') {
                self.out.push(']');
                return Ok(());
            }
            if self.peek() == Some('-') && self.peek_second() == Some(']') {
                self.at += 2;
                self.literal('-');
                self.out.push(']');
                return Ok(());
            }
            self.class_entry()?;
        }
    }

    fn class_entry(&mut self) -> Result<(), String> {
        if self.peek() == Some('\\') && matches!(self.peek_second(), Some('p' | 'P')) {
            self.at += 1;
            return self.category();
        }
        let start = self.class_atom()?;
        if self.peek() == Some('-') && self.peek_second() != Some(']') {
            self.at += 1;
            let end = self.class_atom()?;
            if end < start {
                return Err(format!("the range `{start}-{end}` is reversed"));
            }
            self.literal(start);
            self.out.push('-');
            self.literal(end);
        } else {
            self.literal(start);
        }
        Ok(())
    }

    fn class_atom(&mut self) -> Result<char, String> {
        match self.next() {
            Some('\\') => self.single_escape(),
            Some(found) if !matches!(found, '-' | '[' | ']') => Ok(found),
            Some(found) => Err(format!("`{found}` is not I-Regexp in a character class")),
            None => Err("a character class without `]`".to_owned()),
        }
    }

    /// Writes a character that stands for itself, escaping ASCII punctuation, to which the
    /// `regex` crate gives meanings ECMA-262 does not, such as `&&` and `~~` in a class.
    fn literal(&mut self, found: char) {
        if found.is_ascii() && !found.is_ascii_alphanumeric() {
            write!(self.out, "\\u{:04X}", u32::from(found)).expect("a String");
        } else {
            self.out.push(found);
        }
    }
}

/// A character of I-Regexp that stands for itself, without `^` and `$`, which other dialects read
/// as anchors (`spec/data.md`, rule 22.5).
fn is_normal(found: char) -> bool {
    !matches!(
        found,
        '(' | ')' | '*' | '+' | '.' | '?' | '[' | '\\' | ']' | '{' | '|' | '}' | '^' | '$'
    )
}

#[cfg(test)]
mod tests {
    use super::translate;

    #[test]
    fn keeps_the_meaning_of_i_regexp() {
        for (pattern, expected) in [
            ("^[a-z]+$", "^[a-z]+$"),
            ("a.c", "a[^\\n\\r]c"),
            ("\\p{Lu}\\P{N}", "\\p{Lu}\\P{N}"),
            ("[&~-]", "[\\u0026\\u007E\\u002D]"),
            ("\\.\\n", "\\u002E\\u000A"),
            ("a{2}b{2,}c{2,3}", "a{2}b{2,}c{2,3}"),
            ("(a|b)c", "(a|b)c"),
            ("^(a|b)$", "^(a|b)$"),
            ("", ""),
            ("^", "^"),
        ] {
            assert_eq!(translate(pattern).as_deref(), Ok(expected), "{pattern}");
        }
    }

    #[test]
    fn rejects_what_is_not_i_regexp() {
        for pattern in [
            "\\d",
            "(?:a)",
            "(?=a)",
            "a*?",
            "a{3,1}",
            "[]",
            "[a-b-c]",
            "[b-a]",
            "a^b",
            "a$b",
            "^a|b",
            "a|b$",
            "\\p{Cs}",
            "\\p{IsBasicLatin}",
            "a{",
            "(a",
            "a)",
            "\\",
        ] {
            assert!(translate(pattern).is_err(), "{pattern}");
        }
    }
}

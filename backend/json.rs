// A small JSON parser and string encoder, since the standard library has none.

// A parsed JSON value. Numbers, booleans and null keep their text.
pub enum J {
    S(String),
    A(Vec<J>),
    O(Vec<(String, J)>),
    X(String),
}

impl J {
    // None for invalid JSON, such as a truncated or empty response.
    pub fn parse(bytes: &[u8]) -> Option<J> {
        Parser(bytes, 0).value()
    }

    // Like Go, keys match case-insensitively and the last one wins.
    pub fn get(&self, key: &str) -> Option<&J> {
        let J::O(o) = self else { return None };
        o.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }

    // The string at key, empty if it's missing or no string.
    pub fn str(&self, key: &str) -> &str {
        if let Some(J::S(s)) = self.get(key) { s } else { "" }
    }

    // A string or the text of a number, boolean or null. Empty for arrays and objects.
    pub fn text(&self) -> String {
        if let J::S(s) | J::X(s) = self { s.clone() } else { String::new() }
    }
}

// s as a JSON string.
pub fn quote(s: &str) -> String {
    let esc = |c: char| if c < ' ' || c == '"' || c == '\\' { format!("\\u{:04x}", c as u32) } else { c.into() };
    format!("\"{}\"", s.chars().map(esc).collect::<String>())
}

// The input and the position in it.
struct Parser<'a>(&'a [u8], usize);

impl Parser<'_> {
    // Skips whitespace, then c if it comes next.
    fn eat(&mut self, c: u8) -> bool {
        while self.0.get(self.1).is_some_and(u8::is_ascii_whitespace) {
            self.1 += 1
        }
        self.0.get(self.1) == Some(&c) && {
            self.1 += 1;
            true
        }
    }

    fn value(&mut self) -> Option<J> {
        if self.eat(b'[') {
            let mut a = vec![];
            while !self.eat(b']') {
                a.push(self.value()?);
                self.eat(b',');
            }
            Some(J::A(a))
        } else if self.eat(b'{') {
            let mut o = vec![];
            while !self.eat(b'}') {
                let (J::S(k), true) = (self.value()?, self.eat(b':')) else { return None };
                o.push((k, self.value()?));
                self.eat(b',');
            }
            Some(J::O(o))
        } else if self.eat(b'"') {
            self.string()
        } else {
            let start = self.1;
            while self.0.get(self.1).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) {
                self.1 += 1
            }
            (self.1 > start).then(|| J::X(String::from_utf8_lossy(&self.0[start..self.1]).into()))
        }
    }

    // The rest of a string after the opening quote.
    fn string(&mut self) -> Option<J> {
        let mut s = vec![];
        loop {
            match (*self.0.get(self.1)?, self.0.get(self.1 + 1).copied().unwrap_or(0)) {
                (b'"', _) => {
                    self.1 += 1;
                    return Some(J::S(String::from_utf8_lossy(&s).into()));
                }
                // Consecutive \uXXXX escapes are decoded together, for surrogate pairs.
                (b'\\', b'u') => {
                    let mut units = vec![];
                    while self.0[self.1..].starts_with(b"\\u") {
                        let hex = std::str::from_utf8(self.0.get(self.1 + 2..self.1 + 6)?).ok()?;
                        units.push(u16::from_str_radix(hex, 16).ok()?);
                        self.1 += 6;
                    }
                    s.extend(char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect::<String>().bytes());
                }
                (b'\\', e) => {
                    self.1 += 2;
                    s.push(match e { b'n' => b'\n', b't' => b'\t', b'r' => b'\r', b'b' => 8, b'f' => 12, e => e });
                }
                (c, _) => {
                    self.1 += 1;
                    s.push(c);
                }
            }
        }
    }
}

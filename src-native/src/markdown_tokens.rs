#[derive(Clone, Copy)]
pub enum Kind {
    Plain,
    Comment,
    Keyword,
    Literal,
    String,
    Variable,
    Attribute,
    Name,
}

const KEYWORDS: &str = "fn let mut pub impl struct enum trait mod use match if else for while loop return async await where type const static unsafe ref move in as break continue self Self super crate function var import export from default class interface extends new try catch finally throw switch case def elif lambda with yield pass raise and or not is SELECT FROM WHERE INSERT UPDATE DELETE CREATE TABLE package func go defer chan";

const LITERALS: &str = "true false null None Some Ok Err nil undefined";

pub fn tokenize_line(line: &str) -> Vec<(&str, Kind)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &line[i..];
        if rest.starts_with("//") || rest.starts_with("--") || (rest.starts_with('#') && i == 0) {
            out.push((rest, Kind::Comment));
            break;
        }
        let b = bytes[i];
        if b == b'"' || b == b'`' {
            let end = scan_string(bytes, i, b);
            out.push((&line[i..end], Kind::String));
            i = end;
        } else if b == b'\'' {
            let (end, kind) = scan_single(bytes, i);
            out.push((&line[i..end], kind));
            i = end;
        } else if b.is_ascii_digit() {
            let end = scan_while(bytes, i + 1, |c| {
                c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_')
            });
            out.push((&line[i..end], Kind::Literal));
            i = end;
        } else if b == b'@' || b == b'$' {
            let end = scan_while(bytes, i + 1, |c| c.is_ascii_alphanumeric() || c == b'_');
            let kind = if b == b'@' {
                Kind::Attribute
            } else {
                Kind::Variable
            };
            out.push((&line[i..end], kind));
            i = end;
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let end = scan_while(bytes, i + 1, |c| c.is_ascii_alphanumeric() || c == b'_');
            let word = &line[i..end];
            out.push((word, classify_word(word)));
            i = end;
        } else {
            let end = scan_plain(line, bytes, i);
            out.push((&line[i..end], Kind::Plain));
            i = end;
        }
    }
    out
}

fn classify_word(word: &str) -> Kind {
    if KEYWORDS.split(' ').any(|k| k == word) {
        Kind::Keyword
    } else if LITERALS.split(' ').any(|l| l == word) {
        Kind::Literal
    } else if word.chars().next().is_some_and(char::is_uppercase) {
        Kind::Name
    } else {
        Kind::Plain
    }
}

fn scan_while(bytes: &[u8], mut i: usize, pred: impl Fn(u8) -> bool) -> usize {
    while i < bytes.len() && pred(bytes[i]) {
        i += 1;
    }
    i
}

fn scan_plain(line: &str, bytes: &[u8], start: usize) -> usize {
    let mut end = start + line[start..].chars().next().map_or(1, char::len_utf8);
    while end < bytes.len() {
        let nb = bytes[end];
        if nb.is_ascii_alphanumeric()
            || matches!(nb, b'_' | b'"' | b'\'' | b'`' | b'/' | b'-' | b'#')
        {
            break;
        }
        end += line[end..].chars().next().map_or(1, char::len_utf8);
    }
    end
}

fn scan_single(bytes: &[u8], start: usize) -> (usize, Kind) {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
        } else if bytes[i] == b'\'' {
            return (i + 1, Kind::String);
        } else {
            i += 1;
        }
    }
    let end = scan_while(bytes, start + 1, |c| c.is_ascii_alphanumeric() || c == b'_');
    (end, Kind::Literal)
}

fn scan_string(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
        } else if bytes[i] == quote {
            return i + 1;
        } else {
            i += 1;
        }
    }
    bytes.len()
}

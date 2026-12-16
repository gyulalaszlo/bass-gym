//! Roman-numeral progressions and the library of common progressions.

use super::{ChordSpec, Scale};

/// Common progressions, as roman numerals relative to the selected scale. Case is
/// cosmetic and there are no quality markers: qualities always follow the scale, so
/// every entry works in every mode ("7" = the diatonic seventh chord).
pub const LIBRARY: [(&str, &str, &str); 12] = [
    ("pop", "Pop (I–V–vi–IV)", "I V vi IV"),
    ("doo_wop", "Doo-wop (I–vi–IV–V)", "I vi IV V"),
    ("ii_v_i", "Jazz ii–V–I", "ii7 V7 I7 I7"),
    ("rhythm", "Rhythm changes (I–vi–ii–V)", "I7 vi7 ii7 V7"),
    ("iii_vi_ii_v", "iii–vi–ii–V–I", "iii7 vi7 ii7 V7 I7 I7"),
    ("classic", "Classic cadence (I–IV–V–I)", "I IV V I"),
    ("royal_road", "Royal road (IV–V–iii–vi)", "IV7 V7 iii7 vi7"),
    (
        "pachelbel",
        "Pachelbel (I–V–vi–iii–IV–I–IV–V)",
        "I V vi iii IV I IV V",
    ),
    (
        "blues",
        "Diatonic blues (I–IV–I–V–IV–I)",
        "I I I I IV IV I I V IV I V",
    ),
    ("minor_plagal", "Minor (i–iv–v–i)", "i iv v i"),
    ("minor_epic", "Minor epic (i–VI–III–VII)", "i VI III VII"),
    ("circle", "Circle of fifths (vi–ii–V–I)", "vi7 ii7 V7 I7"),
];

pub fn library(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    LIBRARY.iter().copied().find(|e| e.0 == id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// Byte range of the offending token.
    pub start: usize,
    pub end: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (at {})", self.message, self.start + 1)
    }
}

/// Parses e.g. `"ii7 V7 Imaj7 vi"` or `"bVII IVdom7 #iv°7"`. Tokens are separated by
/// spaces, commas, `-`, `–` or `|`. Each token is an optional accidental (`b`/`♭`,
/// `#`/`♯`), a numeral (I–VII, any case), an optional quality marker (`maj`/`M`, `m`,
/// `dom`, `°`/`o`/`dim`, `ø`, `aug`/`+`) and an optional size (`7`, `9`, `11`, `13`). A
/// marker that matches the scale's own chord is stored as plain; one that doesn't is
/// applied, so borrowed chords are written directly.
pub fn parse_progression(text: &str, scale: &Scale) -> Result<Vec<ChordSpec>, ParseError> {
    let mut out = Vec::new();
    let mut i = 0;
    let is_sep = |c: char| c.is_whitespace() || matches!(c, ',' | '-' | '–' | '|');
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap();
        if is_sep(c) {
            i += c.len_utf8();
            continue;
        }
        let len = rest.find(is_sep).unwrap_or(rest.len());
        out.push(
            parse_token(&text[i..i + len], scale).map_err(|message| ParseError {
                start: i,
                end: i + len,
                message,
            })?,
        );
        i += len;
    }
    if out.is_empty() {
        return Err(ParseError {
            start: 0,
            end: text.len(),
            message: "enter at least one chord, e.g. \"ii7 V7 I\"".into(),
        });
    }
    Ok(out)
}

fn parse_token(tok: &str, scale: &Scale) -> Result<ChordSpec, String> {
    use super::Quality;

    let (alter, body) = if let Some(rest) = tok.strip_prefix(['b', '♭']) {
        (-1, rest)
    } else if let Some(rest) = tok.strip_prefix(['#', '♯']) {
        (1, rest)
    } else {
        (0, tok)
    };
    const NUMERALS: [&str; 7] = ["vii", "iii", "vi", "iv", "ii", "v", "i"];
    const DEGREES: [usize; 7] = [6, 2, 5, 3, 1, 4, 0];
    let lower = body.to_lowercase();
    let (n, degree) = NUMERALS
        .iter()
        .zip(DEGREES)
        .find(|(n, _)| lower.starts_with(**n))
        .map(|(n, d)| (n.len(), d))
        .ok_or_else(|| format!("\"{tok}\" doesn't start with a numeral I–VII"))?;
    let is_lower = body.chars().next().is_some_and(char::is_lowercase);
    let mut rest = &body[n..];
    let mut marker = None;
    for (m, q) in [
        ("maj", Quality::Major),
        ("dom", Quality::Dominant),
        ("dim", Quality::Diminished),
        ("aug", Quality::Augmented),
        ("ø", Quality::HalfDiminished),
        ("°", Quality::Diminished),
        ("o", Quality::Diminished),
        ("m", Quality::Minor),
        ("M", Quality::Major),
        ("+", Quality::Augmented),
    ] {
        if let Some(r) = rest.strip_prefix(m) {
            marker = Some(q);
            rest = r;
            break;
        }
    }
    let size = match rest {
        "" => 3,
        "7" => 4,
        "9" => 5,
        "11" => 6,
        "13" => 7,
        _ => {
            return Err(format!(
                "unknown chord size \"{rest}\" in \"{tok}\" (use 7, 9, 11 or 13)"
            ));
        }
    };
    // Without a marker a plain chord is diatonic; an altered root reads as major, unless
    // it is written lower case (so `bvi` is minor).
    let quality = match marker {
        Some(q) => Some(q),
        None if alter != 0 && is_lower => Some(Quality::Minor),
        None => None,
    };
    // A marker that agrees with what the scale gives isn't stored, so the existing tokens
    // keep their plain specs.
    let quality = match quality {
        Some(q) => {
            let written = ChordSpec {
                degree,
                size,
                alter,
                quality: Some(q),
            };
            let diatonic = ChordSpec {
                degree,
                size,
                alter: 0,
                quality: None,
            };
            if scale.realize(written).tones() == scale.realize(diatonic).tones() {
                None
            } else {
                Some(q)
            }
        }
        None => None,
    };
    Ok(ChordSpec {
        degree,
        size,
        alter,
        quality,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harmony::Mode;

    const C: Scale = Scale {
        root: 0,
        mode: Mode::Ionian,
    };

    fn plain(degree: usize, size: u8) -> ChordSpec {
        ChordSpec {
            degree,
            size,
            ..Default::default()
        }
    }

    #[test]
    fn parses_numerals_and_sizes() {
        let p = parse_progression("ii7 V7 | Imaj7, vi - IV9 iii13", &C).unwrap();
        assert_eq!(
            p,
            vec![
                plain(1, 4),
                plain(4, 4),
                plain(0, 4),
                plain(5, 3),
                plain(3, 5),
                plain(2, 7),
            ]
        );
        assert_eq!(parse_progression("viiø7 vii° iim7", &C).unwrap().len(), 3);
    }

    #[test]
    fn parses_extended_numerals() {
        let p = parse_progression("I bVII IVdom7 #iv°7", &C).unwrap();
        let roots: Vec<u8> = p.iter().map(|s| C.realize(*s).root()).collect();
        assert_eq!(roots, [0, 10, 5, 6]);
        let borrow = C.realize(p[2]);
        assert_eq!(borrow.seventh, Some(3)); // Eb in F7
        assert_eq!(
            p,
            vec![
                plain(0, 3),
                ChordSpec {
                    degree: 6,
                    size: 3,
                    alter: -1,
                    quality: None,
                },
                ChordSpec {
                    degree: 3,
                    size: 4,
                    alter: 0,
                    quality: Some(super::super::Quality::Dominant),
                },
                ChordSpec {
                    degree: 3,
                    size: 4,
                    alter: 1,
                    quality: Some(super::super::Quality::Diminished),
                },
            ]
        );
        // A lower-case altered root is minor; `IVm` is now a borrowed minor iv.
        let bvi = parse_progression("bvi7", &C).unwrap()[0];
        assert_eq!((bvi.degree, bvi.alter, bvi.size), (5, -1, 4));
        assert_eq!(bvi.quality, Some(super::super::Quality::Minor));
        let ivm = parse_progression("IVm", &C).unwrap()[0];
        assert_eq!(ivm.quality, Some(super::super::Quality::Minor));
        assert_eq!(C.realize(ivm).tones(), [5, 8, 0]); // F Ab C
    }

    #[test]
    fn errors_point_at_the_token() {
        let e = parse_progression("ii7 X7 I", &C).unwrap_err();
        assert_eq!((e.start, e.end), (4, 6));
        let e = parse_progression("I V7 IV8", &C).unwrap_err();
        assert_eq!(&"I V7 IV8"[e.start..e.end], "IV8");
        assert!(e.message.contains("IV8"), "{}", e.message);
        let e = parse_progression("ii8", &C).unwrap_err();
        assert!(e.message.contains("size"));
        assert!(parse_progression("  ", &C).is_err());
    }

    #[test]
    fn library_parses_to_plain_specs_in_every_mode() {
        for mode in Mode::ALL {
            let scale = Scale { root: 7, mode };
            for (id, _, text) in LIBRARY {
                let specs = parse_progression(text, &scale).unwrap();
                for spec in specs {
                    assert_eq!((spec.alter, spec.quality), (0, None), "{id} in {mode:?}");
                }
            }
        }
    }
}

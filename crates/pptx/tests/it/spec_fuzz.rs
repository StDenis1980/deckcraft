//! Fuzzing from decks we did not write with our own writer: every spec deck (`tests/spec/`) is
//! packaged, then its XML parts are damaged in ways that keep the markup mostly well formed
//! (boundary numbers in attributes, a tag removed, a tag repeated, two tags swapped). The importer
//! must return `Err` or a presentation that validates, saves, and opens again.

use std::io::{Cursor, Read, Write};

use super::spec_corpus::{Deck, WIDE, package};

const DECKS: &[(&str, &[u32])] =
    &[("text", &[1, 2]), ("shapes", &[2]), ("table", &[2]), ("picture", &[2]), ("svg", &[2]), ("media", &[2]), ("animation", &[2])];

const BOUNDARY: &[&str] = &["0", "-1", "2147483648", "4294967296", "99999999999999999999", "1e309", "NaN", "", "-0", "0.5"];

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("entry");
            let mut d = vec![];
            f.read_to_end(&mut d).expect("read");
            (f.name().to_string(), d)
        })
        .collect()
}

fn rezip(es: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (n, d) in es {
        z.start_file(n.as_str(), o).expect("start");
        z.write_all(d).expect("write");
    }
    z.finish().expect("finish").into_inner()
}

/// Byte ranges of every `<...>` tag in `s`.
fn tags(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'<'
            && let Some(e) = s[i..].find('>')
        {
            out.push((i, i + e + 1));
            i += e + 1;
            continue;
        }
        i += 1;
    }
    out
}

fn mutate(s: &str, rnd: &mut impl FnMut(usize) -> usize) -> String {
    let ts = tags(s);
    if ts.len() < 2 {
        return s.to_string();
    }
    let (a, b) = ts[rnd(ts.len())];
    match rnd(5) {
        // Remove one tag (open or close), leaving the rest as it was.
        0 => format!("{}{}", &s[..a], &s[b..]),
        // Repeat one tag.
        1 => format!("{}{}{}", &s[..b], &s[a..b], &s[b..]),
        // Swap two tags.
        2 => {
            let (c, d) = ts[rnd(ts.len())];
            if c >= b { format!("{}{}{}{}{}", &s[..a], &s[c..d], &s[b..c], &s[a..b], &s[d..]) } else { s.to_string() }
        }
        // Put a boundary number into one attribute of this tag.
        _ => {
            let tag = &s[a..b];
            let q: Vec<usize> = tag.match_indices('"').map(|(i, _)| i).collect();
            if q.len() < 2 {
                return s.to_string();
            }
            let k = rnd(q.len() / 2) * 2;
            format!("{}{}{}{}", &s[..a + q[k] + 1], BOUNDARY[rnd(BOUNDARY.len())], &s[a + q[k + 1]..a + b - a], &s[b..])
        }
    }
}

#[test]
fn damaged_spec_decks_never_panic_and_stay_saveable() {
    let mut seed = 0x5bec_f022_u64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n.max(1) as u64) as usize
    };
    let iters = if cfg!(debug_assertions) { 150 } else { 1500 };
    for (name, layouts) in DECKS {
        let deck = Deck { name, layouts, size: WIDE, sections: &[] };
        let es = entries(&package(&deck));
        let xml: Vec<usize> = (0..es.len()).filter(|&i| es[i].0.ends_with(".xml") && !es[i].0.starts_with('[')).collect();
        for _ in 0..iters {
            let mut v = es.clone();
            let k = xml[rnd(xml.len())];
            let mut s = String::from_utf8_lossy(&v[k].1).into_owned();
            for _ in 0..1 + rnd(3) {
                s = mutate(&s, &mut rnd);
            }
            v[k].1 = s.into_bytes();
            if let Ok(p) = deckcraft_pptx::import(&rezip(&v)) {
                assert!(p.validate().is_empty(), "{name}, {}: {:?}", v[k].0, p.validate());
                let saved = deckcraft_pptx::export(&p).unwrap_or_else(|e| panic!("{name}, {}: export: {e}", v[k].0));
                deckcraft_pptx::import(&saved).unwrap_or_else(|e| panic!("{name}, {}: reopen: {e}", v[k].0));
            }
        }
    }
}

//! One typed character in Word costs little: the engine answers within a few milliseconds (release builds)
//! and the dirty area is the strip of changed lines, not the page. Fixtures: a 6 KB and a 40-page document
//! written in code.
#![cfg(feature = "edit")]

mod common;

use std::time::Instant;

use beebeeb_office::edit::{Dirty, EditDoc, EditKind, Motion, Op};
use beebeeb_office::Limits;
use common::docx_package;

fn body(paras: usize, chars: usize) -> Vec<u8> {
    let words = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta",
    ];
    let mut xml = String::new();
    for p in 0..paras {
        let mut t = String::new();
        let mut i = p;
        while t.len() < chars {
            t.push_str(words[i % words.len()]);
            t.push(' ');
            i += 3;
        }
        xml.push_str(&format!(
            "<w:p><w:r><w:t xml:space=\"preserve\">{t}</w:t></w:r></w:p>"
        ));
    }
    docx_package(&xml, "", &[])
}

fn run(bytes: &[u8], pages_down: usize, label: &str) {
    let mut doc = EditDoc::open(EditKind::Docx, bytes, &Limits::default()).expect("opens");
    let pages = doc.info().unwrap().sizes_pt.len();
    doc.apply(&Op::Move {
        to: Motion::DocStart,
        extend: false,
    })
    .unwrap();
    for _ in 0..pages_down {
        doc.apply(&Op::Move {
            to: Motion::PageDown,
            extend: false,
        })
        .unwrap();
    }
    for _ in 0..3 {
        doc.apply(&Op::Move {
            to: Motion::Down,
            extend: false,
        })
        .unwrap();
    }
    let (mut times, mut small) = (Vec::new(), 0usize);
    for _ in 0..200 {
        let t = Instant::now();
        let c = doc.apply(&Op::InsertText("a".into())).unwrap();
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        match &c.dirty {
            Dirty::Rects(r) => {
                let sizes = doc.info().unwrap().sizes_pt;
                if r.iter()
                    .all(|pr| pr.rect.h < sizes[pr.page as usize].1 / 4.0)
                {
                    small += 1;
                }
            }
            Dirty::All => {}
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = times[times.len() / 2];
    let p95 = times[(times.len() * 95) / 100 - 1];
    eprintln!("{label}: {pages} pages, p50 {p50:.2} ms, p95 {p95:.2} ms, {small}/200 keys with a strip under a quarter page");
    assert!(
        small >= 180,
        "{label}: only {small}/200 typed characters dirtied a strip under a quarter of the page"
    );
    if !cfg!(debug_assertions) {
        assert!(p95 < 8.0, "{label}: p95 {p95:.2} ms");
    }
}

#[test]
fn word_key_budget_small_document() {
    let b = body(12, 480);
    eprintln!("fixture {} bytes", b.len());
    run(&b, 0, "6 KB");
}

#[test]
fn word_key_budget_60_page_document() {
    let b = body(630, 480);
    run(&b, 20, "60 pages");
}

#[test]
fn word_key_budget_40_page_document() {
    let b = body(420, 480);
    run(&b, 15, "40 pages");
}

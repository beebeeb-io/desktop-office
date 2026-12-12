//! Content ids at a full undo history (dm-238): past the engine's limit each new step drops the oldest, so the
//! depth stays the same while a step is pushed. Make the history one short of full, save, make two more steps
//! (the second drops the oldest), Undo once: the content is the state after the first of the two, not the
//! saved one, so its id must not be the saved id (else Save greys out and Leave asks nothing over lost edits).
//! Each test also walks Undo to the bottom, to show the history was full.
#![cfg(feature = "edit")]

mod common;

use beebeeb_office::edit::{EditDoc, EditKind, Motion, Op};
use beebeeb_office::Limits;

/// Undo until nothing is left; the number of steps taken.
fn undo_all(doc: &mut EditDoc) -> usize {
    let mut n = 0;
    while doc.apply(&Op::Undo).unwrap().can_undo {
        n += 1;
    }
    n + 1
}

/// `edit` makes one undo step a call; the history keeps `limit` of them.
fn check(mut doc: EditDoc, limit: usize, mut edit: impl FnMut(&mut EditDoc, usize) -> u64) {
    for i in 0..limit - 1 {
        edit(&mut doc, i);
    }
    let saved = edit(&mut doc, limit - 1);
    let first = edit(&mut doc, limit);
    let second = edit(&mut doc, limit + 1);
    assert!(first != saved && second != saved && second != first);
    let c = doc.apply(&Op::Undo).unwrap();
    assert!(
        c.content != saved,
        "Undo at a full history reads as the saved state"
    );
    assert_eq!(
        c.content, first,
        "Undo gives the id after the first of the two steps"
    );
    assert_eq!(doc.apply(&Op::Redo).unwrap().content, second);
    assert_eq!(undo_all(&mut doc), limit, "the history was full");
}

#[test]
fn sheet_undo_at_a_full_history_is_not_the_saved_id() {
    let mut wb = gridcraft_model::Workbook::new();
    wb.sheets = vec![std::sync::Arc::new(gridcraft_model::Sheet::new("Data"))];
    let bytes = gridcraft_xlsx::write_xlsx(&wb).expect("writes");
    let doc = EditDoc::open(EditKind::Xlsx, &bytes, &Limits::default()).expect("opens");
    // GridCraft keeps 100 undo steps (`UNDO_LIMIT`).
    check(doc, 100, |doc, i| {
        doc.apply(&Op::SetCell {
            sheet: 0,
            row: i as u32,
            col: 0,
            text: format!("{i}"),
        })
        .expect("set")
        .content
    });
}

#[test]
fn word_undo_at_a_full_history_is_not_the_saved_id() {
    let body = "<w:p><w:r><w:t>Full history</w:t></w:r></w:p>";
    let mut doc = EditDoc::open(
        EditKind::Docx,
        &common::docx_package(body, "", &[]),
        &Limits::default(),
    )
    .expect("opens");
    doc.apply(&Op::Move {
        to: Motion::DocEnd,
        extend: false,
    })
    .unwrap();
    // WordCraft keeps 500 undo steps (`MAX_UNDO`). A paragraph break is a step of its own; the last two
    // steps are typing (a key after a break opens a new typing step) and a break.
    check(doc, 500, |doc, i| {
        let op = if i == 500 {
            Op::InsertText("a".into())
        } else {
            Op::InsertParagraph
        };
        doc.apply(&op).expect("edit").content
    });
}

/// Typing at a full history: one op merges a key into the open typing step and pushes two more (a break and
/// the next line's typing). Neither Undo lands on the saved id: the state under the break holds the merged key.
#[test]
fn word_typing_that_merges_then_breaks_at_a_full_history_is_not_the_saved_id() {
    let body = "<w:p><w:r><w:t>Full history</w:t></w:r></w:p>";
    let mut doc = EditDoc::open(
        EditKind::Docx,
        &common::docx_package(body, "", &[]),
        &Limits::default(),
    )
    .expect("opens");
    doc.apply(&Op::Move {
        to: Motion::DocEnd,
        extend: false,
    })
    .unwrap();
    for _ in 0..499 {
        doc.apply(&Op::InsertParagraph).unwrap();
    }
    let saved = doc.apply(&Op::InsertText("a".into())).unwrap().content;
    let typed = doc.apply(&Op::InsertText("b\nc".into())).unwrap().content;
    let one = doc.apply(&Op::Undo).unwrap().content;
    let two = doc.apply(&Op::Undo).unwrap().content;
    assert!(
        one != saved && one != typed,
        "Undo of the second line reads as saved or as typed"
    );
    assert!(
        two != saved,
        "Undo of the break leaves the merged key, which is not the saved state"
    );
    assert!(two != one);
    assert_eq!(doc.apply(&Op::Redo).unwrap().content, one);
    assert_eq!(doc.apply(&Op::Redo).unwrap().content, typed);
    assert_eq!(undo_all(&mut doc), 500, "the history was full");
}

#[cfg(feature = "edit-slides")]
#[test]
fn slide_undo_at_a_full_history_is_not_the_saved_id() {
    let mut p = deckcraft_model::defaults::blank_presentation(
        deckcraft_model::defaults::WIDE,
        deckcraft_model::Theme::default(),
        false,
    );
    let layout =
        deckcraft_model::defaults::layout_of_kind(&p, deckcraft_model::LayoutType::TitleOnly)
            .expect("layout");
    let slide = deckcraft_model::defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(std::sync::Arc::new(slide));
    let bytes = deckcraft_pptx::export(&p).expect("writes");
    let doc = EditDoc::open(EditKind::Pptx, &bytes, &Limits::default()).expect("opens");
    // DeckCraft keeps 500 undo steps (`History::limit`).
    check(doc, 500, |doc, _| {
        doc.apply(&Op::NewSlide { layout: None })
            .expect("new slide")
            .content
    });
}

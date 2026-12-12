//! The id of the content state each edit answer carries (dm-174): a caret move keeps it, each content change
//! makes a fresh one (each key of a grouped typing step too), Undo gives back the id before the step, Redo the
//! id after it, a new change after an Undo drops the redo ids.
#![cfg(feature = "edit")]

mod common;

use beebeeb_office::edit::{EditDoc, EditKind, Motion, Op};
use beebeeb_office::Limits;
use common::docx_package;

fn open() -> EditDoc {
    let body = "<w:p><w:r><w:t>Hello content state</w:t></w:r></w:p>";
    EditDoc::open(
        EditKind::Docx,
        &docx_package(body, "", &[]),
        &Limits::default(),
    )
    .expect("opens")
}

fn key(doc: &mut EditDoc, t: &str) -> u64 {
    doc.apply(&Op::InsertText(t.into())).unwrap().content
}

#[test]
fn undo_back_to_the_opened_text_gives_the_opened_id() {
    let mut doc = open();
    let opened = doc
        .apply(&Op::Move {
            to: Motion::DocEnd,
            extend: false,
        })
        .unwrap()
        .content;
    let mut seen = vec![opened];
    for c in ["a", "b", "c", "d", "e"] {
        seen.push(key(&mut doc, c));
    }
    // Every key is a fresh id, though the five keys are one undo step.
    let mut sorted = seen.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 6, "{seen:?}");
    let typed = *seen.last().unwrap();

    let c = doc.apply(&Op::Undo).unwrap();
    assert_eq!(c.content, opened);
    assert!(c.can_redo);
    let c = doc.apply(&Op::Redo).unwrap();
    assert_eq!(c.content, typed);
}

/// dm-188: type "teh", save, type a space that AutoCorrect rewrites, Undo once: the text is "teh " as typed,
/// which is not the saved state.
#[test]
fn undo_of_an_autocorrect_step_is_not_the_saved_id() {
    let mut doc = open();
    doc.apply(&Op::Move {
        to: Motion::DocEnd,
        extend: false,
    })
    .unwrap();
    key(&mut doc, " ");
    let saved = key(&mut doc, "teh");
    let after = key(&mut doc, " ");
    let c = doc.apply(&Op::Undo).unwrap();
    assert!(
        c.content != saved,
        "undo of the AutoCorrect step reads as saved"
    );
    assert!(c.content != after);
    assert_eq!(doc.apply(&Op::Redo).unwrap().content, after);
}

#[test]
fn a_caret_move_keeps_the_id() {
    let mut doc = open();
    let typed = key(&mut doc, "xyz");
    for to in [Motion::Left, Motion::DocStart, Motion::LineEnd] {
        assert_eq!(
            doc.apply(&Op::Move { to, extend: false }).unwrap().content,
            typed
        );
    }
    assert_eq!(doc.apply(&Op::SelectAll).unwrap().content, typed);
}

#[test]
fn a_new_change_after_undo_is_a_new_id_and_redo_is_gone() {
    let mut doc = open();
    let opened = doc
        .apply(&Op::Move {
            to: Motion::DocEnd,
            extend: false,
        })
        .unwrap()
        .content;
    let typed = key(&mut doc, "abc");
    assert_eq!(doc.apply(&Op::Undo).unwrap().content, opened);
    let again = key(&mut doc, "q");
    assert!(again != opened && again != typed);
    let before_redo = doc.revision();
    let c = doc.apply(&Op::Redo).unwrap();
    assert!(!c.can_redo);
    assert_eq!(c.content, again);
    assert_eq!(doc.revision(), before_redo);
    // Undo still goes back to the opened id.
    assert_eq!(doc.apply(&Op::Undo).unwrap().content, opened);
}

#[test]
fn separate_steps_walk_back_through_their_own_ids() {
    let mut doc = open();
    let opened = doc
        .apply(&Op::Move {
            to: Motion::DocEnd,
            extend: false,
        })
        .unwrap()
        .content;
    let one = key(&mut doc, "a");
    // A paragraph break closes the typing step: the next key is another step.
    doc.apply(&Op::InsertParagraph).unwrap();
    key(&mut doc, "b");
    let mut ids = vec![];
    loop {
        let c = doc.apply(&Op::Undo).unwrap();
        ids.push(c.content);
        if !c.can_undo {
            break;
        }
    }
    // The walk back ends on the opened id, and the id after the first step is among the ones it passed.
    assert_eq!(*ids.last().unwrap(), opened);
    assert!(
        ids.len() >= 2 && ids.contains(&one),
        "the walk back passes the id after the first step: {ids:?} (one {one})"
    );
}

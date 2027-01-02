//! What shows first when there are saved games: go on with the last one, open another or start anew.

use crate::{
    controls::Controls,
    keys::Keys,
    menu::{Choice, Menu, Over},
    save::{Entry, Library},
    shelf::Shelf,
    view::INK,
};
use macroquad::prelude::{clear_background, is_quit_requested, next_frame};

/// What the player wants to do.
pub enum Wanted {
    /// A saved game, by its name.
    Open(String),
    New,
    Quit,
}

/// Asks what to do. Without any game, there is nothing to ask.
pub async fn welcome(library: &Library, keys: &mut Keys) -> Wanted {
    let (mut menu, mut shelf, mut controls) =
        (Menu::default(), Shelf::default(), Controls::default());
    loop {
        if is_quit_requested() {
            return Wanted::Quit;
        }
        clear_background(INK);
        if controls.shown() {
            controls.steer(keys);
            controls.draw(keys);
        } else if shelf.shown() {
            if let Some(name) = shelf.steer(keys, library) {
                return Wanted::Open(name);
            }
            shelf.draw();
        } else if menu.shown() {
            menu.draw();
            match menu.steer(keys) {
                Some(Choice::Continue) => {
                    let game = last(library);
                    return game.map_or(Wanted::New, |game| Wanted::Open(game.name));
                }
                Some(Choice::Saved) => {
                    shelf.open(library, None);
                    // Games may be thrown away there.
                    menu.close();
                }
                Some(Choice::New) => return Wanted::New,
                Some(Choice::Controls) => controls.open(),
                Some(Choice::Quit) => return Wanted::Quit,
                _ => {}
            }
        } else if library.list().is_empty() {
            return Wanted::New;
        } else {
            menu.open(Over::Nothing {
                last: last(library),
            });
        }
        next_frame().await;
    }
}

/// The game that was played last, if it can be opened.
fn last(library: &Library) -> Option<Entry> {
    library.list().into_iter().find(|game| game.game.is_ok())
}

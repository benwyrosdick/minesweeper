//! Board click state machine, extracted from `App` so the click routing —
//! including shift-click — can be tested without a window.

use crate::game::Game;

/// One frame of raw input relevant to the board.
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub left_pressed: bool,
    pub left_released: bool,
    pub middle_pressed: bool,
    pub middle_released: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub left_down: bool,
    pub right_down: bool,
    pub middle_down: bool,
    pub shift: bool,
    /// Cell under the mouse, if any.
    pub cell: Option<(usize, usize)>,
}

/// Which board buttons are in play, and whether input is swallowed.
#[derive(Default)]
pub struct Board {
    /// Left button went down on the board and hasn't been released yet.
    pub left_board: bool,
    /// Both buttons (or middle) are down: releasing will chord.
    pub chording: bool,
    /// After a chord or mark, ignore further releases until every button is up.
    pub swallow: bool,
}

impl Board {
    /// Consume one frame of board input, applying clicks to the game.
    pub fn frame(&mut self, f: Frame, game: &mut Game, marks: bool) {
        if !game.is_over() {
            if f.left_pressed && !self.swallow {
                if let Some((x, y)) = f.cell {
                    if f.shift && !f.right_down && !game.cell(x, y).revealed {
                        // Shift+click marks like a right click (handy on trackpads).
                        // Swallow the rest of the press so releasing can never reveal
                        // the cell. Revealed numbers take the regular-click path
                        // instead, so they chord.
                        game.toggle_mark(x, y, marks);
                        self.swallow = true;
                    } else {
                        self.left_board = true;
                        if f.right_down {
                            self.chording = true;
                        }
                    }
                }
            }
            if f.right_pressed && !self.swallow {
                if self.left_board && f.left_down {
                    self.chording = true;
                } else if let Some((x, y)) = f.cell {
                    game.toggle_mark(x, y, marks);
                }
            }
            if f.middle_pressed && f.cell.is_some() && !self.swallow {
                self.chording = true;
            }

            let released = f.left_released || f.right_released || f.middle_released;
            if released && self.chording {
                if let Some((x, y)) = f.cell {
                    game.chord(x, y);
                }
                self.chording = false;
                self.left_board = false;
                self.swallow = true;
            } else if f.left_released && self.left_board {
                if let Some((x, y)) = f.cell {
                    if game.cell(x, y).revealed {
                        game.chord(x, y);
                    } else {
                        game.reveal(x, y);
                    }
                }
                self.left_board = false;
            }
        }

        if !f.left_down && !f.right_down && !f.middle_down {
            self.swallow = false;
            self.left_board = false;
            self.chording = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Config, Game, Mark};

    const CONFIG: Config = Config { width: 9, height: 9, mines: 40 };

    /// Opens the board and returns a revealed number cell whose mine
    /// neighbours are all flagged, so clicking it chords.
    fn chordable_number(game: &mut Game) -> (usize, usize) {
        game.reveal(0, 0);
        let mut found = None;
        'find: for y in 0..CONFIG.height {
            for x in 0..CONFIG.width {
                if game.cell(x, y).revealed && game.cell(x, y).adjacent > 0 {
                    found = Some((x, y));
                    break 'find;
                }
            }
        }
        let (x, y) = found.expect("the opening flood should expose at least one number");
        let neigh: Vec<_> = game.neighbors(x, y).collect();
        for (nx, ny) in neigh {
            if game.cell(nx, ny).mine {
                game.toggle_mark(nx, ny, false);
            }
        }
        (x, y)
    }

    /// A full left click: press frame, then release frame.
    fn click(board: &mut Board, game: &mut Game, shift: bool, x: usize, y: usize) {
        board.frame(
            Frame {
                left_pressed: true,
                left_down: true,
                shift,
                cell: Some((x, y)),
                ..Frame::default()
            },
            game,
            false,
        );
        board.frame(Frame { left_released: true, ..Frame::default() }, game, false);
    }

    /// The observable game state: every cell's revealed flag and mark.
    fn state(game: &Game) -> Vec<(bool, Mark)> {
        let mut cells = Vec::new();
        for y in 0..CONFIG.height {
            for x in 0..CONFIG.width {
                cells.push((game.cell(x, y).revealed, game.cell(x, y).mark));
            }
        }
        cells
    }

    #[test]
    fn shift_click_on_a_number_chords_like_a_regular_click() {
        let mut regular = Game::new(CONFIG, 7);
        let mut shifted = Game::new(CONFIG, 7);
        let (x, y) = chordable_number(&mut regular);
        let (x2, y2) = chordable_number(&mut shifted);
        assert_eq!((x, y), (x2, y2), "same seed must mean same board");

        click(&mut Board::default(), &mut regular, false, x, y);
        click(&mut Board::default(), &mut shifted, true, x, y);

        assert_eq!(state(&regular), state(&shifted));
    }

    #[test]
    fn shift_click_on_a_hidden_cell_flags_it_and_never_reveals() {
        let mut game = Game::new(CONFIG, 7);
        let mut board = Board::default();
        board.frame(
            Frame {
                left_pressed: true,
                left_down: true,
                shift: true,
                cell: Some((4, 4)),
                ..Frame::default()
            },
            &mut game,
            false,
        );
        assert_eq!(game.cell(4, 4).mark, Mark::Flag);
        board.frame(Frame { left_released: true, ..Frame::default() }, &mut game, false);
        assert!(!game.cell(4, 4).revealed);
    }
}
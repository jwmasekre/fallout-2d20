//! Writing a campaign (7.4.0): the framework the quest books share, for the
//! GM to fill in. Structure, questions and page numbers only, never the
//! books' text.
//!
//! * `model` is what a campaign is made of
//! * `slots` are the questions asked about each part
//! * `templates` are the shapes to start from
//! * `pacing` says what level the characters will be at each point
//! * `check` lists what's still missing
//! * `ideas` rolls suggestions, `layout` draws the map, `export` writes it out

pub mod check;
pub mod export;
pub mod ideas;
pub mod layout;
pub mod model;
pub mod pacing;
pub mod slots;
pub mod templates;

pub use check::{check, Advice};
pub use model::{Campaign, Entry, EntryKind, Fight, Foe, Kind, Link, LinkKind, LogKind, LogLine, Node, Outline, Status};
pub use pacing::{pace, At, Gap, Pace, Real};
pub use slots::{slots_of, Example, Slot};

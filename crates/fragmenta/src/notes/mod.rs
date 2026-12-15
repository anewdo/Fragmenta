mod components;
mod editor;
mod page;
mod state;

pub(crate) use page::NotesPage;
pub(crate) use state::NotesStore;
pub use state::{NoteDraft, NoteKey, NotesEvent, NotesState, SaveStatus};

//! What the player keeps from one screen to the next, and from one start to the next.

mod player_saves;
mod save_number;
mod save_slot;
mod saved_data;
mod saved_slots;

pub use player_saves::PlayerSaves;
pub use save_number::SaveNumber;
pub use save_slot::SaveSlot;
pub use saved_data::SavedData;
pub use saved_slots::SavedSlots;

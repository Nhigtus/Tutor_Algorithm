//! El documento: el texto Python es siempre el original.
//! Los bloques y las pistas se calculan a partir de él.

pub mod blocks;
mod c;
pub mod edit;
pub mod hints;
pub mod palette;

pub use blocks::{Block, Category, Part, Program};

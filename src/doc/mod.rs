//! El documento: el texto Python es siempre el original.
//! Los bloques y las pistas se calculan a partir de él.

pub mod blocks;
pub mod hints;

pub use blocks::{Block, Category, Part, Program};

#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod annotate;
pub mod canvas;
pub mod diagram;
pub mod geom;
pub mod math;
pub mod plot;
pub mod spec;
pub mod style;

pub use annotate::*;
pub use canvas::*;
pub use diagram::*;
pub use geom::*;
pub use plot::*;
pub use style::*;

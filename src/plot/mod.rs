//! Pure-Rust publication plotting built directly on [`Canvas`](crate::Canvas).
//!
//! Provides single-panel [`Axes`], multi-panel [`Figure`] layouts, line and scatter series
//! ([`LinePlot`]), shaded bands ([`FillBetween`]), bar charts ([`BarPlot`]), histograms
//! ([`Histogram`]), 2D grid and triangulated contours ([`ContourPlot`], [`Colormap`]),
//! reference lines ([`RefLine`]), slope icons ([`SlopeIcon`]), magnified insets ([`InsetSpec`]),
//! automatic nice ticks ([`TickSpec`], [`Scale`]), and least-overlap legends ([`Legend`], [`LegendPos`]).

pub mod axes;
pub mod bar;
pub mod colormap;
pub mod contour;
pub mod figure;
pub mod hist;
pub mod inset;
pub mod legend;
pub mod series;
pub mod shapes;
pub mod slope_icon;
pub mod surface3d;
pub mod ticks;

pub use axes::{Axes, DataMap, FrameSpines, PlotArrow, PlotText, TitleAlign};
pub use bar::{BarLabelPos, BarPlot};
pub use colormap::Colormap;
pub use contour::{ColorbarPos, ContourPlot};
pub use figure::Figure;
pub use hist::{BinSpec, HistStyle, Histogram};
pub use inset::{Corner, InsetSpec};
pub use legend::{BoxAnchor, Legend, LegendEntry, LegendPos, LegendSwatch};
pub use series::{FillBetween, LinePlot, RayEndpoint, RefLine, Span};
pub use shapes::{CurveSeg, DataShape};
pub use slope_icon::SlopeIcon;
pub use surface3d::{Axes3D, Camera3D, Curve3D, Surface3D, Triad3D};
pub use ticks::{generate_ticks, generate_ticks_with_break, AxisBreak, Scale, Tick, TickSet, TickSpec};

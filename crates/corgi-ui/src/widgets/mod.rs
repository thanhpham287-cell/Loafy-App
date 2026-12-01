//! Reusable lightweight widgets for `corgi-ui`.

pub mod badge;
pub mod button;
pub mod calendar;
pub mod card;
pub mod markdown;
pub mod modal;
pub mod progress_ring;
pub mod segmented;
pub mod switch;
pub mod toast;

pub use badge::{Badge, BadgeTone, QuadrantBadge, Tag, TagResponse};
pub use button::{ActionButton, ButtonSize, ButtonVariant};
pub use calendar::{days_in_month, DateBadge, MiniCalendar, WeekStrip};
pub use card::{Card, StatCard};
pub use markdown::{render_markdown, MarkdownViewer};
pub use modal::Modal;
pub use progress_ring::ProgressRing;
pub use segmented::{SegmentedControl, SegmentedOption, SegmentedSize};
pub use switch::Switch;
pub use toast::{ToastItem, ToastKind, ToastManager};

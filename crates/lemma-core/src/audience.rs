//! Audience-scaled text sizes (scene units on a 720-unit short side). The scene setting `audience`
//! picks the row; the younger the audience, the larger the defaults and the higher the readable minimum.

pub const AUDIENCES: [&str; 5] = ["primary", "middle", "secondary", "higher", "university"];
pub const DEFAULT_AUDIENCE: &str = "secondary";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// Default caption size.
    pub caption: f32,
    /// Default axis tick-label size.
    pub tick: f32,
    /// Default size of live value text (`text_value`).
    pub value: f32,
    /// Smallest text size `lint_scene` accepts for this audience.
    pub min_text: f32,
}

/// Sizes for an audience name; unknown or missing names give the default (secondary).
pub fn sizes(audience: Option<&str>) -> Sizes {
    match audience.unwrap_or(DEFAULT_AUDIENCE) {
        "primary" => Sizes { caption: 38.0, tick: 32.0, value: 40.0, min_text: 26.0 },
        "middle" => Sizes { caption: 32.0, tick: 28.0, value: 34.0, min_text: 22.0 },
        "higher" => Sizes { caption: 26.0, tick: 22.0, value: 28.0, min_text: 18.0 },
        "university" => Sizes { caption: 24.0, tick: 22.0, value: 26.0, min_text: 18.0 },
        _ => Sizes { caption: 28.0, tick: 24.0, value: 30.0, min_text: 20.0 },
    }
}

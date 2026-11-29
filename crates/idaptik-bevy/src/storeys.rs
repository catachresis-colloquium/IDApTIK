//! Storeys, stacked.
//!
//! The sim keeps a building's storeys as disjoint stretches of one world line
//! (`ScenarioDefinition::storeys`): every x-based rule then works per storey
//! unchanged. The scene draws them one above the other instead. A [`Bands`]
//! maps a world x to where it is drawn: slid left so every storey starts
//! under the lowest one's left end (a lift's stops, aligned in the building,
//! line up on screen), and raised a storey's height per level.
//!
//! A floor without storeys has no bands, and every mapping is the identity:
//! the canonical floor draws exactly as before.

use idaptik_core::scenario::definition::ScenarioDefinition;
use idaptik_core::scenario::state::RuntimeState;

/// How far up one storey is drawn over the one below it: a room's height
/// and a slab between them.
pub const STOREY_RISE: f32 = crate::scene::ROOM_H as f32 + 30.0;
/// The most storeys drawn stacked; any beyond draw on the top one's row.
const MAX_STOREYS: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Band {
    lo: f64,
    hi: f64,
    /// Subtracted from a world x on this storey.
    shift: f64,
    /// Scene-space height this storey is raised by.
    rise: f32,
}

/// World x → drawn x and row, for a definition's storeys.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bands {
    bands: [Band; MAX_STOREYS],
    n: usize,
    /// The building's drawn width (the right end of its widest storey).
    width: f64,
}

impl Bands {
    pub fn of(def: &ScenarioDefinition) -> Self {
        let mut out = Self {
            width: def.world.width,
            ..Self::default()
        };
        let Some(base) = def.storeys.iter().min_by_key(|s| s.level) else {
            return out;
        };
        let (base_lo, base_level) = (base.span.0, base.level);
        out.width = 0.0;
        for s in def.storeys.iter().take(MAX_STOREYS) {
            let shift = s.span.0 - base_lo;
            out.bands[out.n] = Band {
                lo: s.span.0,
                hi: s.span.1,
                shift,
                rise: (s.level - base_level).max(0) as f32 * STOREY_RISE,
            };
            out.n += 1;
            out.width = out.width.max(s.span.1 - shift);
        }
        out
    }

    /// Whether there are storeys to stack.
    pub fn stacked(&self) -> bool {
        self.n > 0
    }

    /// The building's drawn width: the world's, without storeys.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The band `x` is on: the one containing it, else the nearest (a sprite
    /// can hang a little past a storey's end).
    fn band(&self, x: f64) -> Option<&Band> {
        let bands = &self.bands[..self.n];
        bands.iter().find(|b| x >= b.lo && x <= b.hi).or_else(|| {
            bands.iter().min_by(|a, b| {
                let d = |k: &Band| (k.lo - x).max(x - k.hi);
                d(a).total_cmp(&d(b))
            })
        })
    }

    /// Where world `x` is drawn along the row, and how far its row is raised.
    pub fn at(&self, x: f64) -> (f64, f32) {
        self.band(x).map_or((x, 0.0), |b| (x - b.shift, b.rise))
    }

    /// How far the storey holding world `x` is raised.
    pub fn rise(&self, x: f64) -> f32 {
        self.at(x).1
    }

    /// The bands as (world lo, world hi, rise), bottom first as defined.
    pub fn spans(&self) -> impl Iterator<Item = (f64, f64, f32)> + '_ {
        self.bands[..self.n].iter().map(|b| (b.lo, b.hi, b.rise))
    }
}

/// The building's drawn width.
pub fn drawn_width(def: &ScenarioDefinition) -> f64 {
    Bands::of(def).width()
}

/// Where lift `l`'s car is: its drawn x and how far its row is raised, eased
/// between stops while under way.
pub fn car_at(
    def: &ScenarioDefinition,
    state: &RuntimeState,
    bands: &Bands,
    l: usize,
) -> (f64, f32) {
    let (Some(lift), Some(car)) = (def.lifts.get(l), state.lifts.get(l)) else {
        return (0.0, 0.0);
    };
    let stop = |k: usize| lift.stops.get(k).map_or((0.0, 0.0), |s| bands.at(s.x));
    let from = stop(car.at);
    let Some(trip) = car.trip else {
        return from;
    };
    let to = stop(trip.to);
    let level = |k: usize| {
        lift.stops
            .get(k)
            .and_then(|s| def.storey(&s.storey))
            .map_or(0, |i| def.storeys[i].level)
    };
    let storeys = (level(trip.to) - level(car.at)).unsigned_abs().max(1);
    let total = (lift.travel_time * f64::from(storeys)).max(1e-6);
    let k = (1.0 - trip.left / total).clamp(0.0, 1.0);
    // Ease in and out, as a car does.
    let k = k * k * (3.0 - 2.0 * k);
    (
        from.0 + (to.0 - from.0) * k,
        from.1 + (to.1 - from.1) * k as f32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use idaptik_core::scenario::definition::StoreyDef;
    use idaptik_core::scenario::ghost_lobby::ghost_lobby;

    #[test]
    fn a_floor_without_storeys_maps_to_itself() {
        let def = ghost_lobby();
        let b = Bands::of(&def);
        assert!(!b.stacked());
        assert_eq!(b.width(), def.world.width);
        assert_eq!(b.at(400.0), (400.0, 0.0));
    }

    #[test]
    fn the_upper_storey_slides_under_the_lower_and_stands_on_it() {
        let mut def = ghost_lobby();
        def.storeys = vec![
            StoreyDef {
                id: "ground".into(),
                name: "Ground".into(),
                level: 0,
                span: (20.0, 925.0),
            },
            StoreyDef {
                id: "first".into(),
                name: "First".into(),
                level: 1,
                span: (1325.0, 2043.0),
            },
        ];
        let b = Bands::of(&def);
        assert!(b.stacked());
        assert_eq!(b.at(627.0), (627.0, 0.0));
        assert_eq!(b.at(1932.0), (627.0, STOREY_RISE));
        assert_eq!(b.width(), 925.0);
        // Just past a storey's end still draws on it.
        assert_eq!(b.rise(2050.0), STOREY_RISE);
    }
}

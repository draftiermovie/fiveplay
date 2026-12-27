//! The weather and time of day of a match: the same for everyone in it, so
//! the server picks it. Each map has its own usual look, and other versions.
use crate::*;

/// The map as it was designed.
pub const USUAL: u8 = 0;
pub const RAIN: u8 = 1;
pub const FOG: u8 = 2;
pub const NIGHT: u8 = 3;
/// For maps where it is usually night.
pub const DAY: u8 = 4;

/// The versions of `map`. Indoors there is no weather.
pub fn of(map: u8) -> &'static [u8] {
    match map {
        MAP_METRO | MAP_RANGE => &[USUAL],
        MAP_SECTOR05 | MAP_GLACIER | MAP_DOWNTOWN => &[USUAL, RAIN, FOG, DAY],
        // The city and snow themes of player-made maps are dark already.
        _ if map >= plan::FIRST && plan::get(map).is_some_and(|p| matches!(p.theme, 1 | 2)) => {
            &[USUAL, RAIN, FOG, DAY]
        }
        _ => &[USUAL, RAIN, FOG, NIGHT],
    }
}
/// `sky` if `map` has it, else its usual look.
pub fn fit(map: u8, sky: u8) -> u8 {
    if of(map).contains(&sky) { sky } else { USUAL }
}
/// A random one; the usual look is the likeliest.
pub fn roll(map: u8, random: usize) -> u8 {
    let all = of(map);
    all.get((random % 5).saturating_sub(1))
        .copied()
        .unwrap_or(USUAL)
}
/// Short names for settings and logs.
pub const KEYS: [&str; 5] = ["usual", "rain", "fog", "night", "day"];
pub fn from_key(key: &str) -> Option<u8> {
    let key = key.trim().to_ascii_lowercase();
    KEYS.iter().position(|k| *k == key).map(|k| k as u8)
}
/// How far one can see an enemy (m): bots see no further than people do.
pub fn sight(map: u8, sky: u8) -> f32 {
    match sky {
        FOG if map == MAP_HAVEN => 38.,
        FOG => 24.,
        NIGHT => 34.,
        RAIN => 40.,
        _ => f32::INFINITY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_map_has_its_usual_look_and_rolls_only_its_own() {
        for map in MAPS.into_iter().chain([MAP_HAVEN, MAP_RANGE, plan::FIRST]) {
            assert_eq!(of(map)[0], USUAL);
            let rolled: Vec<u8> = (0..20).map(|r| roll(map, r)).collect();
            assert!(rolled.iter().all(|s| of(map).contains(s)));
            assert!(of(map).iter().all(|s| rolled.contains(s)));
            assert!((0..9).all(|s| of(map).contains(&fit(map, s))));
        }
        assert!(
            KEYS.iter()
                .enumerate()
                .all(|(i, k)| from_key(k) == Some(i as u8))
        );
    }
}

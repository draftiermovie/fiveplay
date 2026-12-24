//! Weapon attachments, picked per gun in the Loadout: one of a scope, a
//! silencer or an extended magazine. They change how the player's own gun
//! handles; damage and fire rate stay the server's (`WEAPON_RULES`).
use crate::weapons::Weapon;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Attachment {
    #[default]
    None,
    Scope,
    Silencer,
    Magazine,
}
impl Attachment {
    pub const ALL: [Attachment; 4] = [
        Attachment::None,
        Attachment::Scope,
        Attachment::Silencer,
        Attachment::Magazine,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Attachment::None => "NO ATTACHMENT",
            Attachment::Scope => "SCOPE",
            Attachment::Silencer => "SILENCER",
            Attachment::Magazine => "EXTENDED MAG",
        }
    }
    /// What it does, for the Loadout.
    pub fn about(self) -> &'static str {
        match self {
            Attachment::None => "Standard issue.",
            Attachment::Scope => "Stronger zoom and tighter aimed shots. Slower to raise.",
            Attachment::Silencer => {
                "Quiet, less recoil, and your shots stay off enemy minimaps. Shorter range."
            }
            Attachment::Magazine => "Half as many rounds again. Slower reload.",
        }
    }
    /// Name in the save file.
    pub fn key(self) -> &'static str {
        match self {
            Attachment::None => "none",
            Attachment::Scope => "scope",
            Attachment::Silencer => "silencer",
            Attachment::Magazine => "magazine",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }
    /// Can it be fitted to weapon `i`?
    pub fn fits(self, i: usize) -> bool {
        match i {
            crate::weapons::LAUNCHER | crate::weapons::SHIELD => self == Attachment::None,
            crate::weapons::CROSSBOW => matches!(self, Attachment::None | Attachment::Scope),
            _ => true,
        }
    }
    /// `weapon` with this attached.
    pub fn fit(self, mut weapon: Weapon) -> Weapon {
        match self {
            Attachment::None => {}
            Attachment::Scope => weapon.aim_spread *= 0.5,
            Attachment::Silencer => {
                weapon.recoil *= 0.8;
                weapon.range *= 0.75;
            }
            Attachment::Magazine => {
                weapon.magazine += weapon.magazine.div_ceil(2);
                weapon.reload *= 1.2;
            }
        }
        weapon
    }
    /// Field of view while aiming, as a share of the normal one.
    pub fn aim_zoom(self) -> f32 {
        if self == Attachment::Scope {
            0.38
        } else {
            0.65
        }
    }
    /// How fast the view zooms in (per second).
    pub fn aim_speed(self) -> f32 {
        if self == Attachment::Scope { 9. } else { 15. }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::WEAPONS;
    #[test]
    fn attachments_trade_one_thing_for_another() {
        for w in WEAPONS {
            let quiet = Attachment::Silencer.fit(w);
            assert!(quiet.recoil < w.recoil && quiet.range < w.range);
            let big = Attachment::Magazine.fit(w);
            assert!(big.magazine > w.magazine && big.reload > w.reload);
            for a in Attachment::ALL {
                // What the server checks never changes.
                let f = a.fit(w);
                assert_eq!((f.damage, f.interval), (w.damage, w.interval));
                assert!(f.range <= w.range);
                assert_eq!(Attachment::from_key(a.key()), Some(a));
            }
        }
    }
}

//! The user's own presets as stored on disk: plain JSON, shared by every project. Port of the
//! user preset part of `src/store.lua`.

use super::{Preset, PresetPad};
use crate::pads::COUNT;
use crate::theory;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// One stored pad spec. Every field but the degree is optional, as in Lua.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredPad {
    pub d: u8,
    #[serde(skip_serializing_if = "is_zero")]
    pub a: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub s: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<u8>,
    #[serde(skip_serializing_if = "is_zero")]
    pub i: i8,
    #[serde(skip_serializing_if = "is_zero")]
    pub o: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<u8>,
    #[serde(skip_serializing_if = "is_zero")]
    pub ba: i8,
}

fn is_zero(v: &i8) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// One stored preset.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredPreset {
    pub name: String,
    pub mode: Option<usize>,
    /// Up to 16 entries. `null` is an empty pad.
    pub pads: Vec<Option<StoredPad>>,
}

impl StoredPreset {
    pub fn from_preset(p: &Preset) -> Self {
        StoredPreset {
            name: p.name.to_string(),
            mode: p.mode,
            pads: p
                .pads
                .iter()
                .map(|spec| {
                    spec.map(|s| StoredPad {
                        d: s.d,
                        a: s.a,
                        t: s.t.map(str::to_string),
                        s: s.s,
                        x: s.x,
                        i: s.i,
                        o: s.o,
                        b: s.b,
                        ba: s.ba,
                    })
                })
                .collect(),
        }
    }

    /// The preset, with bad entries repaired: an unknown chord type or degree empties the pad.
    pub fn to_preset(&self) -> Preset {
        let pads = std::array::from_fn(|i| {
            let s = self.pads.get(i)?.as_ref()?;
            if !(1..=7).contains(&s.d) || s.b.is_some_and(|b| !(1..=7).contains(&b)) {
                return None;
            }
            let t = match &s.t {
                Some(id) => Some(theory::chord_type(theory::type_index(id)?).id),
                None => None,
            };
            Some(PresetPad {
                d: s.d,
                a: s.a.clamp(-1, 1),
                t,
                s: s.s,
                x: s.x.filter(|x| matches!(x, 9 | 11 | 13)),
                i: s.i.clamp(0, 3),
                o: s.o.clamp(-9, 9),
                b: s.b,
                ba: s.ba.clamp(-1, 1),
            })
        });
        Preset {
            name: Cow::Owned(self.name.clone()),
            desc: Cow::Borrowed(""),
            mode: self.mode.filter(|m| (1..=7).contains(m)),
            legacy_octaves: false,
            pads,
        }
    }
}

/// The user's presets, kept in alphabetical order (case ignored).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPresets {
    pub version: u32,
    pub presets: Vec<StoredPreset>,
}

impl UserPresets {
    pub fn from_json(text: &str) -> Self {
        let mut p: UserPresets = serde_json::from_str(text).unwrap_or_default();
        p.sort();
        p
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    fn sort(&mut self) {
        self.presets.sort_by_key(|p| p.name.to_lowercase());
    }

    /// Save a preset. One with the same name is replaced.
    pub fn save(&mut self, preset: &Preset) {
        self.presets.retain(|p| p.name != preset.name);
        self.presets.push(StoredPreset::from_preset(preset));
        self.sort();
        self.version = 1;
    }

    /// Delete a preset by name. Returns whether it existed.
    pub fn delete(&mut self, name: &str) -> bool {
        let before = self.presets.len();
        self.presets.retain(|p| p.name != name);
        before != self.presets.len()
    }

    pub fn find(&self, name: &str) -> Option<Preset> {
        self.presets.iter().find(|p| p.name == name).map(StoredPreset::to_preset)
    }

    pub fn names(&self) -> Vec<&str> {
        self.presets.iter().map(|p| p.name.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

/// The preset a name refers to: a factory preset wins on a clash, then the user's.
pub fn resolve(name: &str, user: &UserPresets) -> Option<Preset> {
    super::find(name).cloned().or_else(|| user.find(name))
}

const _: () = assert!(COUNT == 16);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{capture, find, render};

    #[test]
    fn round_trip_through_json() {
        let jazz = find("Jazz ii V I")
            .or_else(|| crate::presets::FACTORY.iter().find(|p| p.name.contains("Jazz")));
        let jazz = jazz.unwrap();
        let pads = render(jazz, 2, 1, 4);
        let mine = capture(&pads, 2, 1, "mine");
        let mut user = UserPresets::default();
        user.save(&mine);
        let back = UserPresets::from_json(&user.to_json());
        let loaded = back.find("mine").unwrap();
        assert_eq!(render(&loaded, 2, 1, 4), pads);
        assert_eq!(render(&loaded, 7, 1, 4), render(jazz, 7, 1, 4));
    }

    #[test]
    fn save_replaces_and_sorts() {
        let mut user = UserPresets::default();
        let p = |name: &str| Preset {
            name: name.to_string().into(),
            ..crate::presets::default().clone()
        };
        user.save(&p("b"));
        user.save(&p("A"));
        user.save(&p("b"));
        assert_eq!(user.names(), ["A", "b"]);
        assert!(user.delete("A"));
        assert!(!user.delete("A"));
    }

    #[test]
    fn bad_json_is_repaired() {
        let user = UserPresets::from_json(
            r#"{"presets":[{"name":"x","mode":9,"pads":[{"d":9},{"d":1,"t":"nope"},{"d":2,"i":7}]}]}"#,
        );
        let p = user.find("x").unwrap();
        assert_eq!(p.mode, None);
        assert_eq!(p.pads[0], None);
        assert_eq!(p.pads[1], None);
        assert_eq!(p.pads[2].unwrap().i, 3);
        assert_eq!(UserPresets::from_json("not json"), UserPresets::default());
    }
}

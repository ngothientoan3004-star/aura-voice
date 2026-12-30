//! What each JBL model can do. Product ids, names, protocols and colours come from the JBL Portable
//! app's product list as published by OpenJBL (MIT, github.com/NiceDayZc/openjbl).

use serde::Serialize;

/// The command language a speaker understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// Frames starting with `AA`: everything up to 2024.
    Aa,
    /// Frames starting with `00 DD`: the Go 5 and its generation.
    P4,
}

/// How the equalizer is set. Only formats that were tried on a real speaker are offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EqKind {
    /// Go 4: four presets and five bands of ±6 dB.
    Presets5,
    /// Go 5: seven bands in fixed steps.
    Steps7,
    Unknown,
}

#[derive(Debug, Clone, Copy)]
pub struct Model {
    pub id: u16,
    pub name: &'static str,
    pub protocol: Protocol,
    links: u8,
    pub eq: EqKind,
}

const NONE: u8 = 0;
const PARTY: u8 = 1;
const CAST: u8 = 2;

impl Model {
    pub fn partyboost(&self) -> bool {
        self.links & PARTY != 0
    }
    pub fn auracast(&self) -> bool {
        self.links & CAST != 0
    }
}

const fn m(id: u16, name: &'static str, protocol: Protocol, links: u8, eq: EqKind) -> Model {
    Model { id, name, protocol, links, eq }
}

use EqKind::{Presets5, Steps7, Unknown};
use Protocol::{Aa, P4};

pub const MODELS: &[Model] = &[
    m(0x0023, "JBL Flip 3", Aa, NONE, Unknown),
    m(0x0024, "JBL Xtreme", Aa, NONE, Unknown),
    m(0x1EBC, "JBL Charge 3", Aa, NONE, Unknown),
    m(0x1ED1, "JBL Flip 4", Aa, NONE, Unknown),
    m(0x1ED2, "JBL Pulse 3", Aa, NONE, Unknown),
    m(0x1EE7, "JBL Boombox", Aa, NONE, Unknown),
    m(0x1EFC, "JBL Xtreme 2", Aa, NONE, Unknown),
    m(0x1F17, "JBL Charge 4", Aa, NONE, Unknown),
    m(0x1F26, "JBL Xtreme 2", Aa, NONE, Unknown),
    m(0x1F27, "JBL Boombox", Aa, NONE, Unknown),
    m(0x1F29, "JBL Charge 4", Aa, NONE, Unknown),
    m(0x1F31, "JBL Flip 5", Aa, PARTY, Unknown),
    m(0x1F53, "JBL Boombox 2", Aa, PARTY, Unknown),
    m(0x1F56, "JBL Pulse 4", Aa, PARTY, Unknown),
    m(0x202F, "JBL Xtreme 3", Aa, PARTY, Unknown),
    m(0x2038, "JBL Xtreme 2", Aa, NONE, Unknown),
    m(0x2040, "JBL Charge 5", Aa, PARTY, Unknown),
    m(0x204F, "JBL Flip 6", Aa, PARTY, Unknown),
    m(0x2050, "JBL Pulse 5", Aa, PARTY, Unknown),
    m(0x206D, "JBL Boombox 3", Aa, PARTY, Unknown),
    m(0x2075, "JBL Boombox 3 Wi-Fi", Aa, NONE, Unknown),
    m(0x208C, "JBL Charge 5 Wi-Fi", Aa, NONE, Unknown),
    m(0x20DC, "JBL Xtreme 4", Aa, PARTY | CAST, Unknown),
    m(0x20E3, "JBL Charge 6", Aa, CAST, Unknown),
    m(0x20E4, "JBL Go 4", Aa, CAST, Presets5),
    m(0x20F5, "JBL Clip 5", Aa, CAST, Unknown),
    m(0x2107, "JBL Flip 7", Aa, CAST, Unknown),
    m(0x210A, "JBL Go 4", Aa, CAST, Presets5),
    m(0x2132, "JBL Grip", P4, CAST, Steps7),
    m(0x214C, "JBL Tuner 3", Aa, CAST, Unknown),
    m(0x214E, "JBL Boombox 4", P4, CAST, Unknown),
    m(0x215C, "JBL Go 4 Duo (L)", Aa, CAST, Unknown),
    m(0x2168, "JBL Go 5", P4, CAST, Steps7),
    m(0x2169, "JBL Xtreme 5", P4, CAST, Unknown),
    m(0x2181, "JBL Go 4 Duo (R)", Aa, CAST, Unknown),
    m(0x2185, "JBL Flip Essential 3 SE", P4, CAST, Steps7),
    m(0x218A, "JBL Charge Essential 3 SE", P4, CAST, Steps7),
];

/// Speakers that are not in the list yet: shown, with volume and battery only.
const OTHER: Model = m(0, "JBL speaker", Aa, NONE, Unknown);

pub fn by_id(id: u16) -> &'static Model {
    MODELS.iter().find(|m| m.id == id).unwrap_or(&OTHER)
}

/// The model in a Bluetooth name such as "Anna's JBL Go 4". The longest match wins, so a
/// "Charge 5 Wi-Fi" is not taken for a "Charge 5".
pub fn by_name(name: &str) -> Option<&'static Model> {
    let name = name.to_lowercase();
    MODELS.iter().filter(|m| name.contains(&m.name.to_lowercase())).max_by_key(|m| m.name.len())
}

pub fn color(id: u16, finish: u8) -> Option<&'static str> {
    let (_, colors) = COLORS.iter().find(|(model, _)| *model == id)?;
    colors.iter().find(|(f, _)| *f == finish).map(|(_, name)| *name)
}

#[rustfmt::skip]
const COLORS: &[(u16, &[(u8, &str)])] = &[
    (0x208C, &[(0x00, "Black")]),
    (0x2075, &[(0x00, "Black")]),
    (0x2050, &[(0x00, "Black"), (0x01, "Black"), (0x02, "White")]),
    (0x206D, &[(0x00, "Black"), (0x01, "Black"), (0x08, "Squad")]),
    (0x214E, &[(0x14, "Brown"), (0x00, "Black"), (0x01, "White"), (0x1A, "Squad"), (0x02, "Blue"), (0x1F, "Orange"), (0x05, "Purple")]),
    (0x2132, &[(0x18, "Yellow"), (0x19, "Rose"), (0x00, "Black"), (0x02, "Blue"), (0x1A, "Squad"), (0x04, "Green"), (0x1C, "PeachOrange"), (0x05, "Purple"), (0x03, "Red"), (0x1B, "Turquoise"), (0x01, "White")]),
    (0x2168, &[(0x18, "Yellow"), (0x19, "Rose"), (0x00, "Black"), (0x02, "Blue"), (0x1A, "Squad"), (0x1C, "PeachOrange"), (0x05, "Purple"), (0x03, "Red"), (0x1B, "Turquoise"), (0x01, "White")]),
    (0x2169, &[(0x00, "Black"), (0x02, "Blue"), (0x1A, "Squad")]),
    (0x204F, &[(0x10, "Pink"), (0x13, "Black Camouflage"), (0x14, "Martin Garrix"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x05, "Green"), (0x07, "Grey"), (0x09, "Teal")]),
    (0x2040, &[(0x10, "Pink"), (0x12, "Tomorrowland"), (0x13, "Black Camouflage"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x05, "Green"), (0x07, "Grey"), (0x09, "Teal")]),
    (0x202F, &[(0x00, "Black"), (0x01, "Black"), (0x03, "Blue"), (0x07, "Grey"), (0x08, "Squad")]),
    (0x1F53, &[(0x00, "Black"), (0x01, "Black"), (0x08, "Squad")]),
    (0x1F56, &[(0x00, "Black"), (0x01, "Black"), (0x02, "White")]),
    (0x1F31, &[(0x10, "Pink"), (0x11, "Blackstar"), (0x12, "Tomorrowland"), (0x13, "Squad"), (0x14, "ECOBLU"), (0x15, "ECOGRN"), (0x16, "White Camouflage"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x05, "Green"), (0x06, "Mustard Yellow"), (0x07, "Grey"), (0x08, "Sand"), (0x09, "Teal")]),
    (0x1F17, &[(0x10, "Pink"), (0x11, "Squad"), (0x12, "Magenta"), (0x13, "Black Camouflage"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x05, "Green"), (0x06, "Mustard Yellow"), (0x07, "Grey"), (0x08, "Sand"), (0x09, "Teal")]),
    (0x1F29, &[(0x10, "Pink"), (0x11, "Squad"), (0x12, "Magenta"), (0x13, "Black Camouflage"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x05, "Green"), (0x06, "Mustard Yellow"), (0x07, "Grey"), (0x08, "Sand"), (0x09, "Teal")]),
    (0x1ED2, &[(0x00, "Black"), (0x01, "Black"), (0x02, "White")]),
    (0x1EE7, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Forest Green"), (0x08, "Squad")]),
    (0x1F27, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Forest Green"), (0x08, "Squad")]),
    (0x1EFC, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "Teal"), (0x08, "Squad")]),
    (0x1F26, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "Teal"), (0x08, "Squad")]),
    (0x2038, &[(0x12, "Gun Metal"), (0x00, "Black")]),
    (0x1ED1, &[(0x0A, "Trio"), (0x10, "Trio"), (0x0B, "Mosaic"), (0x11, "Mosaic"), (0x12, "Oceanblue"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "Teal"), (0x05, "Grey"), (0x06, "White"), (0x07, "Malta"), (0x08, "Squad"), (0x09, "Zap")]),
    (0x1EBC, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Teal"), (0x04, "Blue"), (0x05, "Grey"), (0x06, "Mosaic"), (0x07, "Squad"), (0x08, "Zap"), (0x09, "Malta")]),
    (0x0024, &[(0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "Squad"), (0x05, "Malta")]),
    (0x0023, &[(0x10, "Squad"), (0x11, "Zap"), (0x12, "Trio"), (0x13, "Mosaic"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Orange"), (0x04, "Pink"), (0x05, "Gray"), (0x06, "Blue"), (0x07, "Yellow"), (0x08, "Teal"), (0x09, "Malta")]),
    (0x20DC, &[(0x12, "Tomorrowland"), (0x13, "Squad"), (0x00, "Black"), (0x01, "Black"), (0x03, "Blue"), (0x07, "Grey")]),
    (0x20E4, &[(0x10, "Pink"), (0x13, "Camouflage"), (0x14, "Purple"), (0x15, "Funky Black"), (0x16, "Wimbledon Green"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White")]),
    (0x210A, &[(0x10, "Pink"), (0x13, "Camouflage"), (0x14, "Purple"), (0x15, "Funky Black"), (0x16, "Wimbledon Green"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White")]),
    (0x215C, &[(0x00, "Black"), (0x01, "Black")]),
    (0x2181, &[(0x00, "Black"), (0x01, "Black")]),
    (0x20F5, &[(0x10, "Pink"), (0x13, "Camouflage"), (0x14, "Purple"), (0x15, "Funky Black"), (0x16, "Wimbledon Green"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White")]),
    (0x20E3, &[(0x10, "Pink"), (0x14, "Purple"), (0x16, "Squad"), (0x17, "Black and Orange"), (0x18, "Turquoise"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x08, "Sand")]),
    (0x2107, &[(0x10, "Pink"), (0x12, "Tomorrowland"), (0x13, "Black Camouflage"), (0x14, "Purple"), (0x15, "Funky Black"), (0x18, "Turquoise"), (0x00, "Black"), (0x01, "Black"), (0x02, "Red"), (0x03, "Blue"), (0x04, "White"), (0x08, "Sand")]),
    (0x214C, &[(0x00, "Black"), (0x01, "Black"), (0x04, "White")]),
    (0x218A, &[(0x26, "Gun Metal"), (0x27, "Gun Metal Alt"), (0x00, "Black"), (0x01, "Black")]),
    (0x2185, &[(0x26, "Gun Metal"), (0x27, "Gun Metal Alt"), (0x00, "Black"), (0x01, "Black")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_is_listed_once_and_found_by_its_name() {
        for (i, m) in MODELS.iter().enumerate() {
            assert!(MODELS[i + 1..].iter().all(|o| o.id != m.id), "{:04X} twice", m.id);
            assert_eq!(by_name(m.name).map(|f| f.name), Some(m.name));
        }
        assert_eq!(MODELS.len(), 37);
        assert_eq!(by_name("My JBL Go 5").map(|m| m.id), Some(0x2168));
        assert!(by_name("JBL Go").is_none() && by_name("Wireless Mouse").is_none());
    }

    #[test]
    fn the_go_speakers_have_what_was_tested() {
        let (go4, go5) = (by_id(0x20E4), by_id(0x2168));
        assert_eq!((go4.protocol, go4.eq, go4.auracast(), go4.partyboost()), (Aa, Presets5, true, false));
        assert_eq!((go5.protocol, go5.eq, go5.auracast(), go5.partyboost()), (P4, Steps7, true, false));
        assert_eq!((color(0x2168, 2), color(0x20E4, 0x16), color(0x2168, 0xC0)), (Some("Blue"), Some("Wimbledon Green"), None));
    }
}

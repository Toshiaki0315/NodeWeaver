//! 工学単位（EUInformation）と範囲（Range）、UNECE の単位の表

use serde::{Deserialize, Serialize};

use super::LocalizedText;

/// UNECE の単位を表す EUInformation の NamespaceUri（OPC UA Part 8）
pub const UNECE_NAMESPACE_URI: &str = "http://www.opcfoundation.org/UA/units/un/cefact";

/// EngineeringUnits プロパティの値
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EuInformation {
    pub namespace_uri: String,
    pub unit_id: i32,
    pub display_name: LocalizedText,
    pub description: LocalizedText,
}

/// EURange・InstrumentRange プロパティの値
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub low: f64,
    pub high: f64,
}

// JSON から読む値は有限の数（NaN を含まない）なので、Edit の比較に使える
impl Eq for Range {}

/// よく使う UNECE（Recommendation 20）の単位（Common Code, 記号, 名前）
const UNECE_UNITS: [(&str, &str, &str); 75] = [
    ("C62", "1", "one"),
    ("P1", "%", "percent"),
    ("59", "ppm", "part per million"),
    ("CEL", "°C", "degree Celsius"),
    ("FAH", "°F", "degree Fahrenheit"),
    ("KEL", "K", "kelvin"),
    ("MMT", "mm", "millimetre"),
    ("CMT", "cm", "centimetre"),
    ("MTR", "m", "metre"),
    ("KMT", "km", "kilometre"),
    ("INH", "in", "inch"),
    ("FOT", "ft", "foot"),
    ("MTK", "m²", "square metre"),
    ("MTQ", "m³", "cubic metre"),
    ("MLT", "ml", "millilitre"),
    ("LTR", "l", "litre"),
    ("GRM", "g", "gram"),
    ("KGM", "kg", "kilogram"),
    ("TNE", "t", "tonne (metric ton)"),
    ("SEC", "s", "second [unit of time]"),
    ("MIN", "min", "minute [unit of time]"),
    ("HUR", "h", "hour"),
    ("DAY", "d", "day"),
    ("MTS", "m/s", "metre per second"),
    ("KMH", "km/h", "kilometre per hour"),
    ("MSK", "m/s²", "metre per second squared"),
    ("HTZ", "Hz", "hertz"),
    ("KHZ", "kHz", "kilohertz"),
    ("RPM", "r/min", "revolutions per minute"),
    ("DD", "°", "degree [unit of angle]"),
    ("C81", "rad", "radian"),
    ("NEU", "N", "newton"),
    ("NU", "N·m", "newton metre"),
    ("PAL", "Pa", "pascal"),
    ("KPA", "kPa", "kilopascal"),
    ("MPA", "MPa", "megapascal"),
    ("MBR", "mbar", "millibar"),
    ("BAR", "bar", "bar [unit of pressure]"),
    ("PS", "psi", "pound-force per square inch"),
    ("JOU", "J", "joule"),
    ("KJO", "kJ", "kilojoule"),
    ("WHR", "W·h", "watt hour"),
    ("KWH", "kW·h", "kilowatt hour"),
    ("MWH", "MW·h", "megawatt hour (1000 kW·h)"),
    ("WTT", "W", "watt"),
    ("KWT", "kW", "kilowatt"),
    ("MAW", "MW", "megawatt"),
    ("D46", "V·A", "volt - ampere"),
    ("KVA", "kV·A", "kilovolt - ampere"),
    ("KVR", "kvar", "kilovar"),
    ("4K", "mA", "milliampere"),
    ("AMP", "A", "ampere"),
    ("2Z", "mV", "millivolt"),
    ("VLT", "V", "volt"),
    ("KVT", "kV", "kilovolt"),
    ("OHM", "Ω", "ohm"),
    ("FAR", "F", "farad"),
    ("MQH", "m³/h", "cubic metre per hour"),
    ("MQS", "m³/s", "cubic metre per second"),
    ("L2", "l/min", "litre per minute"),
    ("KGH", "kg/h", "kilogram per hour"),
    ("KGS", "kg/s", "kilogram per second"),
    ("KMQ", "kg/m³", "kilogram per cubic metre"),
    ("23", "g/cm³", "gram per cubic centimetre"),
    ("LUX", "lx", "lux"),
    ("CDL", "cd", "candela"),
    ("MOL", "mol", "mole"),
    ("2N", "dB", "decibel"),
    ("AD", "byte", "byte"),
    ("C26", "ms", "millisecond"),
    ("B98", "µs", "microsecond"),
    ("MGM", "mg", "milligram"),
    ("MMQ", "mm³", "cubic millimetre"),
    ("DMT", "dm", "decimetre"),
    ("LPA", "l/s", "litre per second"),
];

/// UNECE の Common Code から EUInformation の UnitId を求める（OPC UA Part 8 の規則）
pub fn unece_unit_id(code: &str) -> i32 {
    code.bytes().fold(0, |id, byte| (id << 8) | i32::from(byte))
}

/// 単位を選ぶときの候補（UNECE の単位。名前は英語）
pub fn unece_units() -> Vec<EuInformation> {
    UNECE_UNITS
        .iter()
        .map(|(code, symbol, name)| EuInformation {
            namespace_uri: UNECE_NAMESPACE_URI.into(),
            unit_id: unece_unit_id(code),
            display_name: LocalizedText {
                locale: Some("en".into()),
                text: (*symbol).into(),
            },
            description: LocalizedText {
                locale: Some("en".into()),
                text: (*name).into(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_ids_follow_the_common_codes() {
        // OPC UA Part 8 の例: °C（CEL）は 4408652
        assert_eq!(unece_unit_id("CEL"), 4408652);
        assert_eq!(unece_unit_id("P1"), 0x5031);
        assert_eq!(unece_unit_id("4K"), 0x344B);
    }

    #[test]
    fn lists_each_unit_once_with_symbol_and_name() {
        let units = unece_units();
        let celsius = units.iter().find(|unit| unit.unit_id == 4408652).unwrap();
        assert_eq!(celsius.namespace_uri, UNECE_NAMESPACE_URI);
        assert_eq!(celsius.display_name.text, "°C");
        assert_eq!(celsius.description.text, "degree Celsius");
        let mut ids: Vec<i32> = units.iter().map(|unit| unit.unit_id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), units.len());
    }
}

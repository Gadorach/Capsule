use fbxcel::tree::v7400::NodeId;

use super::fbx_builder::SCENE;
use super::movements::moment;
use super::{FbxBuilder, FbxObject, PropertyValue};
use crate::animation::FRAMES_PER_SECOND;

/// The program the files say they come from.
const PROGRAM: &str = "Capsule";
const HEADER_VERSION: i32 = 1003;
const FILE_VERSION: i32 = 7400;
const INFORMATION_VERSION: i32 = 100;
const SETTINGS_VERSION: i32 = 1000;
/// Mark of a file, which goes with its date and with the mark at its end.
///
/// The library of the format refuses the files whose marks and date do not go together.
const FILE_MARK: [u8; 16] = [
    0x28, 0xb3, 0x2a, 0xeb, 0xb6, 0x24, 0xcc, 0xc2, 0xbf, 0xc8, 0xb0, 0x2a, 0xa9, 0x2b, 0xfc, 0xf1,
];
const DATE: &str = "1970-01-01 10:00:00:000";
/// Mark at the end of a file.
pub(super) const FOOTER_MARK: [u8; 16] = [
    0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e,
];
const X: i32 = 0;
const Y: i32 = 1;
const Z: i32 = 2;
/// Centimetres in a unit of the game.
const UNIT_IN_CENTIMETRES: f64 = 100.0;
/// The choice of a pace that is not one of those of the format.
const OWN_PACE: i32 = 14;

impl FbxBuilder {
    /// Adds what says how to read the file.
    pub(super) fn add_header(&mut self, root: NodeId, length: f32) {
        let header = self.node(root, "FBXHeaderExtension", []);
        self.add(header, "FBXHeaderVersion", HEADER_VERSION);
        self.add(header, "FBXVersion", FILE_VERSION);
        self.add(header, "EncryptionType", 0);
        self.add(header, "Creator", PROGRAM);
        let name = FbxObject::full_name("GlobalInfo", "SceneInfo");
        let information = self.node(header, "SceneInfo", [name.into(), "UserData".into()]);
        self.add(information, "Type", "UserData");
        self.add(information, "Version", INFORMATION_VERSION);
        self.properties(
            information,
            [
                ("Original|ApplicationName", PropertyValue::Text(PROGRAM)),
                ("LastSaved|ApplicationName", PropertyValue::Text(PROGRAM)),
            ],
        );
        self.add(root, "FileId", &FILE_MARK[..]);
        self.add(root, "CreationTime", DATE);
        self.add(root, "Creator", PROGRAM);
        self.add_settings(root, length);
        let documents = self.node(root, "Documents", []);
        self.add(documents, "Count", 1);
        let number = self.number();
        let document = [number.into(), "".into(), "Scene".into()];
        let document = self.node(documents, "Document", document);
        self.properties(document, [("ActiveAnimStackName", PropertyValue::Text(""))]);
        self.add(document, "RootNode", SCENE);
        self.node(root, "References", []);
    }

    /// Adds the axes, the unit and the pace.
    fn add_settings(&mut self, root: NodeId, length: f32) {
        let settings = self.node(root, "GlobalSettings", []);
        self.add(settings, "Version", SETTINGS_VERSION);
        let axes = [
            ("UpAxis", Y),
            ("UpAxisSign", 1),
            ("FrontAxis", Z),
            ("FrontAxisSign", 1),
            ("CoordAxis", X),
            ("CoordAxisSign", 1),
            ("OriginalUpAxis", Y),
            ("OriginalUpAxisSign", 1),
        ];
        let axes = axes.map(|(name, value)| (name, PropertyValue::Integer(value)));
        let others = [
            ("UnitScaleFactor", PropertyValue::Double(UNIT_IN_CENTIMETRES)),
            (
                "OriginalUnitScaleFactor",
                PropertyValue::Double(UNIT_IN_CENTIMETRES),
            ),
            ("TimeMode", PropertyValue::Choice(OWN_PACE)),
            ("TimeSpanStart", PropertyValue::Moment(0)),
            ("TimeSpanStop", PropertyValue::Moment(moment(length))),
            ("CustomFrameRate", PropertyValue::Double(FRAMES_PER_SECOND.into())),
        ];
        self.properties(settings, axes.into_iter().chain(others));
    }
}

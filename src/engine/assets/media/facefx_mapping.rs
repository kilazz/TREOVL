//! Generated FaceFX link-function to bone mapping for the minionmaster rig.
//! Produced with differential probes against the game runtime; allows
//! native evaluation of curve weights without loading FaceFXDLL.

use crate::engine::math::{Vector3, Vector4};

pub struct FaceFxBoneTrackMapping {
    pub curve: &'static str,
    pub bones: &'static [FaceFxBoneContribution],
}

pub struct FaceFxBoneContribution {
    pub bone: &'static str,
    pub translation: Vector3,
    pub rotation: Vector4,
}

pub struct FaceFxRestBone {
    pub name: &'static str,
    pub translation: Vector3,
    pub rotation: Vector4,
}

pub static FACEFX_REST_BONES: &[FaceFxRestBone] = &[
    FaceFxRestBone {
        name: "Back_High_Attach",
        translation: Vector3 {
            x: 3.399828e-16f32,
            y: 1.198209f32,
            z: 0.1346269f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0.1070058f32,
            y: 0.02595069f32,
            z: 0.277286f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: -0.1083503f32,
            y: 0.02595069f32,
            z: 0.277286f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eyebrow_Inner_L",
        translation: Vector3 {
            x: 0.04196757f32,
            y: 0.02819163f32,
            z: 0.3007362f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Head25",
        translation: Vector3 {
            x: -3.330669e-16f32,
            y: 0.02669767f32,
            z: 0.3096409f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eyebrow_Inner_R",
        translation: Vector3 {
            x: -0.04224245f32,
            y: 0.02819163f32,
            z: 0.3007362f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Squint_R",
        translation: Vector3 {
            x: -0.06726635f32,
            y: -0.03418135f32,
            z: 0.2967053f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Squint_L",
        translation: Vector3 {
            x: 0.06735295f32,
            y: -0.03418135f32,
            z: 0.2967053f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Nostril",
        translation: Vector3 {
            x: -3.330669e-16f32,
            y: -0.01706856f32,
            z: 0.3286738f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Mouth_Corner_L",
        translation: Vector3 {
            x: 0.09728553f32,
            y: -0.08970644f32,
            z: 0.2359619f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Mouth_Corner_R",
        translation: Vector3 {
            x: -0.09670645f32,
            y: -0.08970644f32,
            z: 0.2359619f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: -0.05501265f32,
            y: -0.08970644f32,
            z: 0.3307905f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Upper_C",
        translation: Vector3 {
            x: -3.330669e-16f32,
            y: -0.1012881f32,
            z: 0.3543808f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0.05443357f32,
            y: -0.08970644f32,
            z: 0.3307905f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eye_R",
        translation: Vector3 {
            x: -0.06427842f32,
            y: -0.006916512f32,
            z: 0.2382335f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "_K_Eye_L_END1",
        translation: Vector3 {
            x: 0.002937201f32,
            y: 0.0003764274f32,
            z: 0.1139118f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eye_L",
        translation: Vector3 {
            x: 0.062824f32,
            y: -0.006916512f32,
            z: 0.2536218f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "_K_Eye_L_END",
        translation: Vector3 {
            x: -0.001456241f32,
            y: 0.001463434f32,
            z: 0.0985249f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Wink_R",
        translation: Vector3 {
            x: -0.06427842f32,
            y: -0.006916512f32,
            z: 0.2533677f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Wink_L",
        translation: Vector3 {
            x: 0.062824f32,
            y: -0.006916512f32,
            z: 0.2571351f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Jaw",
        translation: Vector3 {
            x: -3.330669e-16f32,
            y: -0.156977f32,
            z: 0.3245914f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_Inner_L",
        translation: Vector3 {
            x: 0.05470193f32,
            y: 0.01978596f32,
            z: -0.005803345f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.01978596f32,
            z: 0.02978937f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: -0.05433728f32,
            y: 0.01978596f32,
            z: -0.005803345f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_C1",
        translation: Vector3 {
            x: -5.509887e-16f32,
            y: -0.04339997f32,
            z: 0.0247057f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_C2",
        translation: Vector3 {
            x: 7.828618e-16f32,
            y: -0.09189323f32,
            z: -0.008209629f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_C3",
        translation: Vector3 {
            x: -6.08217e-16f32,
            y: -0.1288167f32,
            z: 0.01338522f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "L_Sideburn",
        translation: Vector3 {
            x: 0.126299f32,
            y: -0.05276679f32,
            z: 0.2126771f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "R_SideBurn",
        translation: Vector3 {
            x: -0.126299f32,
            y: -0.05276679f32,
            z: 0.2126771f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
];

pub static M_0: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.02219644f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.02868878f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.1244994f32,
            w: -0.0077803f32,
        },
    },
];
pub static M_1: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.01012971f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.06785023f32,
            y: 0.01189189f32,
            z: 0.08316871f32,
            w: -0.00584817f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Head25",
        translation: Vector3 {
            x: 0f32,
            y: 0.01366037f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.03677993f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];
pub static M_2: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.001135309f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.06733844f32,
            w: -0.0022698f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.02962996f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Head25",
        translation: Vector3 {
            x: 0f32,
            y: 0.01954908f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];
pub static M_3: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Nostril",
        translation: Vector3 {
            x: 0f32,
            y: 0.007977137f32,
            z: 0.00257379f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Mouth_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.03040861f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Mouth_Corner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.03040861f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.01224564f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: -0.01066502f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.01224564f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Jaw",
        translation: Vector3 {
            x: 0f32,
            y: -0.06684559f32,
            z: -0.02887035f32,
        },
        rotation: Vector4 {
            x: 0.1896191f32,
            y: 0f32,
            z: 0f32,
            w: -0.0181423f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -0f32,
            y: -0.005327773f32,
            z: -0.006932848f32,
        },
        rotation: Vector4 {
            x: 0.140119f32,
            y: 0.02286287f32,
            z: -0.03485478f32,
            w: -0.01074314f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C1",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.2465858f32,
            y: 0f32,
            z: 0f32,
            w: -0.030879f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C2",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.2465858f32,
            y: 0f32,
            z: 0f32,
            w: -0.030879f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C3",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.2465858f32,
            y: 0f32,
            z: 0f32,
            w: -0.030879f32,
        },
    },
];
pub static M_4: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Jaw",
    translation: Vector3 {
        x: 0.02676859f32,
        y: -0.02028249f32,
        z: 0f32,
    },
    rotation: Vector4 {
        x: 0.1444041f32,
        y: 0.05938701f32,
        z: 0.008682549f32,
        w: -0.01230305f32,
    },
}];
pub static M_5: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00911099f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.0612061f32,
            y: 0.04982234f32,
            z: -0.04578226f32,
            w: -0.00417095f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.01292776f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.03756756f32,
            y: 0f32,
            z: 0f32,
            w: -0.0007059f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.03597816f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.01066161f32,
            y: 0.003522143f32,
            z: -0.08944707f32,
            w: -0.00407165f32,
        },
    },
];
pub static M_6: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.00920861f32,
            z: -0.01044275f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -0f32,
            y: -0.00920861f32,
            z: -0.01044276f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.00920861f32,
            z: -0.01044275f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];
pub static M_7: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Nostril",
    translation: Vector3 {
        x: 0f32,
        y: 0.01595427f32,
        z: 0.00514755f32,
    },
    rotation: Vector4 {
        x: -0f32,
        y: 0f32,
        z: 0f32,
        w: 0f32,
    },
}];
pub static M_8: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eye_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0.01358442f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eye_L",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0.01358444f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Wink_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.3967661f32,
            y: 0f32,
            z: 0f32,
            w: -0.08208025f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C1",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.3300223f32,
            y: 0f32,
            z: 0f32,
            w: -0.0560268f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C2",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.2756054f32,
            y: 0.2825607f32,
            z: -0.05301449f32,
            w: -0.08272654f32,
        },
    },
];
pub static M_9: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Wink_L",
    translation: Vector3 {
        x: 0f32,
        y: -0.01273027f32,
        z: 0.01196395f32,
    },
    rotation: Vector4 {
        x: 0.5609216f32,
        y: 0.0129956f32,
        z: 0.0122454f32,
        w: -0.1723236f32,
    },
}];
pub static M_10: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eye_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.1284552f32,
            y: -0.01632109f32,
            z: -0.002035339f32,
            w: -0.00842106f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eye_L",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.1903751f32,
            y: 0f32,
            z: 0f32,
            w: -0.01828855f32,
        },
    },
];
pub static M_11: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Squint_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.01739891f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.01298968f32,
            y: 0.01753489f32,
            z: -0.03614797f32,
            w: -0.00089186f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Mouth_Corner_L",
        translation: Vector3 {
            x: 0.00789404f32,
            y: 0.03205639f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Mouth_Corner_R",
        translation: Vector3 {
            x: -0.00713558f32,
            y: 0.06454187f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.2748807f32,
            y: 0f32,
            z: 0f32,
            w: -0.03852165f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00330149f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.05550625f32,
            y: 0f32,
            z: 0f32,
            w: -0.0015417f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.01202675f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.1706115f32,
            y: -0.0227292f32,
            z: 0.004192548f32,
            w: -0.01493275f32,
        },
    },
    FaceFxBoneContribution {
        bone: "L_Sideburn",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.02966347f32,
            y: -0.0009560242f32,
            z: -0.1464848f32,
            w: -0.0112324f32,
        },
    },
    FaceFxBoneContribution {
        bone: "R_SideBurn",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.1297187f32,
            w: -0.00844914f32,
        },
    },
];
pub static M_12: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Eyebrow_Inner_R",
    translation: Vector3 {
        x: 0f32,
        y: 0.03463666f32,
        z: 0f32,
    },
    rotation: Vector4 {
        x: -0f32,
        y: 0f32,
        z: 0f32,
        w: 0f32,
    },
}];

pub static FACEFX_MAPPINGS: &[FaceFxBoneTrackMapping] = &[
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Right",
        bones: M_0,
    },
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Left",
        bones: M_1,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Right",
        bones: M_2,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Left",
        bones: M_3,
    },
    FaceFxBoneTrackMapping {
        curve: "Extreme_Cheek_Combiner",
        bones: M_4,
    },
    FaceFxBoneTrackMapping {
        curve: "jaw_open",
        bones: M_5,
    },
    FaceFxBoneTrackMapping {
        curve: "AU30-Jaw Sideways",
        bones: M_6,
    },
    FaceFxBoneTrackMapping {
        curve: "Snarl_Left",
        bones: M_7,
    },
    FaceFxBoneTrackMapping {
        curve: "AU10-Upper Lip Raiser",
        bones: M_8,
    },
    FaceFxBoneTrackMapping {
        curve: "AU9-Nose Sneer",
        bones: M_9,
    },
    FaceFxBoneTrackMapping {
        curve: "Squint_Right",
        bones: M_10,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Right",
        bones: M_11,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Left",
        bones: M_12,
    },
];

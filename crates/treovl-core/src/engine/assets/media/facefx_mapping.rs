//! Generated FaceFX link-function to bone mappings.
//! Derived once with differential runtime probes; allows native
//! evaluation of curve weights without loading FaceFXDLL.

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

pub struct FaceFxRigMapping {
    pub rig: &'static str,
    pub rest_bones: &'static [FaceFxRestBone],
    pub mappings: &'static [FaceFxBoneTrackMapping],
}

pub static R0_REST: &[FaceFxRestBone] = &[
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

pub static R0_M0: &[FaceFxBoneContribution] = &[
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

pub static R0_M1: &[FaceFxBoneContribution] = &[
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

pub static R0_M2: &[FaceFxBoneContribution] = &[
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

pub static R0_M3: &[FaceFxBoneContribution] = &[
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

pub static R0_M4: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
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

pub static R0_M5: &[FaceFxBoneContribution] = &[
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

pub static R0_M6: &[FaceFxBoneContribution] = &[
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

pub static R0_M7: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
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

pub static R0_M9: &[FaceFxBoneContribution] = &[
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

pub static R0_M11: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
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

pub static R0_M12: &[FaceFxBoneContribution] = &[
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

pub static R0_M14: &[FaceFxBoneContribution] = &[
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

pub static R0_M15: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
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

pub static R0_MAPS: &[FaceFxBoneTrackMapping] = &[
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Right",
        bones: R0_M0,
    },
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Left",
        bones: R0_M1,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Right",
        bones: R0_M2,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Left",
        bones: R0_M3,
    },
    FaceFxBoneTrackMapping {
        curve: "Extreme_Cheek_Combiner",
        bones: R0_M4,
    },
    FaceFxBoneTrackMapping {
        curve: "jaw_open",
        bones: R0_M5,
    },
    FaceFxBoneTrackMapping {
        curve: "AU30-Jaw Sideways",
        bones: R0_M6,
    },
    FaceFxBoneTrackMapping {
        curve: "Snarl_Left",
        bones: R0_M7,
    },
    FaceFxBoneTrackMapping {
        curve: "AU10-Upper Lip Raiser",
        bones: R0_M9,
    },
    FaceFxBoneTrackMapping {
        curve: "AU9-Nose Sneer",
        bones: R0_M11,
    },
    FaceFxBoneTrackMapping {
        curve: "Squint_Right",
        bones: R0_M12,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Right",
        bones: R0_M14,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Left",
        bones: R0_M15,
    },
];

pub static R1_REST: &[FaceFxRestBone] = &[
    FaceFxRestBone {
        name: "Back_High_Attach",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Head",
        translation: Vector3 {
            x: 0.001011936f32,
            y: 0.08209057f32,
            z: 0.06628816f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "HeadFX",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.02655954f32,
            y: -0.02137698f32,
            z: 0.1481315f32,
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
            x: -0.01514688f32,
            y: -0.01881282f32,
            z: 0.1602691f32,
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
            x: -0.00187773f32,
            y: -0.02047702f32,
            z: 0.1604744f32,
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
            x: 0.006611423f32,
            y: -0.02036061f32,
            z: 0.1595064f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0.0149233f32,
            y: -0.02230756f32,
            z: 0.1500504f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Cheek_L",
        translation: Vector3 {
            x: 0.01942828f32,
            y: 0.01063844f32,
            z: 0.1594993f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Cheek_R",
        translation: Vector3 {
            x: -0.02471272f32,
            y: 0.01063562f32,
            z: 0.1594998f32,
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
            x: -0.04049018f32,
            y: 0.05352353f32,
            z: 0.135067f32,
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
            x: 0.03264234f32,
            y: 0.05352353f32,
            z: 0.135067f32,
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
            x: 0.06005062f32,
            y: 0.07877908f32,
            z: 0.1181859f32,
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
            x: 0.02064374f32,
            y: 0.08894979f32,
            z: 0.1457216f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Eyebrow_C",
        translation: Vector3 {
            x: -0.002590579f32,
            y: 0.09306546f32,
            z: 0.1429047f32,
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
            x: -0.02266756f32,
            y: 0.08894311f32,
            z: 0.1457222f32,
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
            x: -0.06463636f32,
            y: 0.07877433f32,
            z: 0.1181858f32,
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
            x: -0.0387241f32,
            y: 0.06580729f32,
            z: 0.1067605f32,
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
            x: -0.0387241f32,
            y: 0.06515957f32,
            z: 0.107601f32,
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
            x: 0.03176874f32,
            y: 0.0666599f32,
            z: 0.1067602f32,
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
            x: 0.03176874f32,
            y: 0.06601502f32,
            z: 0.1076004f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Corner_L",
        translation: Vector3 {
            x: 0.02189228f32,
            y: -0.0292056f32,
            z: 0.1322472f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Corner_R",
        translation: Vector3 {
            x: -0.03307513f32,
            y: -0.02982575f32,
            z: 0.1316506f32,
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
            x: -0.00187773f32,
            y: -0.06078115f32,
            z: 0.1154562f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0.01678377f32,
            y: 0.03491511f32,
            z: 0.02098565f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
    FaceFxRestBone {
        name: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: -0.0220634f32,
            y: 0.03305303f32,
            z: 0.02852864f32,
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
            x: -0.01142593f32,
            y: 0.03356106f32,
            z: 0.03282265f32,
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
            x: 9.176687e-16f32,
            y: 0.03391829f32,
            z: 0.03163179f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 1f32,
        },
    },
];

pub static R1_M0: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.00098648f32,
            z: 0.00395832f32,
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
            y: -0.01667249f32,
            z: 0.0129883f32,
        },
        rotation: Vector4 {
            x: -0.1115196f32,
            y: 0.1205532f32,
            z: 0.1184457f32,
            w: -0.0207141f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_C",
        translation: Vector3 {
            x: 0f32,
            y: -0.00618445f32,
            z: 0.01215324f32,
        },
        rotation: Vector4 {
            x: 0.2211343f32,
            y: 0f32,
            z: 0f32,
            w: -0.0247566f32,
        },
    },
];

pub static R1_M1: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.01245933f32,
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
            y: 0.01530053f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.00911296f32,
            y: -0.000579279f32,
            z: -0.06595304f32,
            w: -0.0022191f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00332192f32,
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

pub static R1_M2: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.00198813f32,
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
            y: 0.01637538f32,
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

pub static R1_M5: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.004785331f32,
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
            y: 0.00762619f32,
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
            y: 0.00743507f32,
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
            y: 0.01288529f32,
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
        bone: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0.0006930575f32,
            y: 0.01195685f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.0879323f32,
            w: -0.0038735f32,
        },
    },
];

pub static R1_M6: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.004329903f32,
            z: -0.001165614f32,
        },
        rotation: Vector4 {
            x: 0.5494627f32,
            y: 0f32,
            z: 0f32,
            w: -0.1644818f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: -0.002431184f32,
            y: -0.0101518f32,
            z: -0.001165613f32,
        },
        rotation: Vector4 {
            x: 0.5347691f32,
            y: -0.05841421f32,
            z: 0.08616804f32,
            w: -0.1614388f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.01359399f32,
            z: 0.000778991f32,
        },
        rotation: Vector4 {
            x: 0.5089718f32,
            y: 0.004098554f32,
            z: 0.1397166f32,
            w: -0.1506413f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -9.176687e-16f32,
            y: -0.01171795f32,
            z: -0.001165615f32,
        },
        rotation: Vector4 {
            x: 0.5494627f32,
            y: 0f32,
            z: 0f32,
            w: -0.1644818f32,
        },
    },
];

pub static R1_M7: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Cheek_L",
        translation: Vector3 {
            x: -0.001019105f32,
            y: 0.0161395f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.08528535f32,
            y: 0f32,
            z: 0f32,
            w: -0.00364345f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: -0.002307998f32,
            y: 0.01340682f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.08989356f32,
            y: -0.005565762f32,
            z: -0.06154554f32,
            w: -0.0059677f32,
        },
    },
];

pub static R1_M9: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.006693534f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.0152891f32,
            y: 0f32,
            z: 0f32,
            w: -0.0001169f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.006693535f32,
            z: -0.00131042f32,
        },
        rotation: Vector4 {
            x: -0.389784f32,
            y: -0.07117006f32,
            z: 0.1324478f32,
            w: -0.0914513f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Squint_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.006543681f32,
            z: 0.00091032f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.009761904f32,
            z: 0.00134278f32,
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
            x: 0.2838619f32,
            y: 0.00313381f32,
            z: 0.0005272984f32,
            w: -0.0411401f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.02221234f32,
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
        bone: "Lips_Corner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.02221234f32,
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
            y: -0.03423264f32,
            z: -0.02431665f32,
        },
        rotation: Vector4 {
            x: 0.2417819f32,
            y: 0f32,
            z: 0f32,
            w: -0.0296694f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.001921724f32,
            z: -0.001021088f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.006592677f32,
            z: -0.003502948f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M11: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Squint_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.003335793f32,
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
        bone: "Eyebrow_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.00555317f32,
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
            y: -0.003155125f32,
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
        bone: "Wink_L",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.1841007f32,
            y: 0f32,
            z: 0f32,
            w: -0.01709265f32,
        },
    },
];

pub static R1_M14: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Squint_L",
    translation: Vector3 {
        x: 0f32,
        y: 0.006175514f32,
        z: 0f32,
    },
    rotation: Vector4 {
        x: -0f32,
        y: 0f32,
        z: -0.1170152f32,
        w: -0.00686985f32,
    },
}];

pub static R1_M15: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.01079929f32,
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
            y: 0.01757828f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.00487859f32,
            w: -1.19e-05f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.02718836f32,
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

pub static R1_MAPS: &[FaceFxBoneTrackMapping] = &[
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Right",
        bones: R1_M0,
    },
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Left",
        bones: R1_M1,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Right",
        bones: R1_M2,
    },
    FaceFxBoneTrackMapping {
        curve: "jaw_open",
        bones: R1_M5,
    },
    FaceFxBoneTrackMapping {
        curve: "AU30-Jaw Sideways",
        bones: R1_M6,
    },
    FaceFxBoneTrackMapping {
        curve: "Snarl_Left",
        bones: R1_M7,
    },
    FaceFxBoneTrackMapping {
        curve: "AU10-Upper Lip Raiser",
        bones: R1_M9,
    },
    FaceFxBoneTrackMapping {
        curve: "AU9-Nose Sneer",
        bones: R1_M11,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Right",
        bones: R1_M14,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Left",
        bones: R1_M15,
    },
];

pub static FACEFX_RIG_MAPPINGS: &[FaceFxRigMapping] = &[
    FaceFxRigMapping {
        rig: "minionmaster",
        rest_bones: R0_REST,
        mappings: R0_MAPS,
    },
    FaceFxRigMapping {
        rig: "expansion",
        rest_bones: R1_REST,
        mappings: R1_MAPS,
    },
];

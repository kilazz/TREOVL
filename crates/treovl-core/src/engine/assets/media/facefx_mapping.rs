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
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.006441329f32,
            y: -0.009624529f32,
            z: -0.0157824f32,
        },
        rotation: Vector4 {
            x: 0.1521442f32,
            y: 0f32,
            z: 0f32,
            w: -0.0116417f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00382316f32,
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
            y: 0.001253315f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.1608412f32,
            y: 0f32,
            z: 0f32,
            w: -0.0130197f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.003219501f32,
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
            x: 0.007486321f32,
            y: -0.007023872f32,
            z: -0.00562541f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0.01842665f32,
            y: 0.005113374f32,
            z: -0.0317779f32,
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
            x: -0.01205271f32,
            y: 0.008197477f32,
            z: -0.02940188f32,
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
            x: 0.003846593f32,
            y: -0.02615805f32,
            z: 0.01004704f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.07054901f32,
            w: -0.0024917f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: -0.003918115f32,
            y: 0.005310098f32,
            z: -0.0101436f32,
        },
        rotation: Vector4 {
            x: 0.05708267f32,
            y: 0.1200827f32,
            z: 0.004249134f32,
            w: -0.00888765f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.006262463f32,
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

pub static R1_M1: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0.004774578f32,
            y: -0.001576507f32,
            z: 0.00674564f32,
        },
        rotation: Vector4 {
            x: -0.1173412f32,
            y: 0f32,
            z: 0f32,
            w: -0.00690836f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0.002635801f32,
            y: 0f32,
            z: 0.00992012f32,
        },
        rotation: Vector4 {
            x: -0.03121992f32,
            y: -0.003473353f32,
            z: 0.1105176f32,
            w: -0.0066224f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: 0.00987178f32,
        },
        rotation: Vector4 {
            x: 0.109922f32,
            y: 0f32,
            z: 0f32,
            w: -0.00605977f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: -0.003934825f32,
            y: 0f32,
            z: 0.00864464f32,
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
            x: -0.002674138f32,
            y: -0.003205661f32,
            z: 0.00620985f32,
        },
        rotation: Vector4 {
            x: -0.3335988f32,
            y: 0f32,
            z: 0f32,
            w: -0.05728483f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: -0.001818993f32,
            y: -0.01924341f32,
            z: 0.00357865f32,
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
            x: 0.006570354f32,
            y: -0.01692021f32,
            z: -0.00012298f32,
        },
        rotation: Vector4 {
            x: 0.06267987f32,
            y: 0.02750083f32,
            z: 0.0006353369f32,
            w: -0.0023455f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Jaw",
        translation: Vector3 {
            x: 0.003846593f32,
            y: -0.03910703f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: -0.003754869f32,
            y: 0.003167018f32,
            z: 0.004241902f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.05226907f32,
            w: -0.001367f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.005604057f32,
            z: -0.006049504f32,
        },
        rotation: Vector4 {
            x: 0.1402792f32,
            y: -0.04644727f32,
            z: -0.3108734f32,
            w: -0.0611059f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0.000443574f32,
            y: 0.000628533f32,
            z: -0.000978258f32,
        },
        rotation: Vector4 {
            x: 0.1095313f32,
            y: 0f32,
            z: 0f32,
            w: -0.0060167f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: 0.005207044f32,
            y: 0.000202792f32,
            z: -0.000416843f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0.1996313f32,
            z: 0f32,
            w: -0.0201289f32,
        },
    },
];

pub static R1_M2: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0.005325094f32,
            y: -0.02721826f32,
            z: 0.01575656f32,
        },
        rotation: Vector4 {
            x: -0.1185803f32,
            y: -0.0040711f32,
            z: -0.1122693f32,
            w: -0.0134313f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0.002635801f32,
            y: -0.01350161f32,
            z: 0.01893106f32,
        },
        rotation: Vector4 {
            x: -0.03121992f32,
            y: -0.003473353f32,
            z: 0.1105176f32,
            w: -0.0066224f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: -0.01350161f32,
            z: 0.01888272f32,
        },
        rotation: Vector4 {
            x: 0.109922f32,
            y: 0f32,
            z: 0f32,
            w: -0.00605977f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: -0.003934825f32,
            y: -0.01350161f32,
            z: 0.01765558f32,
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
            x: -0.002674138f32,
            y: -0.0267149f32,
            z: 0.01276456f32,
        },
        rotation: Vector4 {
            x: -0.2703618f32,
            y: 0.04531775f32,
            z: -0.019847f32,
            w: -0.0385132f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.003047848f32,
            z: -0.00066783f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.003047848f32,
            z: -0.00066783f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: -0.001818993f32,
            y: -0.03371224f32,
            z: 0.01077417f32,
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
            x: 0.005896359f32,
            y: -0.03341528f32,
            z: 0.00232775f32,
        },
        rotation: Vector4 {
            x: -0.1759673f32,
            y: 0f32,
            z: 0f32,
            w: -0.01560396f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Jaw",
        translation: Vector3 {
            x: 0.003846593f32,
            y: -0.04680022f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: -0.003754869f32,
            y: 0.00505178f32,
            z: 0.01325284f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.05226907f32,
            w: -0.001367f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0.002018959f32,
            y: 0.00884521f32,
            z: 0.006984499f32,
        },
        rotation: Vector4 {
            x: -0.08962361f32,
            y: -0.0004120429f32,
            z: -0.1176337f32,
            w: -0.01099557f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0.000443574f32,
            y: 0.002513295f32,
            z: 0.008032679f32,
        },
        rotation: Vector4 {
            x: 0.01056041f32,
            y: 0f32,
            z: 0f32,
            w: -5.58e-05f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: 0.005207044f32,
            y: 0.002087555f32,
            z: 0.008594094f32,
        },
        rotation: Vector4 {
            x: -0.2945326f32,
            y: 0.2038995f32,
            z: 0.03818073f32,
            w: -0.06714535f32,
        },
    },
];

pub static R1_M3: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.00438077f32,
            y: -0.00682907f32,
            z: -0.01195714f32,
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
            x: 0.002589412f32,
            y: 0.002183653f32,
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
            y: 0.002527534f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.1558713f32,
            y: 0f32,
            z: 0f32,
            w: -0.01222265f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.001807416f32,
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
            x: 0f32,
            y: -0.01423976f32,
            z: -0.01568193f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.01324148f32,
            z: -0.02269167f32,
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
            x: -0.002627507f32,
            y: -0.0118101f32,
            z: -0.01996475f32,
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
            x: 0.003846593f32,
            y: -0.03141385f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: -0.00206847f32,
            y: 0.008339898f32,
            z: 0.006728721f32,
        },
        rotation: Vector4 {
            x: 0.07200412f32,
            y: -0.09487036f32,
            z: 0.160076f32,
            w: -0.0201068f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0.00084495f32,
            y: 0.01153742f32,
            z: -0.004019468f32,
        },
        rotation: Vector4 {
            x: -0.09357829f32,
            y: -0.260841f32,
            z: -0.3233047f32,
            w: -0.0951911f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.007626178f32,
            z: 0.008416094f32,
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
            x: -9.176687e-16f32,
            y: 0.004171352f32,
            z: 0.01309003f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M4: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.00094483f32,
            y: 0.004979233f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.09125828f32,
            y: 0.01041938f32,
            z: -0.03232533f32,
            w: -0.0047521f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.001960829f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.1354712f32,
            y: 0.01394541f32,
            z: 0.003916326f32,
            w: -0.0093246f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: -0.000953018f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.286714f32,
            y: 0f32,
            z: 0f32,
            w: -0.0419838f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.001870228f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.2706481f32,
            y: 0f32,
            z: 0f32,
            w: -0.0373217f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.006979014f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.02351708f32,
            y: 0.1264096f32,
            z: 0.1813823f32,
            w: -0.02502924f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0.007596589f32,
            y: 0.0178337f32,
            z: -0.02180176f32,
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
            x: -0.009051955f32,
            y: 0.01586704f32,
            z: -0.01248239f32,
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
            x: 0.003846593f32,
            y: -0.02115627f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0.005496415f32,
            y: 0.0182145f32,
            z: -0.01142674f32,
        },
        rotation: Vector4 {
            x: -0.4661053f32,
            y: 0.1790205f32,
            z: 0.07048662f32,
            w: -0.1364439f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: -0.006170671f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: -0.004253466f32,
            y: -0.003745843f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.00390464f32,
            y: 0.02683241f32,
            z: -0.0690859f32,
            w: -0.00275785f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: 0.009639653f32,
            y: -0.003845051f32,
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
            x: -0.000653053f32,
            y: -0.001411045f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.1722725f32,
            w: -0.0149507f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.004399478f32,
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
            y: -0.00571266f32,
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
            y: -0.004166791f32,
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
            x: 0f32,
            y: -0.000726167f32,
            z: -0.00363083f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.005713616f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.000787917f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.00014832f32,
            y: 0.007636567f32,
            z: 0.08444425f32,
            w: 0.0016402f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.007428404f32,
            z: -0.01470486f32,
        },
        rotation: Vector4 {
            x: -0.1108457f32,
            y: 0f32,
            z: 0f32,
            w: -0.00616235f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_R",
        translation: Vector3 {
            x: -0.001398251f32,
            y: -0.00853875f32,
            z: -0.00876114f32,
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
            x: 0.003846593f32,
            y: -0.02115627f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: -0.006170673f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: -0.006170671f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: -0.006170674f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -9.176687e-16f32,
            y: 0f32,
            z: -0.006170673f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
];

pub static R1_M6: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.000653053f32,
            y: -0.001411045f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.1722725f32,
            w: -0.0149507f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.004399478f32,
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
            y: -0.00571266f32,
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
            y: -0.004166791f32,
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
            x: 0f32,
            y: -0.000726167f32,
            z: -0.00363083f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.005713616f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.000787917f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.00014832f32,
            y: 0.007636567f32,
            z: 0.08444425f32,
            w: 0.0016402f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.007428404f32,
            z: -0.01470486f32,
        },
        rotation: Vector4 {
            x: -0.1108457f32,
            y: 0f32,
            z: 0f32,
            w: -0.00616235f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_R",
        translation: Vector3 {
            x: -0.001398251f32,
            y: -0.00853875f32,
            z: -0.00876114f32,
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
            x: 0.003846593f32,
            y: -0.01476515f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0f32,
            z: -0.006170673f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.003518167f32,
            z: -0.006170671f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.001868824f32,
            z: 0.000736996f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -9.176687e-16f32,
            y: 0f32,
            z: 0.00242436f32,
        },
        rotation: Vector4 {
            x: -0.3315536f32,
            y: 0f32,
            z: 0f32,
            w: -0.0565636f32,
        },
    },
];

pub static R1_M7: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.002713793f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0.1874177f32,
            w: -0.0177197f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.001313212f32,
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
            y: 0.000424002f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.07745713f32,
            y: 0.02583458f32,
            z: -0.0009756208f32,
            w: -0.0033396f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.001363672f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.1455856f32,
            y: 0f32,
            z: 0f32,
            w: -0.01065433f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.01034787f32,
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
            x: 0.003846593f32,
            y: -0.02115627f32,
            z: -0.009967796f32,
        },
        rotation: Vector4 {
            x: 0.1005159f32,
            y: 0.1511251f32,
            z: 0.08409204f32,
            w: -0.0202111f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: -0.003341388f32,
            y: -0.002815075f32,
            z: -0.001505343f32,
        },
        rotation: Vector4 {
            x: 0.325137f32,
            y: -2.210992e-05f32,
            z: -0.1645658f32,
            w: -0.0687621f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: -0.000223994f32,
            y: -0.00802178f32,
            z: 0.002413381f32,
        },
        rotation: Vector4 {
            x: -1.214306e-17f32,
            y: -0.05785928f32,
            z: -0.2434356f32,
            w: -0.0318102f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: 0.004100562f32,
            y: -0.008743018f32,
            z: 0.002078024f32,
        },
        rotation: Vector4 {
            x: 4.250072e-17f32,
            y: 0.04319324f32,
            z: 0.1817301f32,
            w: -0.0176006f32,
        },
    },
];

pub static R1_M8: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.001270792f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0.06318285f32,
            y: 0.2883424f32,
            z: -0.01907175f32,
            w: -0.04474986f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Jaw",
        translation: Vector3 {
            x: 0.003846593f32,
            y: -0.00645139f32,
            z: 0.01978804f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.002904665f32,
            z: -0.003630834f32,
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
            x: -0.001398565f32,
            y: 0.00745393f32,
            z: -0.008475754f32,
        },
        rotation: Vector4 {
            x: -0.2929344f32,
            y: -0.1184492f32,
            z: -0.3468149f32,
            w: -0.1168926f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00236004f32,
            z: 0.007080122f32,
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
            x: -9.176687e-16f32,
            y: 0.00326775f32,
            z: 0.001452334f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M9: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.007506346f32,
            z: -0.00562778f32,
        },
        rotation: Vector4 {
            x: 0.09813719f32,
            y: -0.03311482f32,
            z: -0.2365236f32,
            w: -0.0339104f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.004412817f32,
            z: -0.0056278f32,
        },
        rotation: Vector4 {
            x: 0.07986519f32,
            y: 0f32,
            z: 0f32,
            w: -0.00319433f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.00212523f32,
            z: -0.00236005f32,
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
            y: 0.002705433f32,
            z: -0.00599087f32,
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
            x: 0f32,
            y: 0.005069871f32,
            z: -0.00925861f32,
        },
        rotation: Vector4 {
            x: 0.07362064f32,
            y: -0.09238259f32,
            z: -0.01895302f32,
            w: -0.00718266f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0.0108368f32,
            y: 0.0054486f32,
            z: -0.01940025f32,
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
            x: -0.006084018f32,
            y: 0.02026911f32,
            z: -0.01088984f32,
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
            x: 0.003846593f32,
            y: -0.00645139f32,
            z: 0.01978804f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.003630832f32,
            z: -0.017428f32,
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
            y: 0.006673237f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: -0.3284904f32,
            w: -0.0554927f32,
        },
    },
];

pub static R1_M10: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.002541583f32,
            z: -0.00762474f32,
        },
        rotation: Vector4 {
            x: -0.1062273f32,
            y: 0f32,
            z: 0f32,
            w: -0.00565815f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.01161866f32,
            z: -0.01379716f32,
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
            x: 0.003846593f32,
            y: -0.02115627f32,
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
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.003426938f32,
            z: -0.000720531f32,
        },
        rotation: Vector4 {
            x: -0.1564781f32,
            y: -0.03166024f32,
            z: -0.2260232f32,
            w: -0.03904957f32,
        },
    },
];

pub static R1_M11: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.001415396f32,
            y: -0.000770306f32,
            z: 0.00129624f32,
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
            x: 0.003577547f32,
            y: -0.000136296f32,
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
            x: 0.003942743f32,
            y: 0.00315472f32,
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
            x: 0.003956795f32,
            y: 0.004336186f32,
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
            x: 0.004163923f32,
            y: 0.003370208f32,
            z: -0.00344929f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: 0f32,
            y: -0.001553212f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0f32,
            y: -0.004079034f32,
            z: -0.00580933f32,
        },
        rotation: Vector4 {
            x: -0.03823043f32,
            y: 0.06833976f32,
            z: 0.08594967f32,
            w: -0.0067826f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_R",
        translation: Vector3 {
            x: 0.001220685f32,
            y: -0.000498742f32,
            z: -0.00527425f32,
        },
        rotation: Vector4 {
            x: 0.1401058f32,
            y: 0.006340099f32,
            z: -0.04475917f32,
            w: -0.01089597f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Jaw",
        translation: Vector3 {
            x: 0.003846593f32,
            y: -0.00645139f32,
            z: 0.01978804f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0.000221476f32,
            y: -0.000877312f32,
            z: -0.007627532f32,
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
            x: 0.0004222152f32,
            y: -0.001326401f32,
            z: 0.000340779f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M12: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: -0.007684415f32,
            y: -0.01055465f32,
            z: 0.00195783f32,
        },
        rotation: Vector4 {
            x: 0.09446968f32,
            y: 0.03449935f32,
            z: 0.06897008f32,
            w: -0.00746363f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.001605628f32,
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
            x: 0.001497702f32,
            y: 0.002428323f32,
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
            x: 0.006731538f32,
            y: -0.002530023f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.07984094f32,
            y: 0f32,
            z: 0f32,
            w: -0.00319237f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: 0.01352786f32,
            y: -0.005954164f32,
            z: -0.01343408f32,
        },
        rotation: Vector4 {
            x: -0.1010267f32,
            y: 0f32,
            z: 0f32,
            w: -0.0051163f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_R",
        translation: Vector3 {
            x: -0.008985335f32,
            y: 0.000210013f32,
            z: -0.00337671f32,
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
            x: 0.003846593f32,
            y: -0.02115627f32,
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
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: 0.002719524f32,
            y: -0.003070212f32,
            z: 0.01025732f32,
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
            x: -0.007038511f32,
            y: 0.0144374f32,
            z: -0.001103015f32,
        },
        rotation: Vector4 {
            x: -0.02804643f32,
            y: -0.01091448f32,
            z: -0.1152952f32,
            w: -0.0071247f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: -0.006707566f32,
            y: 0.00248281f32,
            z: 0.005793422f32,
        },
        rotation: Vector4 {
            x: 0.2552576f32,
            y: -0.05551073f32,
            z: -0.08131924f32,
            w: -0.0381532f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_C",
        translation: Vector3 {
            x: -9.176687e-16f32,
            y: -0.005134218f32,
            z: 0.008039426f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M13: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Lips_Upper_Outer_R",
        translation: Vector3 {
            x: 0.002359178f32,
            y: -0.001251286f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.1993105f32,
            y: 0f32,
            z: 0f32,
            w: -0.02006364f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Upper_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.00854944f32,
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
            y: 0.008549442f32,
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
            y: 0.008549441f32,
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
            x: 0f32,
            y: 0.002109932f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: -0.3043404f32,
            y: -0.01209524f32,
            z: 0.01352098f32,
            w: -0.0476094f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_L",
        translation: Vector3 {
            x: 0f32,
            y: 0.004667234f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Cheek_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.007354013f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Corner_L",
        translation: Vector3 {
            x: -0.002339017f32,
            y: -0.01186278f32,
            z: -0.00975314f32,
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
            x: -0.003190939f32,
            y: -0.008855604f32,
            z: -0.00294493f32,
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
            x: 0.003846593f32,
            y: -0.02745339f32,
            z: -0.00295046f32,
        },
        rotation: Vector4 {
            x: 0.2204405f32,
            y: 0f32,
            z: 0f32,
            w: -0.02459955f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_L",
        translation: Vector3 {
            x: -0.005374401f32,
            y: 0.002071004f32,
            z: -0.005360869f32,
        },
        rotation: Vector4 {
            x: 0.07566747f32,
            y: -0.1829821f32,
            z: 0.1030715f32,
            w: -0.0252343f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Outer_R",
        translation: Vector3 {
            x: 0.003702166f32,
            y: 0.006618297f32,
            z: -0.003494581f32,
        },
        rotation: Vector4 {
            x: -0.342531f32,
            y: -0.04817804f32,
            z: -0.2788554f32,
            w: -0.1041256f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Lips_Lower_Inner_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.002267717f32,
            z: -0.001197398f32,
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
            x: -9.176687e-16f32,
            y: 0.001716788f32,
            z: -0.000906496f32,
        },
        rotation: Vector4 {
            x: -0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_M24: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
    bone: "Eyebrow_Outer_R",
    translation: Vector3 {
        x: 0f32,
        y: 0.01497409f32,
        z: 0f32,
    },
    rotation: Vector4 {
        x: 0f32,
        y: 0f32,
        z: 0.1191645f32,
        w: -0.0071255f32,
    },
}];

pub static R1_M25: &[FaceFxBoneContribution] = &[
    FaceFxBoneContribution {
        bone: "Eyebrow_C",
        translation: Vector3 {
            x: 0f32,
            y: 0.01079929f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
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
            x: 0f32,
            y: 0f32,
            z: -0.00487859f32,
            w: -1.19e-05f32,
        },
    },
    FaceFxBoneContribution {
        bone: "Eyebrow_Outer_R",
        translation: Vector3 {
            x: 0f32,
            y: 0.02718835f32,
            z: 0f32,
        },
        rotation: Vector4 {
            x: 0f32,
            y: 0f32,
            z: 0f32,
            w: 0f32,
        },
    },
];

pub static R1_MAPS: &[FaceFxBoneTrackMapping] = &[
    FaceFxBoneTrackMapping {
        curve: "If",
        bones: R1_M0,
    },
    FaceFxBoneTrackMapping {
        curve: "Ox",
        bones: R1_M1,
    },
    FaceFxBoneTrackMapping {
        curve: "Oat",
        bones: R1_M2,
    },
    FaceFxBoneTrackMapping {
        curve: "Earth",
        bones: R1_M3,
    },
    FaceFxBoneTrackMapping {
        curve: "Size",
        bones: R1_M4,
    },
    FaceFxBoneTrackMapping {
        curve: "Church",
        bones: R1_M5,
    },
    FaceFxBoneTrackMapping {
        curve: "Fave",
        bones: R1_M6,
    },
    FaceFxBoneTrackMapping {
        curve: "Though",
        bones: R1_M7,
    },
    FaceFxBoneTrackMapping {
        curve: "Bump",
        bones: R1_M8,
    },
    FaceFxBoneTrackMapping {
        curve: "New",
        bones: R1_M9,
    },
    FaceFxBoneTrackMapping {
        curve: "Told",
        bones: R1_M10,
    },
    FaceFxBoneTrackMapping {
        curve: "Roar",
        bones: R1_M11,
    },
    FaceFxBoneTrackMapping {
        curve: "Wet",
        bones: R1_M12,
    },
    FaceFxBoneTrackMapping {
        curve: "Cage",
        bones: R1_M13,
    },
    FaceFxBoneTrackMapping {
        curve: "mouth_wide-narrow",
        bones: R1_M24,
    },
    FaceFxBoneTrackMapping {
        curve: "OpenWide",
        bones: R1_M25,
    },
];

pub static R2_REST: &[FaceFxRestBone] = &[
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

pub static R2_M0: &[FaceFxBoneContribution] = &[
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

pub static R2_M1: &[FaceFxBoneContribution] = &[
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

pub static R2_M2: &[FaceFxBoneContribution] = &[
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

pub static R2_M5: &[FaceFxBoneContribution] = &[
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

pub static R2_M6: &[FaceFxBoneContribution] = &[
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

pub static R2_M7: &[FaceFxBoneContribution] = &[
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

pub static R2_M9: &[FaceFxBoneContribution] = &[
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

pub static R2_M11: &[FaceFxBoneContribution] = &[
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

pub static R2_M14: &[FaceFxBoneContribution] = &[FaceFxBoneContribution {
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

pub static R2_M15: &[FaceFxBoneContribution] = &[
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

pub static R2_MAPS: &[FaceFxBoneTrackMapping] = &[
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Right",
        bones: R2_M0,
    },
    FaceFxBoneTrackMapping {
        curve: "AU4-Brow Lowerer Left",
        bones: R2_M1,
    },
    FaceFxBoneTrackMapping {
        curve: "Eyebrow_Raise_Right",
        bones: R2_M2,
    },
    FaceFxBoneTrackMapping {
        curve: "jaw_open",
        bones: R2_M5,
    },
    FaceFxBoneTrackMapping {
        curve: "AU30-Jaw Sideways",
        bones: R2_M6,
    },
    FaceFxBoneTrackMapping {
        curve: "Snarl_Left",
        bones: R2_M7,
    },
    FaceFxBoneTrackMapping {
        curve: "AU10-Upper Lip Raiser",
        bones: R2_M9,
    },
    FaceFxBoneTrackMapping {
        curve: "AU9-Nose Sneer",
        bones: R2_M11,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Right",
        bones: R2_M14,
    },
    FaceFxBoneTrackMapping {
        curve: "Wink_Left",
        bones: R2_M15,
    },
];

pub static FACEFX_RIG_MAPPINGS: &[FaceFxRigMapping] = &[
    FaceFxRigMapping {
        rig: "minionmaster",
        rest_bones: R0_REST,
        mappings: R0_MAPS,
    },
    FaceFxRigMapping {
        rig: "scarecrow",
        rest_bones: R1_REST,
        mappings: R1_MAPS,
    },
    FaceFxRigMapping {
        rig: "expansion",
        rest_bones: R2_REST,
        mappings: R2_MAPS,
    },
];

// Overlord2.exe.unpacked.exe .rdata @ 0xBE20D8 — vertex material shader TEMPLATE.
// Contains %i placeholders; null-separated variants merged. Skinning, wind and
// per-pixel-light setup for the matching pixel shader.
#include "VSTypes.fva"
#include "VSProc.fva"
// Constants, set by the material.
float3x4           WM: register (c16);
float4             Material: register (c19) ;
float4             VSOptions: register (c20) ;
#define            DitherOffset VSOptions
#define            LOD VSOptions.z
TPointLight        PL [5]: register (c21) ;
// Wind-related constants, set by the material.
float4            DeformSettings1: register (c220) ;
float4            DeformSettings2: register (c221) ;
float4            PulseSettings [5]: register(c222) ;
#define cAMPLITUDE            DeformSettings2.x
#define cSTRENGTH             DeformSettings1.z
#define cTIME                 DeformSettings1.w
// The input channels we need.
struct VS_INPUT
{
	float4  Pos          : POSITION ;
	float3  Normal       : NORMAL ;
	float2  Tex0         : TEXCOORD0 ;
	float4  Color        : COLOR ;
	float4  Tangent      : TANGENT ;
	float4  BlendIndices : BLENDINDICES ;
	float3  BlendWeights : BLENDWEIGHT ;
};
// The output channels we're going to use.
struct VS_OUTPUT
{
	float4  Pos            : POSITION ;  //
	float4  Color          : COLOR0 ;    // Vertex Color * Material.
	float3  EyeWS          : COLOR1 ;    // Normalized dir from vertex to eye.
	float2  Tex            : TEXCOORD0 ; //
	float3  NormalWS       : TEXCOORD1 ; //
	float4  TangentWS      : TEXCOORD2 ; //
	float3  EyeTS          : TEXCOORD3 ; //
	float4  PL0            : TEXCOORD4 ; // xyz=normalized(dir vertex to pl) / w=attenuation
	float4  PL1            : TEXCOORD5 ; //
	float3  PLColor        : TEXCOORD6 ; // Per-vertex point light color.
	float2  DitherTC       : TEXCOORD7 ; // Texture coordinate to grab for dithering.
	float   Fog            : FOG ;       // Fogginess.
};

VS_OUTPUT main (VS_INPUT In)
{
	VS_OUTPUT Out = (VS_OUTPUT) 0 ;

	// Use the bones & weights to transform the vertex.
	float4 Position = float4 (CalcWeightMatrices (In.Pos, In.BlendIndices, In.BlendWeights), 1) ;
	float3 Normal   = CalcWeightMatrices (In.Normal, In.BlendIndices, In.BlendWeights) ;
	float3 Tangent  = CalcWeightMatrices (In.Tangent, In.BlendIndices, In.BlendWeights) ;
	// Grab data from the input stream.
	float4 Position = In.Pos ;
	float3 Normal   = In.Normal ;
	float3 Tangent  = In.Tangent ;
	float4 PosWS      = float4 (mul (WM, Position), 1) ;
	// Since this is a wind shader, we need to transform the vertices.
	float PulseFactor  = GetPulseFactor (In.Pos.y, In.Color.b, DeformSettings2.y, DeformSettings2.z, DeformSettings2.w) ;
	float3 WindOffset  = GetDeformOffset2 (PosWS, cTIME, cSTRENGTH, cAMPLITUDE, DeformSettings1.xy, In.Color.g, PulseFactor) ;
	WindOffset        += GetPulseOffset (PosWS, PulseSettings, In.Color.g) ;
	PosWS.xyz         += WindOffset * LOD ;
	PosWS.xyz         += WindOffset ;
	Out.Pos           = mul (VPM, PosWS) ;
	Out.Tex           = In.Tex0 ;
	// Calculate the tangent.
	float4 TangentWS ;
	TangentWS.xyz     = normalize (mul (WM, Tangent)) ;
	TangentWS.w       = In.Tangent.w ;               // Handedness
	// Calculate the eye position.
	Out.EyeWS         = (normalize (Position - CameraPos) * 0.5) + 0.5 ;
	// Calculate normal & tangent.
	// Calculate normal.
	float3 NormalWS    = normalize (mul (WM, Normal)) ;
	Out.NormalWS      = NormalWS ;
	Out.TangentWS     = TangentWS ;
	// We need this for the relief.
	float3 BinormalWS = cross (NormalWS.xyz, TangentWS.xyz) * TangentWS.w ;
	Out.EyeTS         = TransformToTangentSpace (CameraPos.xyz - PosWS.xyz, NormalWS.xyz, TangentWS.xyz, BinormalWS.xyz) ;
	// Per-pixel point light information for the pixel shader.
	Out.PL0           = DoPointLightPP (PL [0].Pos, PosWS, PL [0].Att) ;
	Out.PL1           = DoPointLightPP (PL [1].Pos, PosWS, PL [1].Att) ;
	// Per-vertex point light calculation.
	Out.PLColor       = DoPointLight (PL [%i], PosWS, NormalWS) ;
	Out.PLColor      += DoPointLight (PL [%i], PosWS, NormalWS) ;
	return Out ;
}

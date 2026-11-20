// Overlord2.exe.unpacked.exe .rdata @ 0xBE09A4 — pixel material shader TEMPLATE.
// Contains printf placeholders (%.2f, %i) substituted by the material at runtime.
// Null bytes between variants were removed; duplicate lines (e.g. `float2 TX`)
// are alternative branches of the generator, not valid simultaneous HLSL.
// Trailing `Shaders\PS\Shader - .psh` is a separate adjacent string.
// Auto-generated with the Triumph Studios Material Creator.
// Basic includes.
#include "PSTypes.fpa"
#include "PSProc.fpa"
// Samplers.
sampler            DiffuseS         : register (s0) ;
sampler            NormalMapS       : register (s1) ;
sampler            MaskS            : register (s2) ;
sampler            ReflectionMapS   : register (s3) ;
sampler            SpecularMapS     : register (s4) ;
sampler            DitherS          : register (s7) ;
// Constants set by the material.
float4             Options          : register (c10) ;
// Definitions for the options register.
#define            DitherSettings     Options.xyz
#define            LOD                Options.w
float3             ColorPL [%i]      : register (c11) ;
// Constant float values we need.
#define            SpecularPower         %.2f
#define            SpecularStrength      %.2f
#define            ReliefStrength        %.2f
#define            FresnelMin            %.2f
#define            FresnelMax            %.2f
struct PS_INPUT
{
	float4  Color         : COLOR0 ;     // Vertex Color * Material.
	float3  EyeWS         : COLOR1 ;     // Normalized vector from PosWS to Eye (camera).
	float2  Tex0          : TEXCOORD0 ;  //
	float3  NormalWS      : TEXCOORD1 ;  //
	float4  TangentWS     : TEXCOORD2 ;  //
	float3  EyeTS         : TEXCOORD3 ;  //
	float4  PL0           : TEXCOORD4 ;  //
	float4  PL1           : TEXCOORD5 ;  //
	float3  PLColor       : TEXCOORD6 ;  // Per-vertex point light color.
	float4  DitherTC      : TEXCOORD7 ;  // Texture coordinate to grab for dithering.
	float   Fog           : FOG ;        // Fogginess.
} ;
struct PS_OUTPUT
{
	float4  Color   : COLOR;
};

float4 main (PS_INPUT In) : COLOR
{
	// Calculate relief.
	float Height            = tex2D (MaskS, In.Tex0.xy).b * 0.04 - 0.02 ;
	float2 TX               = In.Tex0.xy + normalize (In.EyeTS) * Height * ReliefStrength * LOD ;
	float2 TX               = In.Tex0.xy + normalize (In.EyeTS) * Height * ReliefStrength ;
	// The texture coordinate we're going to use.
	float2 TX               = In.Tex0.xy ;
	// Basic texture lookups.
	// Diffuse texture color.
	float4 DiffuseTX        = tex2D (DiffuseS, TX) ;
	float4 MaskTX           = tex2D (MaskS, TX) ;
	float4 SpecularMapTX    = tex2D (SpecularMapS, TX) ;
	// Generate normal.
	float4 NormalTX         = (tex2D (NormalMapS, TX).xyzw - 0.5) * 2.0 ;
	NormalTX.r              = NormalTX.a ;
	NormalTX.z              = sqrt (1-dot (NormalTX.ga, NormalTX.ga)) ; // Generate Z..
	float3 VSNormal         = In.NormalWS ;     // Officially the normal and tangents should be normalized..
	float3 Tangent          = In.TangentWS.xyz ;
	float3 Binormal         = cross (VSNormal, Tangent) * In.TangentWS.w ;
	float3 NormalWS         = normalize (ColumnMatrixTransform (Tangent, Binormal, VSNormal, NormalTX)) ;
	float3 Normal           = lerp (In.NormalWS, NormalWS, LOD) ;
	float3 Normal           = NormalWS ;
	// We're going to use the normal we got from the vertex shader.
	float3 Normal           = In.NormalWS ;
	// Directional lights.
	float3 ColorDL1         = DoDirectionalLight (DL [0], Normal) ;
	float3 ColorDL2         = DoDirectionalLight (DL [1], Normal) ;
	// Point lights.
	float3 ColorPL1         = DoPointLight (In.PL0.xyz, Normal, In.PL0.w, ColorPL [0]) ;
	float3 ColorPL2         = DoPointLight (In.PL1.xyz, Normal, In.PL1.w, ColorPL [1]) ;
	// We need the eye position.
	float3 EyeWS            = (In.EyeWS - 0.5) * 2.0 ;
	// Reflection.
	float3 ReflV            = EyeWS - dot (EyeWS, Normal) * Normal * 2 ;
	float3 ReflFresnel      = saturate (dot (ReflV, EyeWS)) ;
	float3 ReflectTX        = texCUBE (ReflectionMapS, ReflV) ;
	float3 Reflection       = ReflectTX * MaskTX.r * lerp (FresnelMin, FresnelMax, ReflFresnel) * LOD ;
	float3 Reflection       = ReflectTX * MaskTX.r * lerp (FresnelMin, FresnelMax, ReflFresnel) ;
	float3 Reflection       = ReflectTX * lerp (FresnelMin, FresnelMax, ReflFresnel) * LOD ;
	float3 Reflection       = ReflectTX * lerp (FresnelMin, FresnelMax, ReflFresnel) ;
	// Specular.
	float3 ReflectDL0       = DL [0].Dir - 2 * dot (DL [0].Dir,Normal) * Normal ;
	float3 SpecularDL0      = pow (saturate (dot (ReflectDL0, EyeWS)), SpecularPower) * SpecularMapTX * MaskTX.g * SpecularStrength * LOD ;
	float3 SpecularDL0      = pow (saturate (dot (ReflectDL0, EyeWS)), SpecularPower) * SpecularMapTX * MaskTX.g * SpecularStrength ;
	float3 SpecularDL0      = pow (saturate (dot (ReflectDL0, EyeWS)), SpecularPower) * SpecularMapTX * SpecularStrength * LOD ;
	float3 SpecularDL0      = pow (saturate (dot (ReflectDL0, EyeWS)), SpecularPower) * SpecularMapTX * SpecularStrength ;
	// Generate output color (in color * 4 because it was divided by 4 in the vertex shader due to color channel characteristics).
	float4 Output ;
	Output.rgb              = (In.Color * 4) * DiffuseTX * 4 ;
	// Per-pixel lights.
	float3 Lights           = Ambient + ColorDL1 + ColorDL2 + ColorPL1 + ColorPL2 + In.PLColor ;
	Output.rgb             *= Lights ;
	// Lights (from vertex shader).
	Output.rgb             *= In.PLColor ;
	// Ambient.
	Output.rgb             *= Ambient ;
	// Color modifiers.
	Output.rgb             += SpecularDL0 ;
	Output.rgb             += Reflection ;
	// We also need an alpha for the output.
	Output.a                = MaskTX.a * In.Color.a ;
	Output.a                = In.Color.a * DitherValue (DitherS, In.DitherTC, DitherSettings) ;
	// And finally, generate the fog color.
	Output                  = ProcessFog (Output, In.Fog) ;
	// All done! Return the color.
	return Output ;
}
